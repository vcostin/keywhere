//! Windows: the first instance listens on the named pipe
//! `\\.\pipe\keywhere-<user SID>-<session id>`; a second start connects,
//! sends one command line and exits.
//!
//! Hardening against other users on the same PC:
//! * the pipe's access list allows only our user, and remote (network)
//!   clients are refused;
//! * the first pipe instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`,
//!   so if someone else already owns the name, single-instance is off rather
//!   than joining their pipe;
//! * before sending, the client checks that the process serving the pipe runs
//!   as our user, so a pipe planted by another user never receives a command
//!   (or a vault path);
//! * the server checks the same of every client before reading.
//!
//! The client opens the pipe at identification level only, so the server
//! can't impersonate it.

use std::ffi::c_void;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_BROKEN_PIPE, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
    GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING,
    PIPE_ACCESS_INBOUND, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    GetNamedPipeServerProcessId, WaitNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

use super::{parse_line, socket_name, EventTx, MAX_PATH};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The `TOKEN_USER` of a token, in a buffer aligned for its pointers.
struct TokenUserBuf(Vec<u64>);

impl TokenUserBuf {
    /// SAFETY of use: the SID points into `self.0`.
    fn sid(&self) -> *mut c_void {
        // SAFETY: filled in by GetTokenInformation(TokenUser).
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }
}

/// The user of `process` (a handle with at least
/// PROCESS_QUERY_LIMITED_INFORMATION).
fn process_user(process: HANDLE) -> Option<TokenUserBuf> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: valid process handle; `token` receives a new handle.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut len = 0u32;
    // SAFETY: size query; a null buffer with length 0 is allowed.
    unsafe { GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` has at least `len` bytes.
    let ok =
        unsafe { GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) };
    // SAFETY: we own `token`.
    unsafe { CloseHandle(token) };
    (ok != 0).then_some(TokenUserBuf(buf))
}

fn my_user() -> Option<TokenUserBuf> {
    // SAFETY: pseudo-handle of this process.
    process_user(unsafe { GetCurrentProcess() })
}

/// Does process `pid` run as our user?
fn pid_is_us(pid: u32) -> bool {
    let Some(me) = my_user() else { return false };
    // SAFETY: plain open; null on failure.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return false;
    }
    let them = process_user(h);
    // SAFETY: we own `h`.
    unsafe { CloseHandle(h) };
    // SAFETY: both SIDs are valid while their buffers live.
    them.is_some_and(|t| unsafe { EqualSid(me.sid(), t.sid()) } != 0)
}

/// Our user's SID as text (`S-1-5-21-…`).
fn sid_string(user: &TokenUserBuf) -> Option<String> {
    let mut p: *mut u16 = std::ptr::null_mut();
    // SAFETY: valid SID; `p` receives a LocalAlloc'd string we free below.
    if unsafe { ConvertSidToStringSidW(user.sid(), &mut p) } == 0 {
        return None;
    }
    // SAFETY: NUL-terminated string from the call above.
    let s = unsafe {
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    };
    // SAFETY: allocated by ConvertSidToStringSidW.
    unsafe { LocalFree(p.cast()) };
    Some(s)
}

/// `\\.\pipe\keywhere-<sid>-<session>`: per user and per logon session.
fn pipe_name() -> Option<(String, String)> {
    let sid = sid_string(&my_user()?)?;
    let mut session = 0u32;
    // SAFETY: valid out-pointer.
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    Some((format!(r"\\.\pipe\{}-{sid}-{session}", socket_name()), sid))
}

/// Open the running instance's pipe for writing and check that it is ours.
/// Returns the handle and the server's process id.
fn connect() -> Option<(HANDLE, u32)> {
    let (name, _) = pipe_name()?;
    let name = wide(&name);
    let open = || {
        // SAFETY: valid NUL-terminated name; no template, no security attrs.
        unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                std::ptr::null_mut(),
            )
        }
    };
    let mut h = open();
    // SAFETY: GetLastError right after the failing call.
    if h == INVALID_HANDLE_VALUE && unsafe { GetLastError() } == ERROR_PIPE_BUSY {
        // SAFETY: valid name.
        unsafe { WaitNamedPipeW(name.as_ptr(), 2000) };
        h = open();
    }
    if h == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: `h` is a pipe client handle.
    let ok = unsafe { GetNamedPipeServerProcessId(h, &mut pid) } != 0;
    if ok && pid_is_us(pid) {
        Some((h, pid))
    } else {
        // SAFETY: we own `h`.
        unsafe { CloseHandle(h) };
        None
    }
}

/// If another instance of *ours* is running, hand it `cmd` and return true.
pub fn forward_to_running(cmd: &str) -> bool {
    let Some((h, pid)) = connect() else {
        return false;
    };
    // We were just started by the user, so we may bring a window to the
    // front; let the running instance do it instead.
    // SAFETY: plain call with a process id.
    unsafe { AllowSetForegroundWindow(pid) };
    let line = format!("{cmd}\n");
    let mut written = 0u32;
    // SAFETY: `line` outlives the call; `h` is a valid pipe handle.
    let ok = unsafe {
        WriteFile(
            h,
            line.as_ptr(),
            line.len() as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    } != 0;
    // SAFETY: we own `h`.
    unsafe { CloseHandle(h) };
    ok && written as usize == line.len()
}

/// Is another instance of ours answering on the pipe? (Connects without
/// sending a command.)
pub fn is_running() -> bool {
    match connect() {
        Some((h, _)) => {
            // SAFETY: we own `h`.
            unsafe { CloseHandle(h) };
            true
        }
        None => false,
    }
}

/// A pipe handle that may move to the listener thread.
struct Pipe(HANDLE);
// SAFETY: a pipe handle can be used from any thread; only one owns it.
unsafe impl Send for Pipe {}

/// Create one instance of our pipe, readable only by our user.
fn create_instance(name: &[u16], sddl: &[u16], first: bool) -> Option<Pipe> {
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: valid SDDL string; `sd` receives a LocalAlloc'd descriptor.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return None;
    }
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let flags = PIPE_ACCESS_INBOUND
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    // SAFETY: valid name and security attributes.
    let h = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            flags,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            0,
            4096,
            0,
            &sa,
        )
    };
    // SAFETY: allocated by the conversion above.
    unsafe { LocalFree(sd) };
    (h != INVALID_HANDLE_VALUE).then_some(Pipe(h))
}

/// Read one command line (bounded) from a connected client.
fn read_line(h: HANDLE) -> Option<String> {
    let limit = MAX_PATH + 300;
    let mut out = Vec::new();
    let mut buf = [0u8; 1024];
    while out.len() < limit && !out.contains(&b'\n') {
        let mut n = 0u32;
        // SAFETY: `buf` is writable for its length; `h` is a connected pipe.
        let ok = unsafe {
            ReadFile(
                h,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut n,
                std::ptr::null_mut(),
            )
        } != 0;
        if !ok {
            // SAFETY: GetLastError right after the failing call.
            if unsafe { GetLastError() } == ERROR_BROKEN_PIPE {
                break;
            }
            return None;
        }
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n as usize]);
    }
    out.truncate(limit);
    let end = out.iter().position(|&b| b == b'\n').unwrap_or(out.len());
    String::from_utf8(out[..end].to_vec()).ok()
}

/// Become the primary instance: listen for commands on a background thread.
pub fn listen(tx: EventTx) {
    let Some((name, sid)) = pipe_name() else {
        return;
    };
    let name = wide(&name);
    // Protected DACL: generic-all for our user, nobody else.
    let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
    let Some(first) = create_instance(&name, &sddl, true) else {
        eprintln!("keywhere: the instance pipe is taken; single-instance disabled");
        return;
    };
    std::thread::Builder::new()
        .name("keywhere-instance".into())
        .spawn(move || {
            let mut pipe = first;
            loop {
                // SAFETY: `pipe.0` is a pipe server handle we own.
                let connected = unsafe { ConnectNamedPipe(pipe.0, std::ptr::null_mut()) } != 0
                    // SAFETY: GetLastError right after the call.
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                // Keep the name alive (and ours) while this client is served.
                let next = create_instance(&name, &sddl, false);
                let mut client = 0u32;
                // SAFETY: `pipe.0` is a connected server handle.
                let ours = connected
                    && unsafe { GetNamedPipeClientProcessId(pipe.0, &mut client) } != 0
                    && pid_is_us(client);
                let ev = if ours {
                    read_line(pipe.0).and_then(|l| parse_line(&l))
                } else {
                    None
                };
                // SAFETY: we own `pipe.0`.
                unsafe {
                    DisconnectNamedPipe(pipe.0);
                    CloseHandle(pipe.0);
                }
                if let Some(ev) = ev {
                    if tx.unbounded_send(ev).is_err() {
                        break;
                    }
                }
                match next {
                    Some(p) => pipe = p,
                    None => {
                        // Out of handles or similar: try again shortly.
                        std::thread::sleep(Duration::from_millis(500));
                        match create_instance(&name, &sddl, false) {
                            Some(p) => pipe = p,
                            None => break,
                        }
                    }
                }
            }
        })
        .ok();
}

/// Nothing to remove: the pipe goes away with the process.
pub fn cleanup() {}
