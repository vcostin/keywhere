<p align="center"><img src="assets/keywhere-key.svg" width="96" alt="Keywhere logo"></p>
<h1 align="center">Keywhere</h1>
<p align="center">A calm desktop password manager for your <b>Password Safe v3</b> (<code>.psafe3</code>) vault.<br>
Works with files from Password Safe and Password Gorilla. No cloud account, no subscription, no nags.</p>

<p align="center">
  <a href="https://github.com/vcostin/keywhere/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://github.com/vcostin/keywhere/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/vcostin/keywhere/releases/latest"><img src="https://img.shields.io/github/v/release/vcostin/keywhere?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/vcostin/keywhere" alt="License: MIT"></a>
</p>

<p align="center"><b><a href="https://vcostin.github.io/keywhere/#download">Download Keywhere</a></b> for Linux, macOS and Windows · <a href="https://vcostin.github.io/keywhere/">Website</a></p>

> **Status: v0.2.1, young but usable (M4 polish done, M5 packaging in progress).** The vault
> engine is tested against Password Safe and Password Gorilla; the app unlocks, browses, searches,
> copies, adds, edits, duplicates and deletes entries, generates passwords, and shows weak, reused
> and expiring passwords. Linux is the reference platform (x86 and ARM, tested on a Raspberry Pi 5);
> macOS (tested on Apple silicon) and Windows (tested on Windows 11) are unsigned previews.
> Every save keeps the previous file as `.ibak`. Keep backups anyway.

<p align="center"><img src="docs/screenshots/browser.png" width="820" alt="Keywhere vault browser"></p>

<p align="center"><img src="docs/screenshots/generator.png" width="820" alt="New entry with password generator"></p>

## Using it

The [download page](https://vcostin.github.io/keywhere/#download) picks the right file for your
system and lists checksums. All files are also on
[Releases](https://github.com/vcostin/keywhere/releases/latest).

| | Requires | Tested |
|---|---|---|
| Linux | 64‑bit x86, or 64‑bit ARM with a 64‑bit system and a Vulkan driver, such as a Raspberry Pi 4 or 5 on 64‑bit Raspberry Pi OS 12+; the .deb needs Ubuntu 22.04+ or Debian 12+ | Reference platform; each release runs end‑to‑end tests on both AppImages. arm64: Raspberry Pi 5 (Raspberry Pi OS, Debian 13); Pi 4 not yet |
| macOS | macOS 11 or later, Apple silicon or Intel | Apple silicon (macOS 27); the Intel build not yet on real hardware ([#69](https://github.com/vcostin/keywhere/issues/69)) |
| Windows | Windows 10 or 11, 64‑bit | Windows 11 ([#66](https://github.com/vcostin/keywhere/issues/66)); Windows 10 not yet |

**Linux:** from [Releases](https://github.com/vcostin/keywhere/releases/latest) take the
`x86_64`/`amd64` files for a PC, the `aarch64`/`arm64` ones for a Raspberry Pi or other ARM board:
* the **AppImage** (any distribution; updates itself): `chmod +x Keywhere-*.AppImage` and run it, or
* the **.deb** (Debian, Ubuntu 22.04+, Raspberry Pi OS) / **.rpm** (Fedora, openSUSE): install with your package
  manager (`sudo apt install ./keywhere_*.deb`, `sudo dnf install ./keywhere-*.rpm`, or
  `sudo zypper install --allow-unsigned-rpm ./keywhere-*.rpm`).

**macOS and Windows, preview:** not code-signed yet, so the OS asks before the first start.
* macOS (`Keywhere-*-macos-arm64.dmg` for Apple silicon, `-macos-x64.dmg` for Intel): open the
  .dmg, drag **Keywhere** to Applications, then run once in Terminal

  ```sh
  xattr -dr com.apple.quarantine /Applications/Keywhere.app
  ```

  (or open it once and choose *Done*, then System Settings → Privacy & Security, scroll to
  *Security*, click **Open Anyway**, confirm with **Open Anyway** again and authenticate). Drag it
  to Applications first: a copy started from the .dmg or Downloads can't update itself.
* Windows, pick one; at the SmartScreen warning choose **More info → Run anyway**. Settings go
  to `%APPDATA%\keywhere`.
  * `Keywhere-*-windows-x64-portable.exe`: a single program, nothing to install. Put it
    anywhere (even a USB stick) and run it.
  * `Keywhere-*-windows-x64-setup.exe`: installs for your user (no admin rights), with a Start
    menu entry and an uninstaller.
  * `Keywhere-*-windows-x64.msi`: installs for all users in Program Files (admin rights);
    install the next MSI to update.

  Uninstalling removes the program only; your vaults and settings stay.

`SHA256SUMS` on the release lists the checksums: check the file before you allow it to run.

From source:

```sh
cargo run --release -p keywhere -- path/to/vault.psafe3
```

**First vault:** on the unlock screen choose **Create new vault…** (or press `Ctrl+N`), pick a
file name, and type the new master password twice (at least 8 characters). The new vault opens
straight away, empty. Keywhere never replaces an existing file. **Nobody can recover a forgotten
master password, Keywhere included**, so write it down and keep it somewhere safe.

**Change the master password:** with the vault unlocked, Settings → *Vault* → **Change master
password…** (or `Ctrl+Shift+P`). Type the current password, then the new one twice. The vault is
saved with the new password straight away; its `.ibak` backup keeps the previous version, which
still opens with the old password, so delete it if the old password may be known to someone else.

| Shortcut (Ctrl → ⌘ on macOS) | Action |
|---|---|
| `Ctrl+N` on the unlock screen | Create a new vault |
| `Ctrl+F` / `Ctrl+K` | Search |
| `↑` `↓` | Move selection |
| `Enter` in search | Copy password |
| Double‑click an entry | Edit it |
| `Ctrl+C` / `Ctrl+B` | Copy password / username (clipboard clears after 30 s) |
| `Ctrl+R` | Reveal password for 15 s |
| `Ctrl+U` | Open website |
| `Ctrl+N` / `Ctrl+E` / `Ctrl+D` | New / edit / duplicate entry |
| `Delete` | Delete entry (asks first) |
| `Enter` / `Ctrl+Enter` in editor | Save (in notes `Enter` is a new line; `Esc` cancels) |
| `Ctrl+Shift+P` | Change the master password |
| `Ctrl+L` | Lock (also automatic after 5 min idle) |
| `Ctrl+,` | Settings |
| `Ctrl+W` | Close the window, as its close button does (closes Settings when open; ignored while another dialog is open) |
| `Ctrl+Q` | Quit |

### Tray, global shortcut and auto‑lock

* **Tray icon** (Linux: KDE, GNOME with the AppIndicator extension, etc.): left‑click opens
  Keywhere; the menu has *Open*, *Lock* and *Quit*. It never shows entry titles.
* **Closing the window locks the vault and hides Keywhere** to the tray (no taskbar entry); the tray
  icon brings back the unlock screen. Settings → *Closing the window* → *Hide, keep unlocked* instead **keeps the vault
  unlocked** in the background: the hidden session then still auto‑locks after the idle time, on screen lock / sleep,
  via tray → *Lock*, and on quit. *Quit* makes closing lock the vault, clear the clipboard and exit, with no tray
  icon left running. Without a tray, closing locks and quits.
* **Global shortcut:** Keywhere is single‑instance. Bind any key to the command `keywhere --show`
  (KDE: *System Settings → Keyboard → Shortcuts → Add New → Command*; GNOME: *Settings → Keyboard →
  Custom Shortcuts*; Windows: a desktop or Start menu shortcut to `Keywhere.exe --show`
  with a *Shortcut key* in its properties). It brings Keywhere to the front with search focused, or the unlock field if locked.
  Opening a vault from the file manager while Keywhere runs hands it to the running copy.
* **Auto‑lock** after 5 min idle (configurable), when the screen locks (logind / ScreenSaver) and before the system
  sleeps.
* **Clipboard:** copied secrets are marked *exclude from history* (KDE Klipper hint, Windows
  history/cloud exclusion, macOS concealed type) and cleared after 30 s (configurable), on lock and
  on quit.

macOS/Windows: auto‑lock on screen lock, user switch and sleep (Windows also when the display
turns off), clipboard protection and the tray icon (menu bar on macOS, notification area on
Windows: Open Keywhere / Lock / Quit) work; the window is kept out of screen captures. Closing the window
locks and hides to the tray as on Linux (same setting, including *Quit*); on macOS the Dock icon brings it back.

### Settings and language

The gear button (or `Ctrl+,` / `⌘,`) opens **Settings**: auto‑lock time (1–60 min or never),
clipboard clear time (5–120 s), what closing the window does (lock and hide — the default —,
hide and keep unlocked, or quit), the **theme** (System, Dark — the default —, Light) and the **language**
(System, English, Română). Settings apply immediately and are stored in
`settings` under `~/.config/keywhere/` (Linux), `~/Library/Application Support/keywhere/` (macOS)
or `%APPDATA%\keywhere\` (Windows); never secrets. Translations live in
`crates/keywhere-app/src/i18n.rs`; adding a language is one column there.

### Updates

On first start Keywhere asks whether it may check GitHub for new versions at startup; nothing
happens on the network until you answer. Settings → Updates has the same switch and a **Check
now** button. When a new version is out, the AppImage, the macOS app, and on Windows the
portable exe or the per-user setup install offer **Update and restart**: Keywhere downloads the new version, checks it against a
manifest signed with Keywhere's release key (the public key is built into the app), swaps it in
place, locks and restarts. Copies installed by a package manager, built from source, or in a
folder Keywhere can't write only get a notice with a link. The notice, and Settings → Updates,
list what changed in the new version, with a **More…** link to the full release notes. Details:
[SECURITY.md](SECURITY.md#updates) and [docs/releasing.md](docs/releasing.md).

### Password Gorilla / Password Safe v2 files

Keywhere opens legacy **v2** files (Password Gorilla's `.dat`) and **saves them back as v2**, so
older apps keep working with the same file. Keywhere still shows and stores every field (URL,
e‑mail, history…); older apps simply don't display the extras. Text is written as UTF‑8 (Gorilla
honours this; Password Safe 3 reads it with a UTF‑8 system locale). A banner explains v2's
weaknesses (unstretched SHA‑1 key, no tamper detection) and offers **Upgrade to v3…**, which writes
`name.psafe3` next to the original and switches to it, leaving the v2 file untouched.

Saving is safe for synced folders: Keywhere refuses to overwrite a vault that changed on disk
since you opened it (another device, Password Safe, Gorilla) and asks you what to do. It also
honours Password Safe's `.plk` lock file and opens read‑only while another app has the vault.

## Why

* **Password Gorilla** is discontinued and its Tcl/Tk UI shows its age.
* **Password Safe** is solid but cluttered.

Keywhere keeps the format you already have and adds a calm, keyboard‑first UI built with
[GPUI](https://gpui.rs) (the GPU‑accelerated Rust UI framework behind Zed).

## Who it's for

* People who already keep their passwords in a Password Safe or Password Gorilla vault, mainly on
  Linux and macOS, and want a maintained desktop app for it. The file stays in the same format, so
  you can go back to the old apps at any time.
* People who want one local encrypted file in a folder they sync themselves, and a quiet UI.

If you're happy with the password manager you use now, there's no need to switch.

**Not planned:** browser autofill, a mobile app, TOTP codes, passkeys, YubiKey unlock, and cloud
sync or accounts. On a phone, use any psafe3‑compatible mobile app with the same file.

## Features (roadmap: [docs/PLAN.md](docs/PLAN.md))

- Create, open and save `.psafe3` files, interoperable with Password Safe 1.x and Password Gorilla; open and
  save Password Gorilla v2 `.dat` files, with an upgrade to v3
- Three‑pane browser with resizable panes: smart views (favorites, weak, reused, expiring), group tree,
  instant search, detail card; drag entries onto a group, or groups onto each other, to reorganize
- One‑click copy with clipboard auto‑clear and clipboard‑history exclusion
- Auto‑lock on idle, sleep and screen lock
- Tray icon (Open Keywhere / Lock / Quit), `keywhere --show` for a global shortcut, password generator, expiry view
- Opt‑in, signed in‑app updates (AppImage, macOS app, Windows portable / per‑user setup)
- Dark and light themes; English and Romanian
- Linux; macOS and Windows as unsigned previews

Mockups: [docs/mockups/keywhere-mockups.html](docs/mockups/keywhere-mockups.html)

## Security

Threat model: [docs/security/threat-model.md](docs/security/threat-model.md). The engine uses the
RustCrypto crates (`twofish`, `cbc`, `sha2`, `hmac`), constant‑time checks, authenticate‑before‑parse,
input size caps, zeroized secrets and an atomic, verified save with a `.ibak` backup. What it
protects and what it can't: [SECURITY.md](SECURITY.md). Please report vulnerabilities privately via GitHub Security Advisories.

## Build

```sh
cargo test -p keywhere-core      # vault engine tests
cargo +nightly fuzz list         # in fuzz/: fuzz targets, see fuzz/README.md
cargo run --release -p keywhere  # desktop app (Linux needs wayland/x11, xkbcommon, vulkan dev libs)
```

UI checks: `tools/e2e/run.sh` drives the release binary on a virtual X display (see the script's
header), and `tools/screenshots/shoot.sh` screenshots screens on a hidden KDE screen (see
[tools/screenshots/README.md](tools/screenshots/README.md)).

On macOS, building needs full Xcode for the Metal shader compiler (`metal`); the Command Line
Tools alone aren't enough. Without Xcode, add `--features gpui_platform/runtime_shaders` (shaders are then
compiled when the app starts). The prebuilt app doesn't need Xcode.

## Fonts

The UI bundles [Inter](https://rsms.me/inter/) (SIL Open Font License 1.1, `assets/fonts/Inter-LICENSE.txt`).

## License

MIT, see [LICENSE](LICENSE).
