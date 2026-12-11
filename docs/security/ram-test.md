# RAM residue test — results

GPUI 0.2.2 (2026-11-20, Linux/KDE Wayland).

Method: `tools/memtest/scan.py` launches Keywhere (dev build) as a child,
reads `/proc/<pid>/maps` + `/proc/<pid>/mem` (≈ 614 MB scanned), and searches
for the master password and all 20 passwords of the demo vault (UTF‑8 and
UTF‑16LE).

| Scenario | Unlocked | 4 s after lock | 10 s after lock |
|---|---|---|---|
| Release hardening (`PR_SET_DUMPABLE=0`) | memory unreadable (EACCES), even for the parent | unreadable | unreadable |
| Real unlock path (password typed into the field) | master password **absent**; each vault password **exactly once** | **0 / 21** | **0 / 21** |
| Copy a password, then lock — before the zeroizing allocator | — | 1 vault password left (clipboard backend's freed buffer) | 1 left |
| Copy a password, then lock — with `ZeroizeOnFree` allocator | — | **0 vault passwords** | **0** |
| Reveal a password, then lock — before the layout fix | — | 2 copies of the revealed password (live `Arc<str>`) | 2 |
| Reveal a password, then lock — with the layout fix | — | **0 vault passwords** | **0** |

Notes
* Only the stretched key is kept while unlocked; the master password itself is
  wiped right after key derivation.
* `alloc.rs` installs a global allocator that zeroes every freed block, so
  copies made by libraries (clipboard backend, GPUI text caches, `String`
  growth) don't survive in freed heap.
* The reveal residue was a dependency bug: taffy 0.9's `TaffyTree::clear()`
  keeps its `node_context_data`, so GPUI's text‑measure closures (each owning
  a clone of the displayed `SharedString`) outlived their frame until their
  slot was reused. A locked screen has fewer nodes, so they lived forever and
  `secret_text` could never wipe them. The vendored GPUI 0.2.2 built a fresh
  layout tree per frame; GPUI 0.3 drops measure closures at frame end itself.
  Lock also clears GPUI's line‑layout cache.
* Outside the process: the compositor holds the clipboard selection until it
  is cleared (30 s by default, on lock and on quit); clipboard managers are
  told to ignore it (`x-kde-passwordManagerHint`, etc.).
* Not covered by this test: swap/hibernation (see the memory audit), GPU
  memory, and other processes' copies.

## GPUI 0.3 (2026-12-11, Linux/KDE Wayland, headless kwin)

Same method; 21 demo passwords plus the master password, ≈ 400 MB scanned.

| Scenario | Unlocked | 4 s after lock | 10 s after lock |
|---|---|---|---|
| Release hardening (`PR_SET_DUMPABLE=0`) | unreadable (EACCES) | unreadable | unreadable |
| Real unlock path | master password **absent**; each vault password once | **0 / 22** | **0 / 22** |
| Copy a password, then lock | — | **0 vault passwords** | **0** |
| Reveal a password, then lock — `SharedString` child | — | **1** copy of the revealed password | 1 |
| Reveal a password, then lock — `SecretText` | — | **0 vault passwords** | **0** |

(Copy and reveal start pre‑unlocked with the master password in the
environment, so it stays in memory there: a harness artefact.)

* GPUI 0.3's `SharedString` is a `SmolStr`, which stores strings of up to 23
  bytes (most passwords) inline instead of sharing an `Arc`. Elements live in
  a per‑frame arena (1 MiB chunks) that is reset but never zeroed or freed,
  so the zeroing allocator never sees it: a revealed password drawn as a
  `SharedString` child stayed there after lock.
* `secret_text::SecretText` draws a secret from its own heap box, so the
  arena only holds a pointer and the box is zeroed when freed. The text
  field's per‑frame row list is replaced rather than cleared, and lock
  overwrites 256 KiB of stack below the caller (`scrub_stack`).
* GPUI 0.3 also builds an accessibility tree with every text element;
  Keywhere turns it off (`Application::new_inaccessible`).
