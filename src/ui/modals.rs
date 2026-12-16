use eframe::egui::{self, Align2, Margin, Order, RichText, Rounding, Sense, Stroke, Vec2};

use crate::ui::state::ProfileFormState;
use crate::ui::theme::{
    destructive_button, modal_card_frame, pill_badge, primary_button, responsive_modal_size,
    secondary_button, semibold, styled_text_edit, Palette,
};
use crate::ui::KrakenApp;

pub fn paint_backdrop(ctx: &egui::Context, p: &Palette, id: &str) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new(id))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, Rounding::ZERO, p.backdrop);
        });
}

impl KrakenApp {
    pub(super) fn render_cert_pin_modal(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.manager.pending_cert_prompt() else {
            return;
        };
        let p = self.palette();
        let is_changed = prompt.previous_fingerprint.is_some();
        let screen = ctx.screen_rect();
        let size = responsive_modal_size(screen, 500.0, if is_changed { 420.0 } else { 340.0 });

        paint_backdrop(ctx, &p, "cert_pin_backdrop");

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.manager.dismiss_cert_prompt();
            return;
        }

        egui::Area::new(egui::Id::new("cert_pin_modal"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_card_frame(&p, Margin::same(22.0)).show(ui, |ui| {
                    ui.set_width(size.x - 44.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(semibold(
                            if is_changed {
                                "Server certificate changed"
                            } else {
                                "Verify server certificate"
                            },
                            17.0,
                            p.on_surface,
                        ));
                        if is_changed {
                            pill_badge(
                                ui,
                                p.warning_container,
                                p.on_warning_container,
                                Some(p.warning),
                                "Re-authentication required",
                            );
                        }
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(if is_changed {
                                format!(
                                    "The TLS certificate presented by '{}' ({}) does not match the previously pinned fingerprint.",
                                    prompt.profile_name, prompt.server
                                )
                            } else {
                                format!(
                                    "OpenConnect could not verify the TLS certificate for '{}' ({}).",
                                    prompt.profile_name, prompt.server
                                )
                            })
                            .size(13.0)
                            .color(p.on_surface_variant),
                        )
                        .wrap(),
                    );

                    if let Some(ref prev) = prompt.previous_fingerprint {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Previous pinned certificate")
                                .size(12.0)
                                .color(p.outline),
                        );
                        ui.add_space(3.0);
                        egui::Frame::none()
                            .fill(p.surface_low)
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                            .inner_margin(Margin::same(9.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(prev)
                                            .monospace()
                                            .size(11.5)
                                            .color(p.outline),
                                    )
                                    .wrap(),
                                );
                            });
                    }

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(if is_changed {
                            "New SHA-256 certificate pin"
                        } else {
                            "SHA-256 certificate pin"
                        })
                        .size(12.0)
                        .color(p.on_surface_variant),
                    );
                    ui.add_space(4.0);
                    egui::Frame::none()
                        .fill(p.surface_low)
                        .rounding(Rounding::same(8.0))
                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&prompt.fingerprint)
                                        .monospace()
                                        .size(12.0)
                                        .color(p.on_surface),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Only trust this fingerprint if it matches your organization's VPN gateway.",
                            )
                            .size(12.0)
                            .color(p.outline),
                        )
                        .wrap(),
                    );
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let action_label = if is_changed {
                            "Update pin & reconnect"
                        } else {
                            "Trust, pin & reconnect"
                        };
                        if primary_button(ui, &p, action_label).clicked() {
                            if let Some(prof) =
                                self.profiles.iter_mut().find(|x| x.id == prompt.profile_id)
                            {
                                prof.servercert = Some(prompt.fingerprint.clone());
                                let cloned = prof.clone();
                                self.save_profiles_to_disk();
                                if let Err(e) = self.manager.trust_cert_and_connect(
                                    cloned,
                                    &self.settings,
                                    prompt.fingerprint,
                                ) {
                                    self.notify(e, true);
                                }
                            } else {
                                self.manager.dismiss_cert_prompt();
                            }
                        }
                        if secondary_button(ui, &p, "Cancel").clicked() {
                            self.manager.dismiss_cert_prompt();
                        }
                    });
                });
            });
    }

    pub(super) fn render_totp_modal(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.manager.pending_totp_prompt() else {
            if self.totp_focus_session.is_some() {
                self.totp_focus_session = None;
                self.totp_input.clear();
            }
            return;
        };

        let is_new_prompt = self.totp_focus_session != Some(prompt.session_id);
        if is_new_prompt {
            self.totp_input.clear();
            self.totp_focus_session = Some(prompt.session_id);
            if let Some(ref tray) = self.tray {
                tray.restore_main_window(ctx);
            }
        }

        let p = self.palette();
        let size = responsive_modal_size(ctx.screen_rect(), 440.0, 280.0);
        paint_backdrop(ctx, &p, "totp_prompt_backdrop");

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.totp_input.clear();
            self.totp_focus_session = None;
            self.manager.cancel_totp_prompt();
            return;
        }

        let mut submit_now = false;
        let mut cancel_now = false;

        egui::Area::new(egui::Id::new("totp_prompt_modal"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_card_frame(&p, Margin::same(22.0)).show(ui, |ui| {
                    let inner_w = size.x - 44.0;
                    ui.set_width(inner_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(semibold("Two-factor authentication", 17.0, p.on_surface));
                        pill_badge(
                            ui,
                            p.warning_container,
                            p.on_warning_container,
                            Some(p.warning),
                            "TOTP / 2FA",
                        );
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "'{}' ({}) requires a verification code.",
                                prompt.profile_name, prompt.server
                            ))
                            .size(13.0)
                            .color(p.on_surface_variant),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    egui::Frame::none()
                        .fill(p.surface_low)
                        .rounding(Rounding::same(8.0))
                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&prompt.prompt_text)
                                        .monospace()
                                        .size(12.0)
                                        .color(p.on_surface),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Verification code (TOTP / Token / SMS)")
                            .size(12.0)
                            .color(p.on_surface_variant),
                    );
                    ui.add_space(4.0);
                    let resp = ui.add(
                        styled_text_edit(&mut self.totp_input, inner_w)
                            .hint_text("Enter 6-digit code...")
                            .font(egui::TextStyle::Monospace),
                    );
                    if is_new_prompt {
                        resp.request_focus();
                    }
                    if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit_now = true;
                    }
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, &p, "Verify & connect").clicked() {
                            submit_now = true;
                        }
                        if secondary_button(ui, &p, "Cancel").clicked() {
                            cancel_now = true;
                        }
                    });
                });
            });

        if cancel_now {
            self.totp_input.clear();
            self.totp_focus_session = None;
            self.manager.cancel_totp_prompt();
        } else if submit_now {
            let code = self.totp_input.trim().to_string();
            if code.is_empty() {
                self.notify("Please enter your 2FA / TOTP code.", true);
            } else {
                self.totp_input.clear();
                self.totp_focus_session = None;
                if let Err(e) = self.manager.submit_totp_code(&code) {
                    self.notify(e, true);
                }
            }
        }
    }

    pub(super) fn render_delete_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(target_id) = self.delete_confirm_id else {
            return;
        };
        let Some(target_name) = self
            .profiles
            .iter()
            .find(|x| x.id == target_id)
            .map(|x| x.name.clone())
        else {
            self.delete_confirm_id = None;
            return;
        };

        let p = self.palette();
        let size = responsive_modal_size(ctx.screen_rect(), 420.0, 220.0);
        paint_backdrop(ctx, &p, "delete_confirm_backdrop");

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.delete_confirm_id = None;
            return;
        }

        egui::Area::new(egui::Id::new("delete_confirm_modal"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_card_frame(&p, Margin::same(22.0)).show(ui, |ui| {
                    ui.set_width(size.x - 44.0);
                    ui.label(semibold("Delete VPN profile?", 17.0, p.on_surface));
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Remove '{}' and its stored credentials from this computer? If it is currently connected, the tunnel will be closed first.",
                                target_name
                            ))
                            .size(13.0)
                            .color(p.on_surface_variant),
                        )
                        .wrap(),
                    );
                    ui.add_space(18.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if destructive_button(ui, &p, "Delete profile").clicked() {
                            if self.manager.state().active_profile_id() == Some(target_id) {
                                self.manager.disconnect_sync("Deleted active profile");
                            }
                            self.profiles.retain(|x| x.id != target_id);
                            if self.profile_form.editing_id == Some(target_id) {
                                self.profile_form = ProfileFormState::default();
                                self.profile_modal_open = false;
                            }
                            self.save_profiles_to_disk();
                            self.delete_confirm_id = None;
                            self.notify(format!("Deleted profile '{target_name}'."), false);
                        }
                        if secondary_button(ui, &p, "Cancel").clicked() {
                            self.delete_confirm_id = None;
                        }
                    });
                });
            });
    }
}
