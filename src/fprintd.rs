use futures_util::StreamExt;
use tokio::sync::mpsc;
use zbus::proxy;
use zbus::zvariant::OwnedObjectPath;
use zbus::Connection;

use crate::messages::is_already_enrolled_error;
use crate::model::{FingerSlot, ReaderInfo, ScanType};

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

#[proxy(
    interface = "net.reactivated.Fprint.Manager",
    default_service = "net.reactivated.Fprint",
    default_path = "/net/reactivated/Fprint/Manager"
)]
trait Manager {
    fn get_default_device(&self) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "net.reactivated.Fprint.Device",
    default_service = "net.reactivated.Fprint"
)]
trait Device {
    fn list_enrolled_fingers(&self, username: &str) -> zbus::Result<Vec<String>>;
    fn claim(&self, username: &str) -> zbus::Result<()>;
    fn release(&self) -> zbus::Result<()>;
    fn enroll_start(&self, finger_name: &str) -> zbus::Result<()>;
    fn enroll_stop(&self) -> zbus::Result<()>;
    fn verify_start(&self, finger_name: &str) -> zbus::Result<()>;
    fn verify_stop(&self) -> zbus::Result<()>;
    fn delete_enrolled_finger(&self, finger_name: &str) -> zbus::Result<()>;
    fn delete_enrolled_fingers2(&self) -> zbus::Result<()>;

    #[zbus(property)]
    fn name(&self) -> zbus::Result<String>;

    #[zbus(property, name = "scan-type")]
    fn scan_type(&self) -> zbus::Result<String>;

    #[zbus(property, name = "num-enroll-stages")]
    fn num_enroll_stages(&self) -> zbus::Result<i32>;

    #[zbus(property, name = "finger-needed")]
    fn finger_needed(&self) -> zbus::Result<bool>;

    #[zbus(property, name = "finger-present")]
    fn finger_present(&self) -> zbus::Result<bool>;

    #[zbus(signal)]
    fn enroll_status(&self, result: String, done: bool) -> zbus::Result<()>;

    #[zbus(signal)]
    fn verify_finger_selected(&self, finger_name: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn verify_status(&self, result: String, done: bool) -> zbus::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveOp {
    None,
    Enroll,
    Verify,
}

pub fn spawn_backend(
    username: String,
    event_tx: mpsc::UnboundedSender<FprintEvent>,
) -> mpsc::UnboundedSender<BackendCommand> {
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    tokio::spawn(run_worker(username, cmd_rx, event_tx));
    cmd_tx
}

async fn connect_device(conn: &Connection) -> zbus::Result<DeviceProxy<'static>> {
    let manager = ManagerProxy::new(conn).await?;
    let path = manager.get_default_device().await?;
    DeviceProxy::builder(conn).path(path)?.build().await
}

async fn load_state(
    device: &DeviceProxy<'static>,
    username: &str,
) -> zbus::Result<(ReaderInfo, Vec<FingerSlot>)> {
    let name = device.name().await?;
    let scan_type = ScanType::from_fprintd(&device.scan_type().await?);
    let num_enroll_stages = device.num_enroll_stages().await?.max(0) as u32;
    let reader = ReaderInfo {
        name,
        scan_type,
        num_enroll_stages,
    };

    let enrolled = match device.list_enrolled_fingers(username).await {
        Ok(list) => list
            .into_iter()
            .filter_map(|s| FingerSlot::from_fprintd_name(&s))
            .collect(),
        Err(err) if err.to_string().contains("NoEnrolledPrints") => Vec::new(),
        Err(err) => return Err(err),
    };

    Ok((reader, enrolled))
}

struct WorkerState {
    username: String,
    conn: Option<Connection>,
    device: Option<DeviceProxy<'static>>,
    claimed: bool,
    active_op: ActiveOp,
    finger_needed: bool,
    finger_present: bool,
    event_tx: mpsc::UnboundedSender<FprintEvent>,
}

impl WorkerState {
    fn new(username: String, event_tx: mpsc::UnboundedSender<FprintEvent>) -> Self {
        Self {
            username,
            conn: None,
            device: None,
            claimed: false,
            active_op: ActiveOp::None,
            finger_needed: false,
            finger_present: false,
            event_tx,
        }
    }

    fn emit(&self, event: FprintEvent) {
        let _ = self.event_tx.send(event);
    }

    async fn ensure_device(&mut self) -> zbus::Result<DeviceProxy<'static>> {
        if let Some(device) = &self.device {
            return Ok(device.clone());
        }
        let conn = match &self.conn {
            Some(c) => c.clone(),
            None => {
                let c = Connection::system().await?;
                self.conn = Some(c.clone());
                c
            }
        };
        let device = connect_device(&conn).await?;
        self.device = Some(device.clone());
        Ok(device)
    }

    async fn ensure_claimed(&mut self) -> zbus::Result<DeviceProxy<'static>> {
        let device = self.ensure_device().await?;
        if !self.claimed {
            device.claim(&self.username).await?;
            self.claimed = true;
        }
        Ok(device)
    }

    async fn stop_and_release(&mut self) {
        if let Some(device) = self.device.clone() {
            match self.active_op {
                ActiveOp::Enroll => {
                    let _ = device.enroll_stop().await;
                }
                ActiveOp::Verify => {
                    let _ = device.verify_stop().await;
                }
                ActiveOp::None => {}
            }
            self.active_op = ActiveOp::None;

            if self.claimed {
                let _ = device.release().await;
                self.claimed = false;
            }
        } else {
            self.active_op = ActiveOp::None;
            self.claimed = false;
        }
        self.finger_needed = false;
        self.finger_present = false;
        self.emit(FprintEvent::ClaimReleased);
    }

    async fn handle_refresh(&mut self) {
        self.stop_and_release().await;
        self.device = None;
        match self.ensure_device().await {
            Ok(device) => match load_state(&device, &self.username).await {
                Ok((reader, enrolled)) => {
                    self.emit(FprintEvent::Loaded { reader, enrolled });
                }
                Err(err) => {
                    self.emit(FprintEvent::Error {
                        raw: err.to_string(),
                    });
                }
            },
            Err(err) => {
                self.conn = None;
                self.emit(FprintEvent::Error {
                    raw: err.to_string(),
                });
            }
        }
    }

    async fn start_enroll(&mut self, slot: FingerSlot) {
        let device = match self.ensure_claimed().await {
            Ok(d) => d,
            Err(err) => {
                self.emit(FprintEvent::Error {
                    raw: err.to_string(),
                });
                self.emit(FprintEvent::ClaimReleased);
                return;
            }
        };

        if let Err(err) = device.enroll_start(slot.as_fprintd_name()).await {
            let raw = err.to_string();
            if is_already_enrolled_error(&raw) {
                self.emit(FprintEvent::EnrollNeedsDeleteBeforeReenroll { slot });
            } else {
                self.stop_and_release().await;
                self.emit(FprintEvent::Error { raw });
            }
            return;
        }

        self.active_op = ActiveOp::Enroll;
        self.finger_needed = device.finger_needed().await.unwrap_or(false);
        self.finger_present = device.finger_present().await.unwrap_or(false);
        self.emit(FprintEvent::EnrollStarted { slot });
        self.emit(FprintEvent::FingerPresenceChanged {
            finger_needed: self.finger_needed,
            finger_present: self.finger_present,
        });
    }

    async fn confirm_reenroll_delete_and_start(&mut self, slot: FingerSlot) {
        let device = match self.ensure_claimed().await {
            Ok(d) => d,
            Err(err) => {
                self.emit(FprintEvent::Error {
                    raw: err.to_string(),
                });
                self.emit(FprintEvent::ClaimReleased);
                return;
            }
        };

        if let Err(err) = device.delete_enrolled_finger(slot.as_fprintd_name()).await {
            let raw = err.to_string();
            self.stop_and_release().await;
            self.emit(FprintEvent::Error { raw });
            return;
        }

        if let Err(err) = device.enroll_start(slot.as_fprintd_name()).await {
            let raw = err.to_string();
            self.stop_and_release().await;
            self.emit(FprintEvent::Error { raw });
            return;
        }

        self.active_op = ActiveOp::Enroll;
        self.finger_needed = device.finger_needed().await.unwrap_or(false);
        self.finger_present = device.finger_present().await.unwrap_or(false);
        self.emit(FprintEvent::EnrollStarted { slot });
        self.emit(FprintEvent::FingerPresenceChanged {
            finger_needed: self.finger_needed,
            finger_present: self.finger_present,
        });
    }

    async fn start_verify(&mut self, target: VerifyTarget) {
        let device = match self.ensure_claimed().await {
            Ok(d) => d,
            Err(err) => {
                self.emit(FprintEvent::Error {
                    raw: err.to_string(),
                });
                self.emit(FprintEvent::ClaimReleased);
                return;
            }
        };

        if let Err(err) = device.verify_start(target.as_fprintd_name()).await {
            let raw = err.to_string();
            self.stop_and_release().await;
            self.emit(FprintEvent::Error { raw });
            return;
        }

        self.active_op = ActiveOp::Verify;
        self.finger_needed = device.finger_needed().await.unwrap_or(false);
        self.finger_present = device.finger_present().await.unwrap_or(false);
        self.emit(FprintEvent::VerifyStarted { target });
        self.emit(FprintEvent::FingerPresenceChanged {
            finger_needed: self.finger_needed,
            finger_present: self.finger_present,
        });
    }

    async fn delete_finger(&mut self, slot: FingerSlot) {
        let device = match self.ensure_claimed().await {
            Ok(d) => d,
            Err(err) => {
                self.emit(FprintEvent::Error {
                    raw: err.to_string(),
                });
                self.emit(FprintEvent::ClaimReleased);
                return;
            }
        };

        let result = device.delete_enrolled_finger(slot.as_fprintd_name()).await;
        self.stop_and_release().await;
        match result {
            Ok(()) => self.emit(FprintEvent::DeleteCompleted { slot: Some(slot) }),
            Err(err) => self.emit(FprintEvent::Error {
                raw: err.to_string(),
            }),
        }
    }

    async fn delete_all(&mut self) {
        let device = match self.ensure_claimed().await {
            Ok(d) => d,
            Err(err) => {
                self.emit(FprintEvent::Error {
                    raw: err.to_string(),
                });
                self.emit(FprintEvent::ClaimReleased);
                return;
            }
        };

        let result = device.delete_enrolled_fingers2().await;
        self.stop_and_release().await;
        match result {
            Ok(()) => self.emit(FprintEvent::DeleteCompleted { slot: None }),
            Err(err) => self.emit(FprintEvent::Error {
                raw: err.to_string(),
            }),
        }
    }
}

async fn run_worker(
    username: String,
    mut cmd_rx: mpsc::UnboundedReceiver<BackendCommand>,
    event_tx: mpsc::UnboundedSender<FprintEvent>,
) {
    let mut state = WorkerState::new(username, event_tx);

    // Streams are rebuilt whenever we connect/refresh the device proxy.
    let mut enroll_stream: Option<EnrollStatusStream> = None;
    let mut verify_stream: Option<VerifyStatusStream> = None;
    let mut verify_finger_stream: Option<VerifyFingerSelectedStream> = None;
    let mut needed_stream: Option<zbus::proxy::PropertyStream<'static, bool>> = None;
    let mut present_stream: Option<zbus::proxy::PropertyStream<'static, bool>> = None;

    loop {
        if let Some(device) = state.device.clone() {
            if enroll_stream.is_none() {
                enroll_stream = device.receive_enroll_status().await.ok();
            }
            if verify_stream.is_none() {
                verify_stream = device.receive_verify_status().await.ok();
            }
            if verify_finger_stream.is_none() {
                verify_finger_stream = device.receive_verify_finger_selected().await.ok();
            }
            if needed_stream.is_none() {
                needed_stream = Some(device.receive_finger_needed_changed().await);
            }
            if present_stream.is_none() {
                present_stream = Some(device.receive_finger_present_changed().await);
            }
        } else {
            enroll_stream = None;
            verify_stream = None;
            verify_finger_stream = None;
            needed_stream = None;
            present_stream = None;
        }

        tokio::select! {
            cmd = cmd_rx.recv() => {
                let Some(cmd) = cmd else {
                    state.stop_and_release().await;
                    break;
                };
                match cmd {
                    BackendCommand::Refresh => {
                        enroll_stream = None;
                        verify_stream = None;
                        verify_finger_stream = None;
                        needed_stream = None;
                        present_stream = None;
                        state.handle_refresh().await;
                    }
                    BackendCommand::StartEnroll { slot } => {
                        state.start_enroll(slot).await;
                    }
                    BackendCommand::ConfirmReenrollDeleteAndStart { slot } => {
                        state.confirm_reenroll_delete_and_start(slot).await;
                    }
                    BackendCommand::StartVerify { target } => {
                        state.start_verify(target).await;
                    }
                    BackendCommand::DeleteFinger { slot } => {
                        state.delete_finger(slot).await;
                    }
                    BackendCommand::DeleteAll => {
                        state.delete_all().await;
                    }
                    BackendCommand::Cancel => {
                        state.stop_and_release().await;
                    }
                    BackendCommand::Shutdown => {
                        state.stop_and_release().await;
                        break;
                    }
                }
            }
            Some(signal) = async {
                match enroll_stream.as_mut() {
                    Some(stream) => stream.next().await,
                    None => std::future::pending().await,
                }
            }, if state.active_op == ActiveOp::Enroll => {
                if let Ok(args) = signal.args() {
                    let result = args.result;
                    let done = args.done;
                    state.emit(FprintEvent::EnrollStatus { result, done });
                    if done {
                        state.active_op = ActiveOp::None;
                        state.stop_and_release().await;
                    }
                }
            }
            Some(signal) = async {
                match verify_stream.as_mut() {
                    Some(stream) => stream.next().await,
                    None => std::future::pending().await,
                }
            }, if state.active_op == ActiveOp::Verify => {
                if let Ok(args) = signal.args() {
                    let result = args.result;
                    let done = args.done;
                    state.emit(FprintEvent::VerifyStatus { result, done });
                    if done {
                        state.active_op = ActiveOp::None;
                        state.stop_and_release().await;
                    }
                }
            }
            Some(signal) = async {
                match verify_finger_stream.as_mut() {
                    Some(stream) => stream.next().await,
                    None => std::future::pending().await,
                }
            }, if state.active_op == ActiveOp::Verify => {
                if let Ok(args) = signal.args()
                    && let Some(slot) = FingerSlot::from_fprintd_name(&args.finger_name)
                {
                    state.emit(FprintEvent::VerifyFingerSelected { slot });
                }
            }
            Some(change) = async {
                match needed_stream.as_mut() {
                    Some(stream) => stream.next().await,
                    None => std::future::pending().await,
                }
            }, if state.active_op != ActiveOp::None => {
                if let Ok(val) = change.get().await {
                    state.finger_needed = val;
                    state.emit(FprintEvent::FingerPresenceChanged {
                        finger_needed: state.finger_needed,
                        finger_present: state.finger_present,
                    });
                }
            }
            Some(change) = async {
                match present_stream.as_mut() {
                    Some(stream) => stream.next().await,
                    None => std::future::pending().await,
                }
            }, if state.active_op != ActiveOp::None => {
                if let Ok(val) = change.get().await {
                    state.finger_present = val;
                    state.emit(FprintEvent::FingerPresenceChanged {
                        finger_needed: state.finger_needed,
                        finger_present: state.finger_present,
                    });
                }
            }
        }
    }
}
