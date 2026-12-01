use crate::product::Product;
use crate::product_manager::{self, ProductManager};
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Align, ApplicationWindow, Box as GtkBox, Button, ContentFit, Entry, EventControllerKey,
    FileDialog, FileFilter, Frame, Label, Orientation, Picture, Window,
};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Deschide dialogul de Adăugare/Editare. `editing` = None înseamnă produs nou.
/// `on_saved` se apelează după o salvare reușită, ca lista principală să se
/// poată reîmprospăta. Portat din ProductApp.showAddEditDialog (versiunea Java).
pub fn show_dialog(
    parent: &ApplicationWindow,
    manager: Rc<RefCell<ProductManager>>,
    base_dir: PathBuf,
    editing: Option<Product>,
    on_saved: impl Fn() + 'static,
) {
    let dialog = Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(if editing.is_some() {
            "Editează Produs"
        } else {
            "Adaugă Produs"
        })
        .default_width(460)
        .resizable(false)
        .build();

    let main_box = GtkBox::new(Orientation::Vertical, 10);
    main_box.set_margin_top(10);
    main_box.set_margin_bottom(10);
    main_box.set_margin_start(10);
    main_box.set_margin_end(10);

    let cutie_entry = Entry::new();
    let produs_entry = Entry::new();
    let tag_entry = Entry::new();
    for e in [&cutie_entry, &produs_entry, &tag_entry] {
        e.set_activates_default(true);
    }

    main_box.append(&labeled_row("Cutie:", &cutie_entry));
    main_box.append(&labeled_row("Produs:", &produs_entry));
    main_box.append(&labeled_row("Tag-uri (separate prin virgulă):", &tag_entry));

    // Panoul pentru imagine
    let image_frame = Frame::new(Some("Imagine"));
    let image_box = GtkBox::new(Orientation::Vertical, 6);
    image_box.set_margin_top(6);
    image_box.set_margin_bottom(6);
    image_box.set_margin_start(6);
    image_box.set_margin_end(6);

    let preview = Picture::new();
    preview.set_size_request(200, 200);
    preview.set_content_fit(ContentFit::Contain);

    let image_path_holder: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let image_buttons = GtkBox::new(Orientation::Horizontal, 6);
    image_buttons.set_halign(Align::Center);
    let select_button = Button::with_mnemonic("Se_lectează");
    let remove_image_button = Button::with_mnemonic("Ș_terge");
    image_buttons.append(&select_button);
    image_buttons.append(&remove_image_button);

    image_box.append(&preview);
    image_box.append(&image_buttons);
    image_frame.set_child(Some(&image_box));
    main_box.append(&image_frame);

    let save_button = Button::with_mnemonic("Sal_vează");
    save_button.add_css_class("suggested-action");
    main_box.append(&save_button);

    dialog.set_child(Some(&main_box));
    dialog.set_default_widget(Some(&save_button));

    // Populare la editare
    if let Some(p) = &editing {
        cutie_entry.set_text(&p.cutie);
        produs_entry.set_text(&p.produs);
        tag_entry.set_text(&p.tag_uri.join(", "));
        *image_path_holder.borrow_mut() = p.cale_imagine.clone();
        update_preview(&preview, &p.cale_imagine, &base_dir);
    }

    // Selectează imagine: o copiază în images/ (portabilitate), actualizează preview.
    select_button.connect_clicked({
        let dialog = dialog.clone();
        let preview = preview.clone();
        let image_path_holder = image_path_holder.clone();
        let base_dir = base_dir.clone();
        move |_| {
            let filter = FileFilter::new();
            filter.set_name(Some("Imagini"));
            filter.add_pattern("*.jpg");
            filter.add_pattern("*.jpeg");
            filter.add_pattern("*.png");
            filter.add_pattern("*.gif");
            let filters = gio::ListStore::new::<FileFilter>();
            filters.append(&filter);

            let file_dialog = FileDialog::builder()
                .title("Selectează imagine")
                .filters(&filters)
                .build();

            let preview = preview.clone();
            let image_path_holder = image_path_holder.clone();
            let base_dir = base_dir.clone();
            file_dialog.open(Some(&dialog), gio::Cancellable::NONE, move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        match product_manager::copy_image_to_app_folder(
                            &path,
                            &base_dir.join("images"),
                        ) {
                            Ok(stored) => {
                                *image_path_holder.borrow_mut() = Some(stored.clone());
                                update_preview(&preview, &Some(stored), &base_dir);
                            }
                            Err(e) => {
                                eprintln!("Nu s-a putut copia imaginea lângă aplicație: {}", e);
                            }
                        }
                    }
                }
            });
        }
    });

    remove_image_button.connect_clicked({
        let preview = preview.clone();
        let image_path_holder = image_path_holder.clone();
        move |_| {
            *image_path_holder.borrow_mut() = None;
            preview.set_paintable(gtk::gdk::Paintable::NONE);
        }
    });

    // Enter = Salvează (buton implicit), Escape = închide fără să salveze.
    let key_controller = EventControllerKey::new();
    key_controller.connect_key_pressed({
        let dialog = dialog.clone();
        move |_, keyval, _, _| {
            if keyval == gdk::Key::Escape {
                dialog.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        }
    });
    dialog.add_controller(key_controller);

    save_button.connect_clicked({
        let dialog = dialog.clone();
        let cutie_entry = cutie_entry.clone();
        let produs_entry = produs_entry.clone();
        let tag_entry = tag_entry.clone();
        let image_path_holder = image_path_holder.clone();
        let manager = manager.clone();
        let editing = editing.clone();
        let base_dir = base_dir.clone();
        move |_| {
            let cutie = cutie_entry.text().trim().to_string();
            let produs = produs_entry.text().trim().to_string();
            let tag_text = tag_entry.text().trim().to_string();

            if cutie.is_empty() || produs.is_empty() {
                let alert = gtk::AlertDialog::builder()
                    .message("Completează câmpurile obligatorii: Cutie și Produs")
                    .build();
                alert.show(Some(&dialog));
                return;
            }

            let tag_uri: Vec<String> = if tag_text.is_empty() {
                Vec::new()
            } else {
                tag_text.split(',').map(|s| s.trim().to_string()).collect()
            };

            let cale_imagine = image_path_holder.borrow().clone();

            let new_product = Product {
                id: 0,
                cutie,
                produs,
                tag_uri,
                cale_imagine: cale_imagine.clone(),
                // câmpurile noi (categorie, cantitate, stare, note) rămân cum erau
                ..editing.clone().unwrap_or_else(|| Product::new_in("", ""))
            };

            let mut mgr = manager.borrow_mut();
            if let Some(old) = &editing {
                let old_image = old.cale_imagine.clone();
                mgr.update(old.id, new_product);
                product_manager::delete_orphaned_image(
                    mgr.products(),
                    &old_image,
                    &cale_imagine,
                    &base_dir,
                );
            } else {
                mgr.add(new_product);
            }
            drop(mgr);

            on_saved();
            dialog.close();
        }
    });

    dialog.present();
    cutie_entry.grab_focus();
}

fn labeled_row(text: &str, entry: &Entry) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let label = Label::new(Some(text));
    label.set_width_chars(28);
    label.set_halign(Align::Start);
    row.append(&label);
    entry.set_hexpand(true);
    row.append(entry);
    row
}

fn update_preview(preview: &Picture, image_path: &Option<String>, base_dir: &Path) {
    match image_path {
        Some(path) if base_dir.join(path).exists() => {
            preview.set_filename(Some(base_dir.join(path)));
        }
        _ => preview.set_paintable(gtk::gdk::Paintable::NONE),
    }
}
