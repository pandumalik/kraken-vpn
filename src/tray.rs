use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::platform::{find_own_main_window, post_close_window, restore_window};
use crate::vpn::manager::VpnManager;

pub struct TrayController {
    _tray: TrayIcon,
    hwnd: Arc<AtomicIsize>,
    quit_requested: Arc<AtomicBool>,
}

impl TrayController {
    pub fn new(
        ctx: egui::Context,
        icon_png: &[u8],
        manager: VpnManager,
        main_hwnd: isize,
    ) -> Option<Self> {
        let icon = load_tray_icon(icon_png)?;

        let show_item = MenuItem::new("Show Kraken VPN", true, None);
        let disconnect_item = MenuItem::new("Disconnect active VPN", true, None);
        let quit_item = MenuItem::new("Quit Kraken VPN", true, None);

        let show_id: MenuId = show_item.id().clone();
        let disconnect_id: MenuId = disconnect_item.id().clone();
        let quit_id: MenuId = quit_item.id().clone();

        let menu = Menu::new();
        let _ = menu.append(&show_item);
        let _ = menu.append(&disconnect_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Kraken VPN")
            .with_icon(icon)
            // Left click restores the window; the menu stays on right click.
            // (With the default `true`, the modal popup menu opens on
            // left-button-down and swallows the Click/Up event.)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let initial_hwnd = if main_hwnd != 0 {
            main_hwnd
        } else {
            find_own_main_window()
        };
        let hwnd = Arc::new(AtomicIsize::new(initial_hwnd));
        let quit_requested = Arc::new(AtomicBool::new(false));

        let hwnd_click = hwnd.clone();
        let ctx_click = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            let should_show = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if should_show {
                show_main_window(&hwnd_click, &ctx_click);
            }
        }));

        let hwnd_menu = hwnd.clone();
        let quit_menu = quit_requested.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == show_id {
                show_main_window(&hwnd_menu, &ctx);
            } else if event.id == disconnect_id {
                let mgr = manager.clone();
                let ctx_c = ctx.clone();
                std::thread::spawn(move || {
                    mgr.disconnect();
                    ctx_c.request_repaint();
                });
            } else if event.id == quit_id {
                quit_menu.store(true, Ordering::SeqCst);
                let mgr = manager.clone();
                let ctx_c = ctx.clone();
                let raw = hwnd_menu.load(Ordering::SeqCst);
                std::thread::spawn(move || {
                    mgr.disconnect_sync("Application closed");
                    if raw != 0 {
                        restore_window(raw);
                        post_close_window(raw);
                    }
                    ctx_c.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx_c.send_viewport_cmd(egui::ViewportCommand::Close);
                    ctx_c.request_repaint();
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    std::process::exit(0);
                });
            }
        }));

        Some(Self {
            _tray: tray,
            hwnd,
            quit_requested,
        })
    }

    pub fn capture_window_handle(&self) {
        if self.hwnd.load(Ordering::Relaxed) != 0 {
            return;
        }
        let found = find_own_main_window();
        if found != 0 {
            self.hwnd.store(found, Ordering::SeqCst);
        }
    }

    pub fn is_quit_requested(&self) -> bool {
        self.quit_requested.load(Ordering::SeqCst)
    }

    pub fn request_quit(&self) {
        self.quit_requested.store(true, Ordering::SeqCst);
    }

    pub fn set_tooltip(&self, tooltip: &str) {
        let _ = self._tray.set_tooltip(Some(tooltip));
    }

    pub fn restore_main_window(&self, ctx: &egui::Context) {
        show_main_window(&self.hwnd, ctx);
    }
}

fn show_main_window(hwnd: &Arc<AtomicIsize>, ctx: &egui::Context) {
    let raw = hwnd.load(Ordering::SeqCst);
    if raw != 0 {
        restore_window(raw);
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

fn load_tray_icon(icon_png: &[u8]) -> Option<Icon> {
    let img = image::load_from_memory(icon_png).ok()?;
    let rgba = img
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (w, h) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), w, h).ok()
}
