# fprint-tui

An interactive terminal application for managing the ten `fprintd` fingerprint slots of the current user on the default fingerprint reader.

## Language

**Finger Slot**:
One of the ten canonical `fprintd` finger identifiers (`left-thumb`, `left-index-finger`, `left-middle-finger`, `left-ring-finger`, `left-little-finger`, `right-thumb`, `right-index-finger`, `right-middle-finger`, `right-ring-finger`, `right-little-finger`).
_Avoid_: Digit, print slot, finger ID

**Enrolled Print**:
A fingerprint template currently stored by `fprintd` for a specific **Finger Slot** of the current user on the default reader.
_Avoid_: Saved finger, fingerprint record

**Reader**:
The default fingerprint sensor exposed by `fprintd` (`GetDefaultDevice`), described by its name, scan type (`press` or `swipe`), and required enrollment stage count.
_Avoid_: Device, scanner, hardware

**Claim**:
Exclusive temporary ownership of the **Reader** held only while an active operation (enroll, verify, or delete) is running, and released immediately afterward so other callers (such as `sudo`, Polkit, or a lockscreen) remain unblocked.
_Avoid_: Lock, session, reservation

**Re-enroll**:
Replacing an existing **Enrolled Print** in the same **Finger Slot** without silently losing the old print if the new scan is cancelled or fails.
_Avoid_: Overwrite, reset finger, update print

**Enrollment Stage**:
One accepted scan step reported by the **Reader** toward the total stage count required to complete an enrollment.
_Avoid_: Step, pass, sample
