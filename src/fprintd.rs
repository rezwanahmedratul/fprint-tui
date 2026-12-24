use crate::model::{FingerSlot, ReaderInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyTarget {
    Finger(FingerSlot),
    Any,
}

impl VerifyTarget {
    pub fn as_fprintd_name(self) -> &'static str {
        match self {
            Self::Finger(slot) => slot.as_fprintd_name(),
            Self::Any => "any",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendCommand {
    Refresh,
    StartEnroll { slot: FingerSlot },
    ConfirmReenrollDeleteAndStart { slot: FingerSlot },
    StartVerify { target: VerifyTarget },
    DeleteFinger { slot: FingerSlot },
    DeleteAll,
    Cancel,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FprintEvent {
    Loaded {
        reader: ReaderInfo,
        enrolled: Vec<FingerSlot>,
    },
    EnrollStarted {
        slot: FingerSlot,
    },
    EnrollStatus {
        result: String,
        done: bool,
    },
    EnrollNeedsDeleteBeforeReenroll {
        slot: FingerSlot,
    },
    VerifyStarted {
        target: VerifyTarget,
    },
    VerifyFingerSelected {
        slot: FingerSlot,
    },
    VerifyStatus {
        result: String,
        done: bool,
    },
    FingerPresenceChanged {
        finger_needed: bool,
        finger_present: bool,
    },
    DeleteCompleted {
        slot: Option<FingerSlot>,
    },
    ClaimReleased,
    Error {
        raw: String,
    },
}
