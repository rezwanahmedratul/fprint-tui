use std::collections::BTreeSet;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::fprintd::{BackendCommand, FprintEvent, VerifyTarget};
use crate::messages::{enroll_status_message, error_message, verify_status_message};
use crate::model::{Finger, FingerSlot, Hand, ReaderInfo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    DeleteFinger(FingerSlot),
    DeleteAll,
    ReenrollDeleteFirst(FingerSlot),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modal {
    Enroll {
        slot: FingerSlot,
        completed_stages: u32,
        total_stages: u32,
        status: String,
        finished_error: bool,
        finger_needed: bool,
        finger_present: bool,
    },
    Verify {
        target: VerifyTarget,
        matched_slot: Option<FingerSlot>,
        status: String,
        finished_error: bool,
        finger_needed: bool,
        finger_present: bool,
    },
    Confirm {
        action: ConfirmAction,
        prompt: String,
        selected_yes: bool,
    },
}

pub struct App {
    pub reader: Option<ReaderInfo>,
    pub enrolled: BTreeSet<String>,
    pub selected: FingerSlot,
    pub modal: Option<Modal>,
    pub toast: Option<Toast>,
    pub claim_active: bool,
    pub should_quit: bool,
    pub loading: bool,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            reader: None,
            enrolled: BTreeSet::new(),
            selected: FingerSlot::new(Hand::Left, Finger::Thumb),
            modal: None,
            toast: None,
            claim_active: false,
            should_quit: false,
            loading: true,
        }
    }

    pub fn is_enrolled(&self, slot: FingerSlot) -> bool {
        self.enrolled.contains(slot.as_fprintd_name())
    }

    pub fn enrolled_count(&self) -> usize {
        self.enrolled.len()
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Vec<BackendCommand> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return vec![BackendCommand::Shutdown];
        }

        if self.modal.is_some() {
            return self.handle_modal_key(key);
        }

        self.handle_main_key(key)
    }

    fn handle_modal_key(&mut self, key: KeyEvent) -> Vec<BackendCommand> {
        match self.modal.take() {
            Some(Modal::Confirm {
                action,
                prompt,
                selected_yes,
            }) => match key.code {
                KeyCode::Left
                | KeyCode::Right
                | KeyCode::Char('h')
                | KeyCode::Char('l')
                | KeyCode::Tab => {
                    self.modal = Some(Modal::Confirm {
                        action,
                        prompt,
                        selected_yes: !selected_yes,
                    });
                    vec![]
                }
                KeyCode::Char('y') | KeyCode::Char('Y') => self.confirm_action(action),
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.cancel_confirm_action(action)
                }
                KeyCode::Enter => {
                    if selected_yes {
                        self.confirm_action(action)
                    } else {
                        self.cancel_confirm_action(action)
                    }
                }
                _ => {
                    self.modal = Some(Modal::Confirm {
                        action,
                        prompt,
                        selected_yes,
                    });
                    vec![]
                }
            },
            Some(modal @ Modal::Enroll { finished_error, .. })
            | Some(modal @ Modal::Verify { finished_error, .. }) => {
                if finished_error {
                    return vec![];
                }
                if key.code == KeyCode::Esc {
                    return vec![BackendCommand::Cancel];
                }
                self.modal = Some(modal);
                vec![]
            }
            None => vec![],
        }
    }

    fn confirm_action(&mut self, action: ConfirmAction) -> Vec<BackendCommand> {
        match action {
            ConfirmAction::DeleteFinger(slot) => {
                self.claim_active = true;
                vec![BackendCommand::DeleteFinger { slot }]
            }
            ConfirmAction::DeleteAll => {
                self.claim_active = true;
                vec![BackendCommand::DeleteAll]
            }
            ConfirmAction::ReenrollDeleteFirst(slot) => {
                let total_stages = self
                    .reader
                    .as_ref()
                    .map_or(0, |r| r.num_enroll_stages);
                self.modal = Some(Modal::Enroll {
                    slot,
                    completed_stages: 0,
                    total_stages,
                    status: "Removing old print and starting enrollment…".to_string(),
                    finished_error: false,
                    finger_needed: false,
                    finger_present: false,
                });
                vec![BackendCommand::ConfirmReenrollDeleteAndStart { slot }]
            }
        }
    }

    fn cancel_confirm_action(&mut self, action: ConfirmAction) -> Vec<BackendCommand> {
        match action {
            ConfirmAction::ReenrollDeleteFirst(_) => vec![BackendCommand::Cancel],
            ConfirmAction::DeleteFinger(_) | ConfirmAction::DeleteAll => vec![],
        }
    }

    fn handle_main_key(&mut self, key: KeyEvent) -> Vec<BackendCommand> {
        match key.code {
            KeyCode::Left | KeyCode::Char('h') => self.selected = self.selected.move_left(),
            KeyCode::Right | KeyCode::Char('l') => self.selected = self.selected.move_right(),
            KeyCode::Up | KeyCode::Char('k') => self.selected = self.selected.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.selected = self.selected.move_down(),
            KeyCode::Enter | KeyCode::Char('e') => {
                if self.reader.is_none() {
                    self.toast = Some(Toast {
                        kind: ToastKind::Error,
                        message: "No reader connected. Press R to retry.".to_string(),
                    });
                    return vec![];
                }
                let slot = self.selected;
                let total_stages = self.reader.as_ref().map_or(0, |r| r.num_enroll_stages);
                self.claim_active = true;
                self.toast = None;
                self.modal = Some(Modal::Enroll {
                    slot,
                    completed_stages: 0,
                    total_stages,
                    status: "Starting enrollment…".to_string(),
                    finished_error: false,
                    finger_needed: false,
                    finger_present: false,
                });
                return vec![BackendCommand::StartEnroll { slot }];
            }
            KeyCode::Char('v') => {
                if self.reader.is_none() {
                    self.toast = Some(Toast {
                        kind: ToastKind::Error,
                        message: "No reader connected. Press R to retry.".to_string(),
                    });
                    return vec![];
                }
                if !self.is_enrolled(self.selected) {
                    self.toast = Some(Toast {
                        kind: ToastKind::Info,
                        message: format!("{} is not enrolled.", self.selected.label()),
                    });
                    return vec![];
                }
                let target = VerifyTarget::Finger(self.selected);
                self.claim_active = true;
                self.toast = None;
                self.modal = Some(Modal::Verify {
                    target,
                    matched_slot: None,
                    status: "Starting verification…".to_string(),
                    finished_error: false,
                    finger_needed: false,
                    finger_present: false,
                });
                return vec![BackendCommand::StartVerify { target }];
            }
            KeyCode::Char('V') => {
                if self.reader.is_none() {
                    self.toast = Some(Toast {
                        kind: ToastKind::Error,
                        message: "No reader connected. Press R to retry.".to_string(),
                    });
                    return vec![];
                }
                if self.enrolled.is_empty() {
                    self.toast = Some(Toast {
                        kind: ToastKind::Info,
                        message: "No enrolled fingerprints to verify.".to_string(),
                    });
                    return vec![];
                }
                let target = VerifyTarget::Any;
                self.claim_active = true;
                self.toast = None;
                self.modal = Some(Modal::Verify {
                    target,
                    matched_slot: None,
                    status: "Starting verification…".to_string(),
                    finished_error: false,
                    finger_needed: false,
                    finger_present: false,
                });
                return vec![BackendCommand::StartVerify { target }];
            }
            KeyCode::Char('d') => {
                if !self.is_enrolled(self.selected) {
                    self.toast = Some(Toast {
                        kind: ToastKind::Info,
                        message: format!("{} is already empty.", self.selected.label()),
                    });
                    return vec![];
                }
                let slot = self.selected;
                self.modal = Some(Modal::Confirm {
                    action: ConfirmAction::DeleteFinger(slot),
                    prompt: format!("Delete enrolled print for {}?", slot.label()),
                    selected_yes: false,
                });
            }
            KeyCode::Char('D') => {
                if self.enrolled.is_empty() {
                    self.toast = Some(Toast {
                        kind: ToastKind::Info,
                        message: "No enrolled fingerprints to delete.".to_string(),
                    });
                    return vec![];
                }
                self.modal = Some(Modal::Confirm {
                    action: ConfirmAction::DeleteAll,
                    prompt: format!("Delete all {} enrolled prints?", self.enrolled_count()),
                    selected_yes: false,
                });
            }
            KeyCode::Char('R') => {
                self.loading = true;
                self.toast = None;
                return vec![BackendCommand::Refresh];
            }
            KeyCode::Char('q') => {
                self.should_quit = true;
                return vec![BackendCommand::Shutdown];
            }
            _ => {}
        }
        vec![]
    }

    pub fn handle_event(&mut self, event: FprintEvent) -> Vec<BackendCommand> {
        match event {
            FprintEvent::Loaded { reader, enrolled } => {
                self.reader = Some(reader);
                self.enrolled = enrolled
                    .into_iter()
                    .map(|s| s.as_fprintd_name().to_string())
                    .collect();
                self.loading = false;
            }
            FprintEvent::EnrollStarted { slot } => {
                let total_stages = self.reader.as_ref().map_or(0, |r| r.num_enroll_stages);
                let prompt = self
                    .reader
                    .as_ref()
                    .map_or("Scan finger", |r| r.scan_type.prompt());
                self.claim_active = true;
                self.modal = Some(Modal::Enroll {
                    slot,
                    completed_stages: 0,
                    total_stages,
                    status: prompt.to_string(),
                    finished_error: false,
                    finger_needed: false,
                    finger_present: false,
                });
            }
            FprintEvent::EnrollNeedsDeleteBeforeReenroll { slot } => {
                self.modal = Some(Modal::Confirm {
                    action: ConfirmAction::ReenrollDeleteFirst(slot),
                    prompt: format!(
                        "This reader requires deleting {} before re-enrolling. Delete existing print and start scanning? [y/N]",
                        slot.label()
                    ),
                    selected_yes: false,
                });
            }
            FprintEvent::EnrollStatus { result, done } => {
                let msg = enroll_status_message(&result).to_string();
                if result == "enroll-stage-passed" {
                    if let Some(Modal::Enroll {
                        completed_stages,
                        total_stages,
                        status,
                        ..
                    }) = &mut self.modal
                    {
                        *completed_stages = (*completed_stages + 1).min(*total_stages);
                        *status = msg;
                    }
                } else if result == "enroll-completed" {
                    let slot = match self.modal.take() {
                        Some(Modal::Enroll { slot, .. }) => Some(slot),
                        _ => None,
                    };
                    if let Some(slot) = slot {
                        self.enrolled.insert(slot.as_fprintd_name().to_string());
                        self.toast = Some(Toast {
                            kind: ToastKind::Success,
                            message: format!("Enrolled {}.", slot.label()),
                        });
                    } else {
                        self.toast = Some(Toast {
                            kind: ToastKind::Success,
                            message: msg,
                        });
                    }
                } else if done {
                    if let Some(Modal::Enroll {
                        status,
                        finished_error,
                        finger_needed,
                        finger_present,
                        ..
                    }) = &mut self.modal
                    {
                        *status = msg;
                        *finished_error = true;
                        *finger_needed = false;
                        *finger_present = false;
                    }
                } else if let Some(Modal::Enroll { status, .. }) = &mut self.modal {
                    *status = msg;
                }
            }
            FprintEvent::VerifyStarted { target } => {
                let prompt = self
                    .reader
                    .as_ref()
                    .map_or("Scan finger", |r| r.scan_type.prompt());
                self.claim_active = true;
                self.modal = Some(Modal::Verify {
                    target,
                    matched_slot: None,
                    status: prompt.to_string(),
                    finished_error: false,
                    finger_needed: false,
                    finger_present: false,
                });
            }
            FprintEvent::VerifyFingerSelected { slot } => {
                if let Some(Modal::Verify { matched_slot, .. }) = &mut self.modal {
                    *matched_slot = Some(slot);
                }
            }
            FprintEvent::VerifyStatus { result, done } => {
                let msg = verify_status_message(&result).to_string();
                if result == "verify-match" {
                    let label = match self.modal.take() {
                        Some(Modal::Verify {
                            matched_slot: Some(slot),
                            ..
                        })
                        | Some(Modal::Verify {
                            target: VerifyTarget::Finger(slot),
                            ..
                        }) => Some(slot.label()),
                        _ => None,
                    };
                    let toast_msg = match label {
                        Some(name) => format!("Verified: {name} matched."),
                        None => msg,
                    };
                    self.toast = Some(Toast {
                        kind: ToastKind::Success,
                        message: toast_msg,
                    });
                } else if done {
                    if let Some(Modal::Verify {
                        status,
                        finished_error,
                        finger_needed,
                        finger_present,
                        ..
                    }) = &mut self.modal
                    {
                        *status = msg;
                        *finished_error = true;
                        *finger_needed = false;
                        *finger_present = false;
                    }
                } else if let Some(Modal::Verify { status, .. }) = &mut self.modal {
                    *status = msg;
                }
            }
            FprintEvent::FingerPresenceChanged {
                finger_needed,
                finger_present,
            } => match &mut self.modal {
                Some(Modal::Enroll {
                    finger_needed: n,
                    finger_present: p,
                    ..
                })
                | Some(Modal::Verify {
                    finger_needed: n,
                    finger_present: p,
                    ..
                }) => {
                    *n = finger_needed;
                    *p = finger_present;
                }
                _ => {}
            },
            FprintEvent::DeleteCompleted { slot } => {
                match slot {
                    Some(s) => {
                        self.enrolled.remove(s.as_fprintd_name());
                        self.toast = Some(Toast {
                            kind: ToastKind::Success,
                            message: format!("Deleted {}.", s.label()),
                        });
                    }
                    None => {
                        self.enrolled.clear();
                        self.toast = Some(Toast {
                            kind: ToastKind::Success,
                            message: "Deleted all enrolled prints.".to_string(),
                        });
                    }
                }
            }
            FprintEvent::ClaimReleased => {
                self.claim_active = false;
            }
            FprintEvent::Error { raw } => {
                let msg = error_message(&raw);
                self.loading = false;
                match &mut self.modal {
                    Some(Modal::Enroll {
                        status,
                        finished_error,
                        finger_needed,
                        finger_present,
                        ..
                    })
                    | Some(Modal::Verify {
                        status,
                        finished_error,
                        finger_needed,
                        finger_present,
                        ..
                    }) => {
                        *status = msg.clone();
                        *finished_error = true;
                        *finger_needed = false;
                        *finger_present = false;
                    }
                    _ => {}
                }
                self.toast = Some(Toast {
                    kind: ToastKind::Error,
                    message: msg,
                });
            }
        }
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyModifiers};

    use super::*;
    use crate::model::ScanType;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn loaded_app(enrolled: Vec<FingerSlot>) -> App {
        let mut app = App::new();
        let cmds = app.handle_event(FprintEvent::Loaded {
            reader: ReaderInfo {
                name: "Synaptics Sensors".to_string(),
                scan_type: ScanType::Press,
                num_enroll_stages: 9,
            },
            enrolled,
        });
        assert!(cmds.is_empty());
        app
    }

    #[test]
    fn grid_navigation_supports_arrows_and_hjkl_with_clamping() {
        let mut app = loaded_app(vec![]);
        assert_eq!(app.selected, FingerSlot::new(Hand::Left, Finger::Thumb));

        app.handle_key(key(KeyCode::Char('l')));
        assert_eq!(app.selected, FingerSlot::new(Hand::Right, Finger::Thumb));

        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.selected, FingerSlot::new(Hand::Right, Finger::Index));

        app.handle_key(key(KeyCode::Left));
        assert_eq!(app.selected, FingerSlot::new(Hand::Left, Finger::Index));

        app.handle_key(key(KeyCode::Up));
        app.handle_key(key(KeyCode::Up));
        assert_eq!(app.selected, FingerSlot::new(Hand::Left, Finger::Thumb));

        for _ in 0..10 {
            app.handle_key(key(KeyCode::Down));
        }
        assert_eq!(app.selected, FingerSlot::new(Hand::Left, Finger::Little));
    }

    #[test]
    fn delete_single_and_delete_all_confirm_dialogs_default_to_cancel() {
        let right_index = FingerSlot::new(Hand::Right, Finger::Index);
        let mut app = loaded_app(vec![right_index]);
        app.selected = right_index;

        // Pressing Enter on default (No/Cancel) does not delete
        let cmds = app.handle_key(key(KeyCode::Char('d')));
        assert!(cmds.is_empty());
        assert!(matches!(
            app.modal,
            Some(Modal::Confirm {
                action: ConfirmAction::DeleteFinger(slot),
                selected_yes: false,
                ..
            }) if slot == right_index
        ));

        let cmds = app.handle_key(key(KeyCode::Enter));
        assert!(cmds.is_empty());
        assert!(app.modal.is_none());

        // Delete all also defaults to cancel, and 'y' confirms
        app.handle_key(key(KeyCode::Char('D')));
        assert!(matches!(
            app.modal,
            Some(Modal::Confirm {
                action: ConfirmAction::DeleteAll,
                selected_yes: false,
                ..
            })
        ));
        let cmds = app.handle_key(key(KeyCode::Char('y')));
        assert_eq!(cmds, vec![BackendCommand::DeleteAll]);
        assert!(app.claim_active);
    }

    #[test]
    fn reenroll_tries_enroll_start_first_and_only_prompts_delete_on_already_enrolled() {
        let right_index = FingerSlot::new(Hand::Right, Finger::Index);
        let mut app = loaded_app(vec![right_index]);
        app.selected = right_index;

        let cmds = app.handle_key(key(KeyCode::Enter));
        assert_eq!(cmds, vec![BackendCommand::StartEnroll { slot: right_index }]);
        assert!(app.claim_active);

        // Backend signals that fprintd requires deleting first
        let cmds = app.handle_event(FprintEvent::EnrollNeedsDeleteBeforeReenroll {
            slot: right_index,
        });
        assert!(cmds.is_empty());
        assert!(matches!(
            app.modal,
            Some(Modal::Confirm {
                action: ConfirmAction::ReenrollDeleteFirst(slot),
                selected_yes: false,
                ..
            }) if slot == right_index
        ));

        // Cancelling releases the claim without deleting
        let cmds = app.handle_key(key(KeyCode::Esc));
        assert_eq!(cmds, vec![BackendCommand::Cancel]);
        assert!(app.modal.is_none());

        // Confirming restarts with DeleteEnrolledFinger + EnrollStart under same claim
        app.handle_key(key(KeyCode::Char('e')));
        app.handle_event(FprintEvent::EnrollNeedsDeleteBeforeReenroll {
            slot: right_index,
        });
        let cmds = app.handle_key(key(KeyCode::Char('y')));
        assert_eq!(
            cmds,
            vec![BackendCommand::ConfirmReenrollDeleteAndStart { slot: right_index }]
        );
    }

    #[test]
    fn enroll_tracks_stage_progress_auto_closes_on_complete_and_stays_open_on_failure() {
        let left_index = FingerSlot::new(Hand::Left, Finger::Index);
        let mut app = loaded_app(vec![]);
        app.selected = left_index;

        app.handle_key(key(KeyCode::Char('e')));
        app.handle_event(FprintEvent::EnrollStarted { slot: left_index });

        app.handle_event(FprintEvent::EnrollStatus {
            result: "enroll-stage-passed".to_string(),
            done: false,
        });
        assert!(matches!(
            app.modal,
            Some(Modal::Enroll {
                completed_stages: 1,
                total_stages: 9,
                finished_error: false,
                ..
            })
        ));

        app.handle_event(FprintEvent::FingerPresenceChanged {
            finger_needed: true,
            finger_present: true,
        });
        assert!(matches!(
            app.modal,
            Some(Modal::Enroll {
                finger_needed: true,
                finger_present: true,
                ..
            })
        ));

        // Success auto-dismisses modal, marks enrolled, shows toast, releases claim
        app.handle_event(FprintEvent::EnrollStatus {
            result: "enroll-completed".to_string(),
            done: true,
        });
        assert!(app.modal.is_none());
        assert!(app.is_enrolled(left_index));
        assert!(matches!(app.toast, Some(Toast { kind: ToastKind::Success, .. })));

        // Failure keeps modal open until user presses a key
        app.selected = FingerSlot::new(Hand::Left, Finger::Middle);
        app.handle_key(key(KeyCode::Enter));
        app.handle_event(FprintEvent::EnrollStarted {
            slot: FingerSlot::new(Hand::Left, Finger::Middle),
        });
        app.handle_event(FprintEvent::EnrollStatus {
            result: "enroll-unknown-error".to_string(),
            done: true,
        });
        assert!(matches!(
            app.modal,
            Some(Modal::Enroll {
                finished_error: true,
                ..
            })
        ));
        let cmds = app.handle_key(key(KeyCode::Char(' ')));
        assert!(cmds.is_empty());
        assert!(app.modal.is_none());
    }

    #[test]
    fn verify_any_records_selected_finger_and_auto_closes_on_match() {
        let right_index = FingerSlot::new(Hand::Right, Finger::Index);
        let mut app = loaded_app(vec![right_index]);

        let cmds = app.handle_key(key(KeyCode::Char('V')));
        assert_eq!(
            cmds,
            vec![BackendCommand::StartVerify {
                target: VerifyTarget::Any
            }]
        );
        app.handle_event(FprintEvent::VerifyStarted {
            target: VerifyTarget::Any,
        });
        app.handle_event(FprintEvent::VerifyFingerSelected { slot: right_index });
        assert!(matches!(
            app.modal,
            Some(Modal::Verify {
                target: VerifyTarget::Any,
                matched_slot: Some(slot),
                ..
            }) if slot == right_index
        ));

        app.handle_event(FprintEvent::VerifyStatus {
            result: "verify-match".to_string(),
            done: true,
        });
        assert!(app.modal.is_none());
        assert!(
            app.toast
                .as_ref()
                .is_some_and(|t| t.kind == ToastKind::Success && t.message.contains("Right Index"))
        );
    }

    #[test]
    fn esc_cancels_active_scan_and_quit_sends_shutdown() {
        let mut app = loaded_app(vec![]);
        app.handle_key(key(KeyCode::Enter));
        app.handle_event(FprintEvent::EnrollStarted { slot: app.selected });

        let cmds = app.handle_key(key(KeyCode::Esc));
        assert_eq!(cmds, vec![BackendCommand::Cancel]);
        assert!(app.modal.is_none());

        app.handle_event(FprintEvent::ClaimReleased);
        assert!(!app.claim_active);

        let cmds = app.handle_key(key(KeyCode::Char('q')));
        assert_eq!(cmds, vec![BackendCommand::Shutdown]);
        assert!(app.should_quit);
    }

    #[test]
    fn ctrl_c_quits_even_while_modal_is_open() {
        let mut app = loaded_app(vec![]);
        app.handle_key(key(KeyCode::Enter));
        let cmds = app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert_eq!(cmds, vec![BackendCommand::Shutdown]);
        assert!(app.should_quit);
    }

    #[test]
    fn dbus_error_shows_banner_and_r_retries_refresh() {
        let mut app = App::new();
        app.handle_event(FprintEvent::Error {
            raw: "net.reactivated.Fprint.Error.AlreadyInUse".to_string(),
        });
        assert!(
            app.toast
                .as_ref()
                .is_some_and(|t| t.kind == ToastKind::Error && t.message.contains("in use"))
        );

        let cmds = app.handle_key(key(KeyCode::Char('R')));
        assert_eq!(cmds, vec![BackendCommand::Refresh]);
        assert!(app.loading);
    }
}
