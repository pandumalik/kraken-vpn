use eframe::egui::{self, Margin, RichText, Rounding, Stroke};

use crate::telemetry::format_bytes;
use crate::ui::theme::{pill_badge, primary_button, row_secondary_button, semibold, Palette};
use crate::ui::KrakenApp;
use crate::updater::{UpdateCheckResult, UpdateDownloadState, CURRENT_VERSION, RELEASES_PAGE_URL};

pub(super) fn render_updates_section(app: &mut KrakenApp, ui: &mut egui::Ui, p: &Palette) {
    let checking = app.update_check_rx.is_some();
    let downloading = app.update_download_rx.is_some();

    egui::Frame::none()
        .inner_margin(Margin::symmetric(20.0, 14.0))
        .show(ui, |ui| {
            let row_w = ui.available_width();
            ui.set_min_width(row_w);
            ui.set_max_width(row_w);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(semibold(
                                format!("Kraken VPN v{CURRENT_VERSION}"),
                                13.5,
                                p.on_surface,
                            ));
                            if checking {
                                pill_badge(
                                    ui,
                                    p.warning_container,
                                    p.on_warning_container,
                                    Some(p.warning),
                                    "Checking...",
                                );
                            } else if let Some(ref status) = app.update_status {
                                match status {
                                    UpdateCheckResult::UpToDate { .. } => {
                                        pill_badge(
                                            ui,
                                            p.success_container,
                                            p.on_success_container,
                                            Some(p.success),
                                            "Up to date",
                                        );
                                    }
                                    UpdateCheckResult::UpdateAvailable { release, .. } => {
                                        pill_badge(
                                            ui,
                                            p.warning_container,
                                            p.on_warning_container,
                                            Some(p.warning),
                                            &format!("v{} available", release.version),
                                        );
                                    }
                                    UpdateCheckResult::NoReleases { .. } => {
                                        pill_badge(
                                            ui,
                                            p.surface_container,
                                            p.on_surface_variant,
                                            Some(p.outline),
                                            "No releases published",
                                        );
                                    }
                                    UpdateCheckResult::Error(_) => {
                                        pill_badge(
                                            ui,
                                            p.error_container,
                                            p.on_error_container,
                                            Some(p.error),
                                            "Check failed",
                                        );
                                    }
                                }
                            }
                        });
                        ui.label(
                            RichText::new(
                                "Checks the latest release tag on GitHub (pandumalik/kraken-vpn).",
                            )
                            .size(12.0)
                            .color(p.on_surface_variant),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let busy = checking || downloading;
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(semibold(
                                    if checking {
                                        "Checking..."
                                    } else {
                                        "Check for updates"
                                    },
                                    12.5,
                                    if busy {
                                        p.outline
                                    } else {
                                        p.on_surface_variant
                                    },
                                ))
                                .fill(p.surface_lowest)
                                .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                .rounding(Rounding::same(7.0))
                                .min_size(egui::Vec2::new(0.0, 30.0)),
                            )
                            .clicked()
                        {
                            app.start_update_check(true);
                        }
                        if row_secondary_button(ui, p, "Releases").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_PAGE_URL));
                        }
                    });
                });

                if let Some(ref status) = app.update_status {
                    match status {
                        UpdateCheckResult::UpdateAvailable { release, .. } => {
                            let release = release.clone();
                            let download_state = app.update_download_state.clone();
                            let tunnel_active = {
                                let s = app.manager.state();
                                s.is_connected() || s.is_busy()
                            };
                            let mut trigger_download = false;
                            let mut trigger_install: Option<(std::path::PathBuf, bool)> = None;

                            egui::Frame::none()
                                .fill(p.surface_low)
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                .inner_margin(Margin::symmetric(14.0, 12.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        ui.label(semibold(&release.name, 13.0, p.on_surface));
                                        if !release.notes_summary.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&release.notes_summary)
                                                        .size(12.0)
                                                        .color(p.on_surface_variant),
                                                )
                                                .wrap(),
                                            );
                                        }

                                        ui.add_space(2.0);

                                        match &download_state {
                                            UpdateDownloadState::Downloading {
                                                downloaded,
                                                total,
                                            } => {
                                                let (frac, label) = match total {
                                                    Some(t) if *t > 0 => {
                                                        let f = (*downloaded as f32 / *t as f32)
                                                            .clamp(0.0, 1.0);
                                                        (
                                                            f,
                                                            format!(
                                                                "Downloading... {} / {} ({:.0}%)",
                                                                format_bytes(*downloaded),
                                                                format_bytes(*t),
                                                                f * 100.0
                                                            ),
                                                        )
                                                    }
                                                    _ => (
                                                        0.0,
                                                        format!(
                                                            "Downloading... {}",
                                                            format_bytes(*downloaded)
                                                        ),
                                                    ),
                                                };
                                                ui.add(
                                                    egui::ProgressBar::new(frac)
                                                        .text(label)
                                                        .animate(true)
                                                        .fill(p.primary),
                                                );
                                            }
                                            UpdateDownloadState::Verifying => {
                                                ui.add(
                                                    egui::ProgressBar::new(1.0)
                                                        .text("Verifying SHA-256 checksum...")
                                                        .animate(true)
                                                        .fill(p.primary),
                                                );
                                            }
                                            UpdateDownloadState::Ready {
                                                installer_path,
                                                verified_sha256,
                                                is_setup_installer,
                                            } => {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 8.0;
                                                    let btn_text = if tunnel_active {
                                                        "Disconnect & install now"
                                                    } else {
                                                        "Install & restart now"
                                                    };
                                                    if primary_button(ui, p, btn_text).clicked() {
                                                        trigger_install = Some((
                                                            installer_path.clone(),
                                                            *is_setup_installer,
                                                        ));
                                                    }
                                                    if *verified_sha256 {
                                                        pill_badge(
                                                            ui,
                                                            p.success_container,
                                                            p.on_success_container,
                                                            Some(p.success),
                                                            "SHA-256 verified",
                                                        );
                                                    }
                                                });
                                                if tunnel_active {
                                                    ui.label(
                                                        RichText::new(
                                                            "Your active VPN tunnel will be disconnected before installing the update.",
                                                        )
                                                        .size(11.5)
                                                        .color(p.warning),
                                                    );
                                                }
                                            }
                                            UpdateDownloadState::Idle
                                            | UpdateDownloadState::Error(_) => {
                                                if let UpdateDownloadState::Error(ref err) =
                                                    download_state
                                                {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(err)
                                                                .size(11.5)
                                                                .color(p.error),
                                                        )
                                                        .wrap(),
                                                    );
                                                }
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 8.0;
                                                    if release.installer_url.is_some() {
                                                        let label = match release.installer_size {
                                                            Some(sz) if sz > 0 => format!(
                                                                "Download & install ({})",
                                                                format_bytes(sz)
                                                            ),
                                                            _ => "Download & install".to_string(),
                                                        };
                                                        if primary_button(ui, p, &label).clicked() {
                                                            trigger_download = true;
                                                        }
                                                    }
                                                    if row_secondary_button(
                                                        ui,
                                                        p,
                                                        "View release notes",
                                                    )
                                                    .clicked()
                                                    {
                                                        ui.ctx().open_url(egui::OpenUrl::new_tab(
                                                            &release.html_url,
                                                        ));
                                                    }
                                                });
                                            }
                                        }
                                    });
                                });

                            if trigger_download {
                                app.start_update_download(release, true);
                            }
                            if let Some((path, is_setup)) = trigger_install {
                                app.apply_downloaded_update(ui.ctx(), &path, is_setup);
                            }
                        }
                        UpdateCheckResult::Error(err) => {
                            ui.add(
                                egui::Label::new(RichText::new(err).size(11.5).color(p.error))
                                    .wrap(),
                            );
                        }
                        UpdateCheckResult::UpToDate { latest, .. } => {
                            ui.label(
                                RichText::new(format!(
                                    "You are running the latest version (v{latest})."
                                ))
                                .size(12.0)
                                .color(p.outline),
                            );
                        }
                        UpdateCheckResult::NoReleases { .. } => {
                            ui.label(
                                RichText::new(
                                    "No GitHub releases have been published for this repository yet.",
                                )
                                .size(12.0)
                                .color(p.outline),
                            );
                        }
                    }
                }
            });
        });
}
