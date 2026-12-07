//! The menu bar's CleanNotes menu on macOS: winit's (About, Services, Hide,
//! Quit) with "Check for Updates…" after About, as Mac apps have it.

use std::cell::OnceCell;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;
use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

const CHECK_FOR_UPDATES: &str = "check-for-updates";

static CHECK_CLICKED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The menu lives as long as the app (on the main thread, as AppKit's
    /// menus must).
    static MENU: OnceCell<Menu> = const { OnceCell::new() };
}

/// Puts the menu in the menu bar; call once the app has started (winit sets
/// its own when it launches).
pub fn install(ctx: &egui::Context) {
    let about = AboutMetadata { name: Some("CleanNotes".into()), version: Some(crate::update::current_label().into()), ..Default::default() };
    let app_menu = Submenu::with_items(
        "CleanNotes",
        true,
        &[
            &PredefinedMenuItem::about(Some("About CleanNotes"), Some(about)),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(CHECK_FOR_UPDATES, "Check for Updates…", true, None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(Some("Hide CleanNotes")),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(Some("Quit CleanNotes")),
        ],
    );
    let menu = match app_menu.and_then(|m| Menu::with_items(&[&m])) {
        Ok(menu) => menu,
        Err(e) => {
            eprintln!("menu bar: {e}");
            return;
        }
    };
    menu.init_for_nsapp();
    let ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        if e.id == CHECK_FOR_UPDATES {
            CHECK_CLICKED.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    })));
    MENU.with(|m| {
        let _ = m.set(menu);
    });
}

/// "Check for Updates…" was chosen (since the last call).
pub fn check_clicked() -> bool {
    CHECK_CLICKED.swap(false, Ordering::Relaxed)
}
