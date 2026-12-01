use super::product_row::build_row;
use crate::product::Product;
use crate::product_manager::ProductManager;
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, EventControllerKey, ListBox,
    Orientation, PropagationPhase, ScrolledWindow, SearchEntry, SelectionMode,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub fn build_ui(app: &Application) {
    // GtkApplication poate invoca "activate" de mai multe ori (ex: relansare
    // rapidă în timp ce instanța anterioară e încă înregistrată pe D-Bus).
    // Comportamentul corect e să refolosim fereastra existentă, nu să creăm
    // una nouă de fiecare dată.
    if let Some(existing) = app.active_window() {
        existing.present();
        return;
    }

    let base_dir = PathBuf::from(".");
    let manager = Rc::new(RefCell::new(ProductManager::new(PathBuf::from(
        "products.json",
    ))));

    let window = ApplicationWindow::builder()
        .application(app)
        .title(if crate::is_package() { "Ratres" } else { "Ratres (dezvoltare)" })
        .default_width(800)
        .default_height(600)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 0);

    // Bara de instrumente
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    toolbar.set_margin_top(6);
    toolbar.set_margin_bottom(6);
    toolbar.set_margin_start(6);
    toolbar.set_margin_end(6);
    let add_button = Button::with_mnemonic("_Adaugă");
    let edit_button = Button::with_mnemonic("_Editează");
    let delete_button = Button::with_mnemonic("Ș_terge");
    toolbar.append(&add_button);
    toolbar.append(&edit_button);
    toolbar.append(&delete_button);
    root.append(&toolbar);

    // Lista de produse
    let list_box = ListBox::new();
    list_box.set_selection_mode(SelectionMode::Single);
    refresh_list(&list_box, &manager.borrow(), &base_dir);

    let scrolled = ScrolledWindow::builder()
        .vexpand(true)
        .child(&list_box)
        .build();
    root.append(&scrolled);

    // Bara de căutare
    let search_bar = GtkBox::new(Orientation::Horizontal, 6);
    search_bar.set_margin_top(6);
    search_bar.set_margin_bottom(6);
    search_bar.set_margin_start(6);
    search_bar.set_margin_end(6);
    let search_entry = SearchEntry::new();
    search_entry.set_hexpand(true);
    let search_button = Button::with_mnemonic("_Caută");
    search_bar.append(&search_entry);
    search_bar.append(&search_button);
    root.append(&search_bar);

    window.set_child(Some(&root));

    // Caută la Enter și la clic pe buton; golirea câmpului reface lista.
    let perform_search = {
        let manager = manager.clone();
        let list_box = list_box.clone();
        let base_dir = base_dir.clone();
        let search_entry = search_entry.clone();
        move || {
            let query = search_entry.text();
            let manager = manager.borrow();
            if query.is_empty() {
                refresh_list(&list_box, &manager, &base_dir);
            } else {
                let results = manager.search(&query);
                replace_list(&list_box, &results, &base_dir);
            }
        }
    };

    search_entry.connect_activate({
        let perform_search = perform_search.clone();
        move |_| perform_search()
    });
    search_button.connect_clicked({
        let perform_search = perform_search.clone();
        move |_| perform_search()
    });
    search_entry.connect_search_changed({
        let manager = manager.clone();
        let list_box = list_box.clone();
        let base_dir = base_dir.clone();
        move |entry| {
            if entry.text().is_empty() {
                refresh_list(&list_box, &manager.borrow(), &base_dir);
            }
        }
    });

    // Adaugă / Editează / Șterge
    add_button.connect_clicked({
        let window = window.clone();
        let manager = manager.clone();
        let base_dir = base_dir.clone();
        let list_box = list_box.clone();
        move |_| open_add_dialog(&window, manager.clone(), base_dir.clone(), list_box.clone())
    });
    edit_button.connect_clicked({
        let window = window.clone();
        let manager = manager.clone();
        let base_dir = base_dir.clone();
        let list_box = list_box.clone();
        move |_| open_edit_dialog(&window, manager.clone(), base_dir.clone(), list_box.clone())
    });
    delete_button.connect_clicked({
        let window = window.clone();
        let manager = manager.clone();
        let base_dir = base_dir.clone();
        let list_box = list_box.clone();
        move |_| delete_selected(&window, manager.clone(), base_dir.clone(), list_box.clone())
    });

    // Enter = editează produsul selectat, Delete = șterge-l (cu confirmare).
    let list_key_controller = EventControllerKey::new();
    list_key_controller.connect_key_pressed({
        let window = window.clone();
        let manager = manager.clone();
        let base_dir = base_dir.clone();
        let list_box = list_box.clone();
        move |_, keyval, _, _| match keyval {
            gdk::Key::Return | gdk::Key::KP_Enter => {
                open_edit_dialog(&window, manager.clone(), base_dir.clone(), list_box.clone());
                glib::Propagation::Stop
            }
            gdk::Key::Delete => {
                delete_selected(&window, manager.clone(), base_dir.clone(), list_box.clone());
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    list_box.add_controller(list_key_controller);

    // Scurtături globale: Ctrl+N (Adaugă), Ctrl+F (focus căutare).
    let window_key_controller = EventControllerKey::new();
    window_key_controller.set_propagation_phase(PropagationPhase::Capture);
    window_key_controller.connect_key_pressed({
        let window = window.clone();
        let manager = manager.clone();
        let base_dir = base_dir.clone();
        let list_box = list_box.clone();
        let search_entry = search_entry.clone();
        move |_, keyval, _, modifiers| {
            if modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
                match keyval {
                    gdk::Key::n | gdk::Key::N => {
                        open_add_dialog(&window, manager.clone(), base_dir.clone(), list_box.clone());
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::f | gdk::Key::F => {
                        search_entry.grab_focus();
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            glib::Propagation::Proceed
        }
    });
    window.add_controller(window_key_controller);

    window.present();
}

fn selected_id(list_box: &ListBox) -> Option<u64> {
    list_box
        .selected_row()
        .and_then(|row| row.widget_name().parse().ok())
}

fn open_add_dialog(
    window: &ApplicationWindow,
    manager: Rc<RefCell<ProductManager>>,
    base_dir: PathBuf,
    list_box: ListBox,
) {
    let manager_refresh = manager.clone();
    let base_dir_refresh = base_dir.clone();
    let list_box_refresh = list_box.clone();
    super::product_dialog::show_dialog(window, manager, base_dir, None, move || {
        refresh_list(&list_box_refresh, &manager_refresh.borrow(), &base_dir_refresh);
    });
}

fn open_edit_dialog(
    window: &ApplicationWindow,
    manager: Rc<RefCell<ProductManager>>,
    base_dir: PathBuf,
    list_box: ListBox,
) {
    let id = match selected_id(&list_box) {
        Some(id) => id,
        None => {
            let alert = gtk::AlertDialog::builder()
                .message("Selectați un produs pentru editare")
                .build();
            alert.show(Some(window));
            return;
        }
    };
    let product: Option<Product> = manager.borrow().find_by_id(id).cloned();
    if let Some(product) = product {
        let manager_refresh = manager.clone();
        let base_dir_refresh = base_dir.clone();
        let list_box_refresh = list_box.clone();
        super::product_dialog::show_dialog(window, manager, base_dir, Some(product), move || {
            refresh_list(&list_box_refresh, &manager_refresh.borrow(), &base_dir_refresh);
        });
    }
}

fn delete_selected(
    window: &ApplicationWindow,
    manager: Rc<RefCell<ProductManager>>,
    base_dir: PathBuf,
    list_box: ListBox,
) {
    let id = match selected_id(&list_box) {
        Some(id) => id,
        None => return,
    };
    let name = match manager.borrow().find_by_id(id) {
        Some(p) => p.produs.clone(),
        None => return,
    };

    let alert = gtk::AlertDialog::builder()
        .message(format!("Sigur vrei să ștergi produsul „{}”?", name))
        .buttons(["Nu", "Da"])
        .cancel_button(0)
        .default_button(0)
        .build();
    alert.choose(Some(window), gio::Cancellable::NONE, move |response| {
        if response == Ok(1) {
            manager.borrow_mut().remove(id);
            refresh_list(&list_box, &manager.borrow(), &base_dir);
        }
    });
}

/// Golește și repopulează lista din datele curente ale managerului.
/// Portat din ProductApp.refreshList (versiunea Java).
pub fn refresh_list(list_box: &ListBox, manager: &ProductManager, base_dir: &std::path::Path) {
    replace_list(list_box, manager.products(), base_dir);
}

fn replace_list(list_box: &ListBox, products: &[Product], base_dir: &std::path::Path) {
    while let Some(row) = list_box.row_at_index(0) {
        list_box.remove(&row);
    }
    for product in products {
        list_box.append(&build_row(product, base_dir));
    }
}
