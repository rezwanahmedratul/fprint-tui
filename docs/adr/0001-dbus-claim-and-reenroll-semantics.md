# 0001. Direct D-Bus, per-operation claims, and non-destructive re-enrollment

Date: 2026-12-24
Status: Accepted

## Context

`fprint-tui` manages a user's ten `fprintd` finger slots from an interactive terminal UI. Two alternatives existed for talking to `fprintd`:

1. Shelling out to `fprintd-list`, `fprintd-enroll`, `fprintd-delete`, and `fprintd-verify` and parsing stdout/stderr.
2. Calling `net.reactivated.Fprint.Manager` and `net.reactivated.Fprint.Device` directly over the system D-Bus.

Separately, leaving a reader claimed while idle breaks concurrent consumers (`sudo`, Polkit, lockscreen unlock), and naively deleting an existing fingerprint before starting a re-enrollment destroys a working print if the user cancels or fails mid-scan.

## Decision

1. **Direct D-Bus via `zbus`**: Speak directly to `net.reactivated.Fprint.Manager` and `net.reactivated.Fprint.Device` over async `zbus` + minimal `tokio`. Isolate D-Bus I/O in an async worker behind a `BackendCommand` / `FprintEvent` message boundary so the application state machine (`app.rs`) is pure and unit-testable without fingerprint hardware.
2. **Per-operation Claim lifetime**: Only call `Claim` when an active operation (`Enroll`, `Verify`, `Delete`) begins, and always call `Release` (after `EnrollStop`/`VerifyStop` if active) when returning to idle or exiting (including `Ctrl+C` and terminal cleanup).
3. **Non-destructive Re-enroll**: Try `EnrollStart(finger)` directly first. Only if `fprintd` rejects the call because the slot is already enrolled, prompt the user with an explicit confirmation defaulting to Cancel before calling `DeleteEnrolledFinger(finger)` and restarting enrollment.

## Consequences

- Clean, exact stage progress (`stage / num-enroll-stages`), real-time `EnrollStatus` / `VerifyStatus` / `VerifyFingerSelected` signals, and race-free cancellation via `EnrollStop` / `VerifyStop`.
- Users can leave `fprint-tui` open in another workspace without breaking `sudo`, Polkit, or lockscreen fingerprint unlock.
- Slightly more D-Bus error-handling surface (`AlreadyInUse`, `PermissionDenied`, disconnect/restart after suspend), mitigated by a non-panicking error banner and retry (`R`).
- Existing working fingerprints are never silently deleted on a cancelled or failed re-enrollment.
