mod arhiva;
mod i18n;
mod integrare;
mod locatii;
mod ordine;
mod product;
mod product_manager;
mod ui;

use adw::prelude::*;
use gtk::glib;
use std::path::{Path, PathBuf};

/// Identitatea aplicației instalate (Flatpak, AppImage).
const APP_ID: &str = "io.github.ThinkRoot99.Ratres";
/// Identitatea variantei de dezvoltare: rulează alături de Ratres instalat, fără să-l atingă.
const APP_ID_DEVEL: &str = "io.github.ThinkRoot99.Ratres.Devel";

fn main() -> glib::ExitCode {
    let package = is_package();
    let data_dir = data_dir(package);
    let _ = std::fs::create_dir_all(&data_dir);
    // Datele (products.json, images/) se citesc relativ la dosarul lor.
    let _ = std::env::set_current_dir(&data_dir);

    // Ca AppImage, Ratres își pune singur lansatorul în meniul de aplicații.
    integrare::appimage();
    let app = adw::Application::builder().application_id(if package { APP_ID } else { APP_ID_DEVEL }).build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(ui::window::build);
    app.run()
}

/// Varianta finală: construită cu RATRES_PACHET=1 (rețetele Flatpak și AppImage), rulată în Flatpak sau ca AppImage.
/// Orice altă compilare din sursă e varianta de dezvoltare, cu datele ei, separate.
pub fn is_package() -> bool {
    option_env!("RATRES_PACHET").is_some_and(|v| !v.is_empty())
        || Path::new("/.flatpak-info").exists()
        || std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty())
}

/// Unde stau datele: ~/.ratres pentru varianta finală (ca ~/.lanruj la Lanruj); pentru varianta de dezvoltare,
/// RATRES_DIR sau ~/.local/share/ratres-dezvoltare, ca probele să nu atingă niciodată datele adevărate.
fn data_dir(package: bool) -> PathBuf {
    if !package {
        if let Some(d) = std::env::var_os("RATRES_DIR").filter(|d| !d.is_empty()) {
            return PathBuf::from(d);
        }
        return glib::user_data_dir().join("ratres-dezvoltare");
    }
    glib::home_dir().join(".ratres")
}
