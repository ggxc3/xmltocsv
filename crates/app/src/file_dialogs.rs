//! Natívne súborové dialógy.
//!
//! GPUI vie otvoriť súborový dialóg, ale nevie filtrovať typy súborov ani
//! nastaviť nadpis, preto používame `rfd`. Dialóg je pripojený k oknu
//! (na macOS ako sheet, na Windows modálne), takže neblokuje GPUI slučku.

use std::path::{Path, PathBuf};

use gpui_kit::Window;
use rfd::AsyncFileDialog;

fn dialog(window: &Window) -> AsyncFileDialog {
    AsyncFileDialog::new().set_parent(window)
}

/// Výber jedného alebo viacerých XML súborov.
pub fn pick_xml_files(window: &Window) -> impl Future<Output = Vec<PathBuf>> + use<> {
    let picked = dialog(window).add_filter("XML", &["xml", "XML"]).pick_files();
    async move { picked.await.unwrap_or_default().into_iter().map(|f| f.path().to_path_buf()).collect() }
}

/// Kam uložiť jeden CSV súbor. Prepísanie existujúceho súboru potvrdí systémový dialóg.
pub fn save_csv(window: &Window, suggested: &Path) -> impl Future<Output = Option<PathBuf>> + use<> {
    let mut d = dialog(window).add_filter("CSV", &["csv"]);
    if let Some(dir) = suggested.parent() {
        d = d.set_directory(dir);
    }
    if let Some(name) = suggested.file_name() {
        d = d.set_file_name(name.to_string_lossy());
    }
    let picked = d.save_file();
    async move { picked.await.map(|f| f.path().to_path_buf()) }
}

/// Priečinok pre viac CSV súborov.
pub fn pick_output_dir(window: &Window, start: Option<&Path>) -> impl Future<Output = Option<PathBuf>> + use<> {
    let mut d = dialog(window).set_title("Kam uložiť CSV súbory?");
    if let Some(dir) = start {
        d = d.set_directory(dir);
    }
    let picked = d.pick_folder();
    async move { picked.await.map(|f| f.path().to_path_buf()) }
}

/// Súbor profilu na import.
pub fn pick_profile(window: &Window) -> impl Future<Output = Option<PathBuf>> + use<> {
    let picked = dialog(window).add_filter("Profil", &["json"]).pick_file();
    async move { picked.await.map(|f| f.path().to_path_buf()) }
}

/// Kam exportovať profil.
pub fn save_profile(window: &Window, file_name: &str) -> impl Future<Output = Option<PathBuf>> + use<> {
    let picked = dialog(window).add_filter("Profil", &["json"]).set_file_name(file_name).save_file();
    async move { picked.await.map(|f| f.path().to_path_buf()) }
}
