//! The Software Update dialog: Check for Updates… (the menu bar's
//! CleanNotes menu on macOS, Settings → General elsewhere), then Install
//! and Relaunch. See [`crate::update`].

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use eframe::egui::{self, Key, RichText};

use super::{modal, App};
use crate::theme::{self, Palette};
use crate::update::{self, Release};

#[derive(Default)]
pub enum UpdateUi {
    #[default]
    Closed,
    Checking(Receiver<Result<Release, String>>),
    UpToDate,
    Available(Release),
    Installing {
        release: Release,
        done: Receiver<Result<(), String>>,
        /// The download's fraction done, as f32 bits.
        progress: Arc<AtomicU32>,
    },
    Failed {
        error: String,
        release: Option<Release>,
    },
}

impl App {
    pub fn check_for_updates(&mut self, ctx: &egui::Context) {
        if matches!(self.updates, UpdateUi::Installing { .. }) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(update::check().map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
        self.updates = UpdateUi::Checking(rx);
    }

    fn install_update(&mut self, ctx: &egui::Context, release: Release) {
        let Some(asset) = release.asset.clone() else { return };
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(AtomicU32::new(0));
        let shared = progress.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let report = |f: f32| {
                shared.store(f.to_bits(), Ordering::Relaxed);
                ctx.request_repaint();
            };
            let _ = tx.send(update::install(&asset, &report).map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
        self.updates = UpdateUi::Installing { release, done: rx, progress };
    }

    /// Picks up the background work's answers, and shows the dialog.
    pub(super) fn update_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        #[cfg(target_os = "macos")]
        if crate::mac_menu::check_clicked() {
            self.check_for_updates(ctx);
        }
        match &self.updates {
            UpdateUi::Checking(rx) => match rx.try_recv() {
                Ok(Ok(r)) if r.is_newer() => self.updates = UpdateUi::Available(r),
                Ok(Ok(_)) => self.updates = UpdateUi::UpToDate,
                Ok(Err(error)) => self.updates = UpdateUi::Failed { error, release: None },
                Err(mpsc::TryRecvError::Disconnected) => self.updates = UpdateUi::Failed { error: "The check stopped unexpectedly.".into(), release: None },
                Err(mpsc::TryRecvError::Empty) => {}
            },
            UpdateUi::Installing { done, release, .. } => match done.try_recv() {
                Ok(Ok(())) => {
                    // Quit as usual (everything is saved), then the new
                    // version starts (see `main`).
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Ok(Err(error)) => self.updates = UpdateUi::Failed { error, release: Some(release.clone()) },
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.updates = UpdateUi::Failed { error: "The installation stopped unexpectedly.".into(), release: Some(release.clone()) }
                }
                Err(mpsc::TryRecvError::Empty) => {}
            },
            _ => {}
        }
        if matches!(self.updates, UpdateUi::Closed) {
            return;
        }

        enum Action {
            Close,
            Install(Release),
            Open(String),
        }
        let mut action = None;
        let current = update::current_label();
        modal(ctx, "software-update", p, |ui| {
            ui.set_width(340.0);
            let heading = |ui: &mut egui::Ui, title: &str, text: &str| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(title).font(theme::bold_font(14.0)).color(p.text));
                    ui.add_space(2.0);
                    ui.label(RichText::new(text).size(12.0).color(p.secondary));
                    ui.add_space(10.0);
                });
            };
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            match &self.updates {
                UpdateUi::Closed => {}
                UpdateUi::Checking(_) => {
                    heading(ui, "Checking for updates…", "");
                    ui.vertical_centered(|ui| ui.spinner());
                    ui.add_space(8.0);
                    if buttons(ui, &[("Cancel", false)]) == Some(0) || escape {
                        action = Some(Action::Close);
                    }
                }
                UpdateUi::UpToDate => {
                    heading(ui, "You're up to date!", &format!("CleanNotes {current} is currently the newest version available."));
                    if buttons(ui, &[("OK", true)]) == Some(0) || escape || ui.input(|i| i.key_pressed(Key::Enter)) {
                        action = Some(Action::Close);
                    }
                }
                UpdateUi::Available(r) => {
                    let installable = r.asset.is_some();
                    let text = if installable {
                        format!("CleanNotes {} is now available—you have {current}. Would you like to install it now?\n\nYour notes, accounts and settings are kept.", r.tag)
                    } else {
                        format!("CleanNotes {} is now available—you have {current}. Download it from its release page.", r.tag)
                    };
                    heading(ui, "A new version of CleanNotes is available!", &text);
                    let last = if installable { "Install and Relaunch" } else { "Download…" };
                    match buttons(ui, &[("Release Notes", false), ("Remind Me Later", false), (last, true)]) {
                        Some(0) => action = Some(Action::Open(r.page.clone())),
                        Some(1) => action = Some(Action::Close),
                        Some(2) if installable => action = Some(Action::Install(r.clone())),
                        Some(2) => action = Some(Action::Open(r.page.clone())),
                        _ if escape => action = Some(Action::Close),
                        _ => {}
                    }
                }
                UpdateUi::Installing { progress, release, .. } => {
                    let f = f32::from_bits(progress.load(Ordering::Relaxed));
                    let title = if f < 1.0 { "Downloading update…" } else { "Installing update…" };
                    heading(ui, title, &format!("CleanNotes {} will open when it's done.", release.tag));
                    ui.add(egui::ProgressBar::new(f).desired_height(6.0));
                    ui.add_space(4.0);
                }
                UpdateUi::Failed { error, release } => {
                    heading(ui, "Update failed", error);
                    let page = release.as_ref().map(|r| r.page.clone());
                    let choice = if page.is_some() { buttons(ui, &[("Release Page", false), ("OK", true)]) } else { buttons(ui, &[("OK", true)]) };
                    match (choice, page) {
                        (Some(0), Some(page)) => action = Some(Action::Open(page)),
                        (Some(_), _) => action = Some(Action::Close),
                        _ if escape => action = Some(Action::Close),
                        _ => {}
                    }
                }
            }
        });
        match action {
            Some(Action::Close) => self.updates = UpdateUi::Closed,
            Some(Action::Install(r)) => self.install_update(ctx, r),
            Some(Action::Open(url)) => {
                let _ = open::that(url);
            }
            None => {}
        }
    }
}

/// A row of equal buttons, the `true` ones blue; which was clicked.
fn buttons(ui: &mut egui::Ui, labels: &[(&str, bool)]) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let w = (ui.available_width() - gap * (labels.len() - 1) as f32) / labels.len() as f32;
        for (i, (label, primary)) in labels.iter().enumerate() {
            let b = if *primary {
                egui::Button::new(RichText::new(*label).color(egui::Color32::WHITE)).fill(theme::BLUE)
            } else {
                egui::Button::new(*label)
            };
            if ui.add_sized([w, 26.0], b).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}
