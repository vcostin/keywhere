//! Keywhere desktop app entry point.

// Windows release builds are GUI programs: no console window behind the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    let arg = std::env::args().nth(1);
    if matches!(arg.as_deref(), Some("--version" | "-V")) {
        println!("Keywhere {}", keywhere::VERSION_LABEL);
        return;
    }
    if matches!(arg.as_deref(), Some("--help" | "-h")) {
        println!("{USAGE}");
        return;
    }
    // File-dialog helper (see sys/picker.rs): no GUI, no vault, no hardening.
    #[cfg(target_os = "linux")]
    {
        use keywhere::sys::picker::{run_child, PICK_ARG, PICK_NEW_ARG};
        let save = arg.as_deref() == Some(PICK_NEW_ARG);
        if save || arg.as_deref() == Some(PICK_ARG) {
            let rest: Vec<String> = std::env::args().skip(2).collect();
            run_child(&rest, save);
        }
    }
    if arg.as_deref() == Some("--after-update") {
        // Started by the updater: let the old process exit first.
        let exited = std::env::args()
            .nth(2)
            .is_none_or(|pid| keywhere::update::wait_for_exit(&pid));
        if !exited {
            eprintln!("Keywhere was updated, but the old version is still running. Quit it and start Keywhere again.");
            std::process::exit(1);
        }
        keywhere::run_after_update(keywhere::config::last_vault());
        return;
    }
    // Any other option is a mistake, not a vault named "--foo". Internal
    // helper arguments were handled above; old macOS added "-psn_…" when
    // launching from Finder, which is ignored.
    if let Some(a) = arg
        .as_deref()
        .filter(|a| a.starts_with('-') && *a != "--show" && !a.starts_with("-psn_"))
    {
        eprintln!("keywhere: unknown option {a}\n\n{USAGE}");
        std::process::exit(2);
    }
    // A file given on the command line (file manager, "Open with").
    let file = std::env::args_os()
        .nth(1)
        .filter(|a| a != "--show" && !a.to_string_lossy().starts_with("-psn_"))
        .map(std::path::PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p));
    keywhere::run(file);
}

const USAGE: &str = "Usage: keywhere [VAULT.psafe3]
       keywhere --show       bring the running Keywhere to the front
       keywhere --version
       keywhere --help";
