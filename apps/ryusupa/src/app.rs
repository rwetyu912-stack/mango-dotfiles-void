use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::monitor::Monitor;
use crate::system::{self, StaticInfo};
use crate::targets::{self, CleanTarget, Kind, ScanResult};
use crate::tuning::{self, Action, TuningPending, TuningState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Cleaner,
    Tuning,
    Monitor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootTask {
    Clean,
    Tune,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultKind {
    Clean,
    Tune,
}

#[derive(Clone, Debug)]
pub struct CleanOutcome {
    pub name: &'static str,
    pub freed: u64,
    pub detail: Option<String>,
    pub error: Option<String>,
}

pub enum Modal {
    None,
    Confirm {
        needs_sudo: bool,
    },
    TuneConfirm {
        needs_sudo: bool,
    },
    Password {
        password: String,
        error: Option<String>,
        next: RootTask,
    },
    Cleaning {
        progress: String,
        tuning: bool,
    },
    Results {
        outcomes: Vec<CleanOutcome>,
        kind: ResultKind,
    },
}

enum CleanMsg {
    Progress(String),
    Done(Vec<CleanOutcome>, ScanResult),
}

enum TuneMsg {
    Progress(String),
    Done(Vec<CleanOutcome>, TuningState),
}

type LiveResult = (Option<(u64, u64)>, Vec<String>);

pub struct LiveStats {
    pub disk: Option<(u64, u64)>,
    pub failed: Vec<String>,
}

pub struct RyusupaApp {
    pub page: Page,
    pub modal: Modal,
    pub targets: Vec<CleanTarget>,
    pub orphans: Vec<String>,
    pub info: StaticInfo,
    pub info_ready: bool,
    pub live: LiveStats,
    pub live_ready: bool,
    pub app_logo: egui::TextureHandle,
    pub monitor: Monitor,
    pub tuning: TuningState,
    pub tuning_pending: TuningPending,
    scan_rx: Option<Receiver<ScanResult>>,
    clean_rx: Option<Receiver<CleanMsg>>,
    tune_rx: Option<Receiver<TuneMsg>>,
    info_rx: Option<Receiver<StaticInfo>>,
    live_rx: Option<Receiver<LiveResult>>,
    last_live_request: Instant,
    backend_trimmed: bool,
    backend_trimmed_done: bool,
}

impl RyusupaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_page: Page) -> Self {
        crate::ui::setup(&cc.egui_ctx);
        let app_logo = crate::ui::app_icon_texture(&cc.egui_ctx);

        let ctx = cc.egui_ctx.clone();
        let (scan_tx, scan_rx) = mpsc::channel();
        {
            let ctx = ctx.clone();
            thread::spawn(move || {
                let result = targets::scan(&[]);
                let _ = scan_tx.send(result);
                ctx.request_repaint();
            });
        }

        let (info_tx, info_rx) = mpsc::channel();
        {
            let ctx = ctx.clone();
            thread::spawn(move || {
                let info = system::static_info();
                let _ = info_tx.send(info);
                ctx.request_repaint();
            });
        }

        let (live_tx, live_rx) = mpsc::channel();
        {
            let ctx = ctx.clone();
            thread::spawn(move || {
                let result = (system::disk_usage("/"), system::failed_units());
                let _ = live_tx.send(result);
                ctx.request_repaint();
            });
        }

        let tuning = tuning::detect();
        let tuning_pending = TuningPending::from_state(&tuning);

        Self {
            page: start_page,
            modal: Modal::None,
            targets: Vec::new(),
            orphans: Vec::new(),
            info: StaticInfo::default(),
            info_ready: false,
            live: LiveStats {
                disk: None,
                failed: Vec::new(),
            },
            live_ready: false,
            app_logo,
            monitor: Monitor::new(),
            tuning,
            tuning_pending,
            scan_rx: Some(scan_rx),
            clean_rx: None,
            tune_rx: None,
            info_rx: Some(info_rx),
            live_rx: Some(live_rx),
            last_live_request: Instant::now(),
            backend_trimmed: false,
            backend_trimmed_done: false,
        }
    }

    pub fn scanning(&self) -> bool {
        self.scan_rx.is_some()
    }

    pub fn cleaning(&self) -> bool {
        self.clean_rx.is_some()
    }

    pub fn tuning_busy(&self) -> bool {
        self.tune_rx.is_some()
    }

    pub fn refresh_tuning(&mut self) {
        if self.tune_rx.is_some() {
            return;
        }
        self.tuning = tuning::detect();
        self.tuning_pending = TuningPending::from_state(&self.tuning);
    }

    pub fn selection_snapshot(&self) -> Vec<(Kind, bool)> {
        self.targets
            .iter()
            .map(|target| (target.kind, target.selected))
            .collect()
    }

    pub fn spawn_scan(&mut self, ctx: &egui::Context) {
        if self.scan_rx.is_some() || self.clean_rx.is_some() || self.tune_rx.is_some() {
            return;
        }
        let prev = self.selection_snapshot();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = targets::scan(&prev);
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.scan_rx = Some(rx);
    }

    fn spawn_live_refresh(&mut self, ctx: &egui::Context) {
        if self.live_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = (system::disk_usage("/"), system::failed_units());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.live_rx = Some(rx);
        self.last_live_request = Instant::now();
    }

    pub fn start_clean(&mut self, ctx: &egui::Context, auth: Option<String>) {
        if self.clean_rx.is_some() || self.tune_rx.is_some() {
            return;
        }
        let kinds: Vec<Kind> = self
            .targets
            .iter()
            .filter(|target| target.selected)
            .map(|target| target.kind)
            .collect();
        if kinds.is_empty() {
            self.modal = Modal::None;
            return;
        }
        let prev = self.selection_snapshot();
        let orphans = self.orphans.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let mut outcomes = Vec::with_capacity(kinds.len());
            for kind in kinds {
                let (name, _) = kind.meta();
                let _ = tx.send(CleanMsg::Progress(format!("Membersihkan {name}...")));
                ctx.request_repaint();

                let outcome = match targets::clean(kind, &orphans, auth.as_deref()) {
                    Ok(freed) => CleanOutcome {
                        name,
                        freed,
                        detail: None,
                        error: None,
                    },
                    Err(err) => CleanOutcome {
                        name,
                        freed: 0,
                        detail: None,
                        error: Some(err),
                    },
                };
                let wrong_password =
                    matches!(&outcome.error, Some(err) if err == "Password salah");
                outcomes.push(outcome);
                if wrong_password {
                    break;
                }
            }
            drop(auth);

            let scan = targets::scan(&prev);
            let _ = tx.send(CleanMsg::Done(outcomes, scan));
            ctx.request_repaint();
        });

        self.clean_rx = Some(rx);
        self.modal = Modal::Cleaning {
            progress: "Menyiapkan...".to_string(),
            tuning: false,
        };
    }

    pub fn start_tune(&mut self, ctx: &egui::Context, auth: Option<String>) {
        if self.tune_rx.is_some() || self.clean_rx.is_some() {
            return;
        }
        let actions: Vec<Action> = tuning::plan(&self.tuning, &self.tuning_pending);
        if actions.is_empty() {
            self.modal = Modal::None;
            return;
        }
        let state_before = self.tuning.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let total = actions.len();
            let mut outcomes = Vec::with_capacity(total);
            for (idx, action) in actions.into_iter().enumerate() {
                let name = action.name();
                let step = format!("{}/{}", idx + 1, total);
                let _ = tx.send(TuneMsg::Progress(format!(
                    "{step} · {}",
                    tuning::action_progress(&action, &state_before)
                )));
                ctx.request_repaint();

                let outcome = match tuning::apply(action, auth.as_deref()) {
                    Ok(note) => CleanOutcome {
                        name,
                        freed: 0,
                        detail: Some(note),
                        error: None,
                    },
                    Err(err) => CleanOutcome {
                        name,
                        freed: 0,
                        detail: None,
                        error: Some(err),
                    },
                };
                let wrong_password =
                    matches!(&outcome.error, Some(err) if err == "Password salah");
                outcomes.push(outcome);
                if wrong_password {
                    break;
                }
            }
            drop(auth);

            let state = tuning::detect();
            let _ = tx.send(TuneMsg::Done(outcomes, state));
            ctx.request_repaint();
        });

        self.tune_rx = Some(rx);
        self.modal = Modal::Cleaning {
            progress: "Menyiapkan tuning...".to_string(),
            tuning: true,
        };
    }

    fn apply_scan(&mut self, scan: ScanResult) {
        self.targets = scan.targets;
        self.orphans = scan.orphans;
    }

    fn poll(&mut self) {
        let mut new_info: Option<StaticInfo> = None;
        if let Some(rx) = &self.info_rx {
            match rx.try_recv() {
                Ok(info) => new_info = Some(info),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.info_rx = None,
            }
        }
        if let Some(info) = new_info {
            self.info = info;
            self.info_ready = true;
            self.info_rx = None;
        }

        let mut new_live: Option<LiveResult> = None;
        if let Some(rx) = &self.live_rx {
            match rx.try_recv() {
                Ok(result) => new_live = Some(result),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.live_rx = None,
            }
        }
        if let Some((disk, failed)) = new_live {
            self.live.disk = disk;
            self.live.failed = failed;
            self.live_ready = true;
            self.live_rx = None;
        }

        let mut new_scan: Option<ScanResult> = None;
        if let Some(rx) = &self.scan_rx {
            match rx.try_recv() {
                Ok(scan) => new_scan = Some(scan),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.scan_rx = None,
            }
        }
        if let Some(scan) = new_scan {
            self.apply_scan(scan);
            self.scan_rx = None;
        }

        let mut progress: Option<String> = None;
        let mut done: Option<(Vec<CleanOutcome>, ScanResult)> = None;
        let mut disconnected = false;
        if let Some(rx) = &self.clean_rx {
            loop {
                match rx.try_recv() {
                    Ok(CleanMsg::Progress(text)) => progress = Some(text),
                    Ok(CleanMsg::Done(outcomes, scan)) => {
                        done = Some((outcomes, scan));
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        if let Some(text) = progress {
            if let Modal::Cleaning { progress, .. } = &mut self.modal {
                *progress = text;
            }
        }
        if let Some((outcomes, scan)) = done {
            self.clean_rx = None;
            self.apply_scan(scan);
            self.modal = Modal::Results {
                outcomes,
                kind: ResultKind::Clean,
            };
        } else if disconnected {
            self.clean_rx = None;
            self.modal = Modal::Results {
                outcomes: vec![CleanOutcome {
                    name: "Cleaner",
                    freed: 0,
                    detail: None,
                    error: Some("Proses pembersihan berhenti tidak terduga".to_string()),
                }],
                kind: ResultKind::Clean,
            };
        }

        let mut tune_progress: Option<String> = None;
        let mut tune_done: Option<(Vec<CleanOutcome>, TuningState)> = None;
        let mut tune_disconnected = false;
        if let Some(rx) = &self.tune_rx {
            loop {
                match rx.try_recv() {
                    Ok(TuneMsg::Progress(text)) => tune_progress = Some(text),
                    Ok(TuneMsg::Done(outcomes, state)) => {
                        tune_done = Some((outcomes, state));
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        tune_disconnected = true;
                        break;
                    }
                }
            }
        }

        if let Some(text) = tune_progress {
            if let Modal::Cleaning { progress, .. } = &mut self.modal {
                *progress = text;
            }
        }
        if let Some((outcomes, state)) = tune_done {
            self.tune_rx = None;
            self.tuning_pending = TuningPending::from_state(&state);
            self.tuning = state;
            self.modal = Modal::Results {
                outcomes,
                kind: ResultKind::Tune,
            };
        } else if tune_disconnected {
            self.tune_rx = None;
            self.modal = Modal::Results {
                outcomes: vec![CleanOutcome {
                    name: "Tuning",
                    freed: 0,
                    detail: None,
                    error: Some("Proses tuning berhenti tidak terduga".to_string()),
                }],
                kind: ResultKind::Tune,
            };
        }
    }
}

impl eframe::App for RyusupaApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.backend_trimmed {
            self.backend_trimmed = true;
            ctx.request_repaint();
        } else if !self.backend_trimmed_done {
            self.backend_trimmed_done = true;
            crate::trim_backend_memory();
        }
        self.poll();

        if matches!(self.modal, Modal::None) && !ctx.text_edit_focused() {
            let shortcut = ctx.input(|i| {
                if !i.modifiers.command {
                    return None;
                }
                if i.key_pressed(egui::Key::Num1) {
                    Some(Page::Overview)
                } else if i.key_pressed(egui::Key::Num2) {
                    Some(Page::Cleaner)
                } else if i.key_pressed(egui::Key::Num3) {
                    Some(Page::Tuning)
                } else if i.key_pressed(egui::Key::Num4) {
                    Some(Page::Monitor)
                } else {
                    None
                }
            });
            if let Some(page) = shortcut {
                self.page = page;
            }
        }

        if self.page == Page::Overview {
            let interval = Duration::from_secs(20);
            if self.live_rx.is_none() && self.last_live_request.elapsed() >= interval {
                self.spawn_live_refresh(ctx);
            }
            let wait = if self.live_rx.is_some() {
                Duration::from_secs(1)
            } else {
                interval
                    .saturating_sub(self.last_live_request.elapsed())
                    .max(Duration::from_secs(1))
            };
            ctx.request_repaint_after(wait);
        } else if self.page == Page::Monitor {
            self.monitor.tick();
            ctx.request_repaint_after(self.monitor.repaint_after());
        } else if self.scanning() || self.cleaning() || self.tuning_busy() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::ui::draw(self, ui);
    }
}
