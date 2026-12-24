# fprint-tui Implementation Plan

## Goal

Build `fprint-tui`, a standalone Rust TUI (`ratatui` + `crossterm` + `zbus` + minimal `tokio`) that manages all 10 `fprintd` **Finger Slots** for the current user on the default **Reader**. Packaged with `flake.nix` (package + devShell) and MIT license so it can be pushed to GitHub and imported into a NixOS config.

## Non-Goals

- Multi-user or multi-reader pickers (current `$USER` and `GetDefaultDevice` only).
- Non-interactive / scriptable CLI subcommands (`--help` and `--version` only).
- Hardcoded hex/RGB theme colors (ANSI-only so terminal / Theme Engine colors apply automatically).

## Verified `fprintd` D-Bus Contract

Tested on `Synaptics Sensors` (`press`, `num-enroll-stages = 9`) at `/net/reactivated/Fprint/Device/0`:

- Service: `net.reactivated.Fprint` (system bus)
- Manager: `/net/reactivated/Fprint/Manager` (`net.reactivated.Fprint.Manager`)
  - `GetDefaultDevice() -> o`
- Device: `net.reactivated.Fprint.Device`
  - Methods:
    - `ListEnrolledFingers(username: s) -> as`
    - `Claim(username: s)`
    - `Release()`
    - `EnrollStart(finger_name: s)`
    - `EnrollStop()`
    - `VerifyStart(finger_name: s)` (pass `"any"` for verify-any)
    - `VerifyStop()`
    - `DeleteEnrolledFinger(finger_name: s)`
    - `DeleteEnrolledFingers2()`
  - Properties:
    - `name: s`
    - `scan-type: s` (`"press"` or `"swipe"`)
    - `num-enroll-stages: i`
    - `finger-needed: b`
    - `finger-present: b`
  - Signals:
    - `EnrollStatus(result: s, done: b)`
    - `VerifyFingerSelected(finger_name: s)`
    - `VerifyStatus(result: s, done: b)`

## Architecture

```
src/
├── main.rs        # CLI flags (--help/--version), terminal setup/teardown (incl. panic hook), tokio runtime, event loop
├── model.rs       # FingerSlot (10 canonical slots, Left/Right hand grouping, display labels), ReaderInfo, ScanType
├── fprintd.rs     # FprintBackend trait + FprintEvent enum + DbusFprintBackend (zbus system bus) + error translation
├── app.rs         # Pure state machine (AppState, Screen/Modal, Action, Key handling, Re-enroll fallback logic)
├── messages.rs    # Human-friendly mapping of EnrollStatus / VerifyStatus / D-Bus error strings
└── ui.rs          # ratatui rendering (ANSI-only): header, Left/Right panels, enroll/verify modal, confirm dialog, footer
```

Key design rule: `app.rs` and `messages.rs` depend only on `model.rs` and `FprintBackend` types — zero D-Bus or terminal I/O — so the entire state machine is unit-testable with a mock backend.

## UI & Keybindings

- **Main view**:
  - Compact header: device `name`, `scan-type` (`press` / `swipe`), `X / 10 enrolled`.
  - Side-by-side **Left Hand** and **Right Hand** panels (5 rows each: Thumb → Little finger), showing `● enrolled` / `○ empty` with ANSI highlight on the active cursor.
  - Inline status/error toast banner when needed (non-panicking error + `R` to retry/reconnect).
  - Bottom keybind hint bar.
  - Graceful `"Terminal too small"` message when below `60x16`.
- **Keybindings**:
  - `←`/`→` or `h`/`l`: Left Hand ↔ Right Hand
  - `↑`/`↓` or `j`/`k`: Thumb ↔ Little finger
  - `Enter` / `e`: Enroll (empty slot) or Re-enroll (enrolled slot)
  - `v`: Verify selected finger
  - `V`: Verify any enrolled finger
  - `d`: Delete selected finger (inline confirm, default No/Cancel)
  - `D`: Delete all enrolled fingers (inline confirm, default No/Cancel)
  - `R`: Refresh / reconnect from `fprintd`
  - `Esc`: Cancel active scan (`EnrollStop`/`VerifyStop` + `Release`) or close modal
  - `q` / `Ctrl+C`: Stop any active scan, `Release`, restore terminal, exit cleanly
- **Re-enroll fallback**:
  - On an already-enrolled slot, try `EnrollStart(finger)` first.
  - Only if `fprintd` returns an error indicating the finger is already enrolled, open confirm modal: `"This reader requires deleting <finger> before re-enrolling. Delete existing print and start scanning? [y/N]"` (default No/Cancel).
  - If user confirms, call `DeleteEnrolledFinger(finger)` then `EnrollStart(finger)` under the same claim.
- **Enroll / Verify modal**:
  - Centered modal with progress gauge (`completed_stages / num_enroll_stages`).
  - Prompt matching `scan-type` (`Press finger` vs `Swipe finger`).
  - Live `finger-present` / `finger-needed` indicator.
  - Friendly status text from `messages.rs`.
  - Auto-dismisses with a toast on `enroll-completed` or `verify-match`; waits for any key on failure so the user can read the reason.
  - On `verify-any`, displays the matched finger name emitted by `VerifyFingerSelected`.

## Phases (TDD slices)

1. **Scaffold repo & Nix flake**:
   - `git init`, `Cargo.toml` (`ratatui`, `crossterm`, `zbus`, `tokio` with `rt`, `macros`, `sync`, `time`, `thiserror`), `flake.nix` (`packages.default`, `devShells.default`, `checks`), `LICENSE` (MIT), `.gitignore`, `README.md`.
   - Verify `nix develop` / `cargo check` works cleanly.
2. **Domain model & message catalog (`model.rs`, `messages.rs`)**:
   - Write unit tests first for the 10 canonical `FingerSlot` IDs, Left/Right navigation math, display names, and every `fprintd` status/error translation (`enroll-stage-passed`, `enroll-completed`, `enroll-retry-scan`, `enroll-swipe-too-short`, `enroll-finger-not-centered`, `enroll-remove-and-retry`, `enroll-duplicate`, `enroll-data-full`, `enroll-disconnected`, `enroll-unknown-error`, `verify-match`, `verify-no-match`, `verify-retry-scan`, `verify-swipe-too-short`, `verify-finger-not-centered`, `verify-remove-and-retry`, `verify-disconnected`, `verify-unknown-error`, `AlreadyInUse`, `PermissionDenied`, `AlreadyEnrolled`).
3. **App state machine (`app.rs`)**:
   - Write unit tests first using a fake/mock command channel:
     - Grid navigation (`h/j/k/l`, arrows, clamping).
     - Delete single & delete all confirm dialogs default to Cancel.
     - Re-enroll tries `EnrollStart` first, only prompts delete on `AlreadyEnrolled`.
     - `Esc` cancels active scan and requests `Stop` + `Release`.
     - Enroll progress increments on `enroll-stage-passed`, auto-closes on `enroll-completed`, stays open on failure.
     - Verify-any records `VerifyFingerSelected` and shows matched finger name.
     - Claim is released after every operation completes, fails, or is cancelled.
     - D-Bus errors show inline banner and allow `R` to retry without panicking.
4. **D-Bus backend (`fprintd.rs`)**:
   - Implement `DbusFprintBackend` with `zbus` system connection, `ManagerProxy`, `DeviceProxy`, signal streams (`EnrollStatus`, `VerifyStatus`, `VerifyFingerSelected`), and property change watching (`finger-needed`, `finger-present`).
   - Run claim → operation → guaranteed `Stop` (if active) → `Release` inside a single async worker loop communicating with the UI via `tokio::sync::mpsc`.
5. **Terminal UI (`ui.rs`) & entrypoint (`main.rs`)**:
   - Implement ANSI-only `ratatui` views and `"Terminal too small"` guard.
   - Install panic hook + Drop guard so raw mode / alternate screen are always restored and active claim is released on exit.
   - Support `--help` and `--version`.
6. **Verify & package**:
   - `cargo test`, `cargo clippy --all-targets`, `cargo build --release`.
   - `nix build` and verify `./result/bin/fprint-tui --help`.
   - Smoke-test read-only startup against live `fprintd` on this machine (list enrolled fingers without modifying them).
   - Update `README.md` with Nix flake input usage example and keybindings.
