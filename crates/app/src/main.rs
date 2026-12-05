// V release zostave na Windows sa nezobrazí konzolové okno.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod converter;
mod editor;
mod file_dialogs;
mod ui;
#[cfg(test)]
mod ui_tests;
mod workspace;

use gpui_kit::*;
use xmltocsv_core::settings::DataDir;

use crate::workspace::Workspace;

/// Rovnaký priečinok, aký používala Tauri verzia (`app_config_dir`),
/// aby zostali zachované už uložené profily.
const APP_IDENTIFIER: &str = "sk.ggxc3.xmltocsv";

/// `XMLTOCSV_DATA_DIR` presmeruje dáta inam (testovanie bez zásahu do skutočných profilov).
fn data_dir() -> DataDir {
    if let Some(dir) = std::env::var_os("XMLTOCSV_DATA_DIR") {
        return DataDir::new(dir);
    }
    let root = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    DataDir::new(root.join(APP_IDENTIFIER))
}

fn main() {
    gpui_kit::application().with_assets(assets::AppAssets).with_quit_mode(QuitMode::LastWindowClosed).run(|cx| {
        gpui_kit::init(cx);
        ui::init_theme(cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(760.), px(600.)), cx)),
            window_min_size: Some(size(px(560.), px(440.))),
            titlebar: Some(TitlebarOptions { title: Some("XML → CSV".into()), ..Default::default() }),
            app_id: Some(APP_IDENTIFIER.into()),
            ..Default::default()
        };
        let data = data_dir();
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Workspace::new(data, window, cx)))
            .expect("okno aplikácie sa nedá otvoriť");
        cx.activate(true);
    });
}
