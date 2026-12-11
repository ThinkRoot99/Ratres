//! Fereastra lui Ratres: categoriile în stânga, lista în mijloc, detaliile lucrului ales în dreapta,
//! editabile pe loc și salvate singure. Totul merge și din tastatură.

use crate::i18n::{quote, ro, t};
use crate::product::{STARI, Product, fold, subcategories};
use crate::product_manager::{ProductManager, copy_image_to_app_folder, delete_orphaned_image};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Filter {
    All,
    NoCategory,
    Category(String),
    Sub(String, String),
    Location(String),
}

#[derive(Clone, Copy)]
enum Export {
    Archive,
    Csv,
    Json,
}

pub struct Ui {
    window: adw::ApplicationWindow,
    manager: RefCell<ProductManager>,
    base: PathBuf,
    filter: RefCell<Filter>,
    selected: Cell<Option<u64>>,
    busy: Cell<bool>,
    save_timer: RefCell<Option<glib::SourceId>>,
    last_deleted: RefCell<Option<Product>>,
    /// Lista de dinainte de ultimul import și pozele aduse de el, pentru Anulează.
    before_import: RefCell<Option<(Vec<Product>, Vec<String>)>>,
    /// descrierile locațiilor de dinainte de o schimbare mare, pentru Anulează
    before_descriptions: RefCell<Option<BTreeMap<String, String>>>,
    /// descrierile din fișierul care se importă, puse după ce alegi Adaugă sau Înlocuiește
    incoming_descriptions: RefCell<BTreeMap<String, String>>,
    descriptions: RefCell<crate::locatii::Descriptions>,
    sidebar_filters: RefCell<Vec<Option<Filter>>>,
    /// categoriile deschise în stânga (cu subcategoriile la vedere), scrise cu `fold`
    open_cats: RefCell<BTreeSet<String>>,
    search: gtk::SearchEntry,
    sidebar: gtk::ListBox,
    list: gtk::ListBox,
    list_title: gtk::Label,
    list_count: gtk::Label,
    list_stack: gtk::Stack,
    detail_stack: gtk::Stack,
    toasts: adw::ToastOverlay,
    d_picture: gtk::Picture,
    d_picture_stack: gtk::Stack,
    d_remove_picture: gtk::Button,
    d_name: adw::EntryRow,
    d_category: adw::EntryRow,
    d_sub: adw::EntryRow,
    d_location: adw::EntryRow,
    d_quantity: adw::SpinRow,
    d_state: adw::ComboRow,
    d_tags: adw::EntryRow,
    d_notes: gtk::TextView,
}

pub fn build(app: &adw::Application) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    load_css();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .default_width(1240)
        .default_height(780)
        .width_request(900)
        .height_request(560)
        .title(if crate::is_package() { "Ratres" } else { "Ratres (dezvoltare)" })
        .build();
    if !crate::is_package() {
        window.add_css_class("devel");
    }

    // ---- antetul: + în stânga, căutarea la mijloc, meniul în dreapta
    let header = adw::HeaderBar::new();
    let add = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text(format!("{} (Ctrl+N)", t("Lucru nou", "New item")))
        .action_name("win.new")
        .build();
    add.add_css_class("suggested-action");
    header.pack_start(&add);
    let search = gtk::SearchEntry::builder()
        .placeholder_text(t("Caută în tot: nume, locație, categorie, etichete (Ctrl+F)", "Search everything: name, location, category, tags (Ctrl+F)"))
        .width_request(460)
        .build();
    header.set_title_widget(Some(&search));
    // Meniul principal, ca la Lanruj: comenzile pe teme, în submeniuri; GNOME arată singur tasta fiecăreia.
    let section = |items: &[(&str, &str)]| {
        let m = gio::Menu::new();
        for (label, action) in items {
            m.append(Some(label), Some(action));
        }
        m
    };
    let menu = gio::Menu::new();
    // Căutarea și adăugarea au bara și butonul „+” din antet (și Ctrl+F, Ctrl+N), deci nu se repetă în meniu.
    let first = gio::Menu::new();
    first.append_submenu(Some(t("Ordine și locații", "Tidying and locations")), &section(&[
        (t("Găsește greșeli și sugerează categorii…", "Find mistakes and suggest categories…"), "win.tidy"),
        (t("Redenumește categoria, subcategoria sau locația aleasă…", "Rename the selected category, subcategory or location…"), "win.edit-location"),
        (t("Adu înapoi ultimul lucru șters", "Bring back the last deleted item"), "win.undo"),
    ]));
    first.append_submenu(Some(t("Tipărește", "Print")), &section(&[
        (t("Lucrurile afișate acum în listă…", "The items the list shows now…"), "win.print"),
        (t("Etichete cu cod QR, pe locații sau pe categorii…", "QR code labels, by location or by category…"), "win.print-labels"),
    ]));
    first.append_submenu(Some(t("Importă și exportă", "Import and export")), &section(&[
        (t("Importă lucruri dintr-un fișier (ZIP, JSON, CSV)…", "Import items from a file (ZIP, JSON, CSV)…"), "win.import"),
        (t("Exportă toată lista, cu poze (ZIP)…", "Export the whole list, with pictures (ZIP)…"), "win.export"),
        (t("Exportă ca tabel pentru LibreOffice sau Excel (CSV)…", "Export as a table for LibreOffice or Excel (CSV)…"), "win.export-csv"),
        (t("Exportă datele pentru alte programe (JSON)…", "Export the data for other programs (JSON)…"), "win.export-json"),
    ]));
    first.append_submenu(Some(t("Fereastra", "Window")), &section(&[
        (t("Mărește sau micșorează fereastra", "Maximize or restore the window"), "win.maximize"),
        (t("Ecran complet", "Full screen"), "win.fullscreen"),
    ]));
    menu.append_section(None, &first);
    let second = gio::Menu::new();
    second.append_submenu(Some(t("Ajutor", "Help")), &section(&[
        (t("Documentația (pe site)", "Documentation (on the website)"), "win.help"),
        (t("Scurtături de taste", "Keyboard Shortcuts"), "win.shortcuts"),
        (t("Despre Ratres", "About Ratres"), "win.about"),
    ]));
    menu.append_section(None, &second);
    menu.append_section(None, &section(&[(t("Închide Ratres", "Quit Ratres"), "win.quit")]));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .primary(true)
        .tooltip_text(t("Meniu (F10)", "Menu (F10)"))
        .build();
    header.pack_end(&menu_button);

    // ---- stânga: categoriile
    let sidebar = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    sidebar.add_css_class("navigation-sidebar");
    let side_scroll = gtk::ScrolledWindow::builder().child(&sidebar).hscrollbar_policy(gtk::PolicyType::Never).width_request(250).build();
    side_scroll.add_css_class("ratres-sidebar");

    // ---- mijloc: lista
    let list_title = gtk::Label::builder().xalign(0.0).css_classes(["title-3"]).ellipsize(gtk::pango::EllipsizeMode::End).build();
    let list_count = gtk::Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
    let list_head = gtk::Box::new(gtk::Orientation::Vertical, 2);
    list_head.set_margin_top(14);
    list_head.set_margin_bottom(8);
    list_head.set_margin_start(18);
    list_head.set_margin_end(18);
    list_head.append(&list_title);
    list_head.append(&list_count);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    list.add_css_class("navigation-sidebar");
    list.add_css_class("ratres-list");
    let list_scroll = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let list_empty = adw::StatusPage::builder()
        .icon_name("edit-find-symbolic")
        .title(t("Nimic aici", "Nothing here"))
        .description(t("Încearcă alt cuvânt sau altă categorie, ori adaugă un lucru nou cu Ctrl+N.", "Try another word or category, or add a new item with Ctrl+N."))
        .build();
    list_empty.add_css_class("compact");
    let list_stack = gtk::Stack::new();
    list_stack.add_named(&list_scroll, Some("list"));
    list_stack.add_named(&list_empty, Some("empty"));
    let middle = gtk::Box::new(gtk::Orientation::Vertical, 0);
    middle.set_width_request(360);
    middle.append(&list_head);
    middle.append(&list_stack);
    middle.add_css_class("ratres-middle");

    // ---- dreapta: detaliile
    let d_picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).height_request(220).build();
    let pic_empty = gtk::Box::new(gtk::Orientation::Vertical, 8);
    pic_empty.set_valign(gtk::Align::Center);
    let pic_icon = gtk::Image::from_icon_name("image-x-generic-symbolic");
    pic_icon.set_pixel_size(48);
    pic_icon.add_css_class("dim-label");
    pic_empty.append(&pic_icon);
    pic_empty.append(&gtk::Label::builder().label(t("Fără poză. Alege una sau trage-o aici.", "No picture. Choose one or drop it here.")).css_classes(["dim-label"]).build());
    let d_picture_stack = gtk::Stack::new();
    d_picture_stack.add_named(&pic_empty, Some("empty"));
    d_picture_stack.add_named(&d_picture, Some("picture"));
    d_picture_stack.set_height_request(220);
    let pic_frame = gtk::Frame::builder().child(&d_picture_stack).build();
    pic_frame.add_css_class("ratres-picture");
    let choose_picture = gtk::Button::builder().label(t("Alege o poză…", "Choose a picture…")).build();
    choose_picture.add_css_class("pill");
    let d_remove_picture = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(t("Scoate poza", "Remove the picture")).build();
    d_remove_picture.add_css_class("circular");
    let pic_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    pic_buttons.set_halign(gtk::Align::Center);
    pic_buttons.append(&choose_picture);
    pic_buttons.append(&d_remove_picture);

    let d_name = adw::EntryRow::builder().title(t("Nume", "Name")).build();
    let d_category = adw::EntryRow::builder().title(t("Categorie", "Category")).build();
    let d_sub = adw::EntryRow::builder().title(t("Subcategorii, despărțite prin virgulă", "Subcategories, separated by commas")).build();
    let d_location = adw::EntryRow::builder().title(t("Locație", "Location")).build();
    let d_quantity = adw::SpinRow::with_range(1.0, 99999.0, 1.0);
    d_quantity.set_title(t("Cantitate", "Quantity"));
    let states: Vec<&str> = STARI.iter().map(|(_, r, e)| if ro() { *r } else { *e }).collect();
    let d_state = adw::ComboRow::builder().title(t("Stare", "State")).model(&gtk::StringList::new(&states)).build();
    let d_tags = adw::EntryRow::builder().title(t("Etichete, despărțite prin virgulă", "Tags, separated by commas")).build();
    let main_group = adw::PreferencesGroup::new();
    main_group.add(&d_name);
    let place_group = adw::PreferencesGroup::builder().title(t("Unde și ce", "Where and what")).build();
    for r in [d_category.upcast_ref::<gtk::Widget>(), d_sub.upcast_ref(), d_location.upcast_ref(), d_quantity.upcast_ref(), d_state.upcast_ref(), d_tags.upcast_ref()] {
        place_group.add(r);
    }
    let d_notes = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(10).bottom_margin(10).left_margin(12).right_margin(12).build();
    d_notes.set_size_request(-1, 90);
    let notes_frame = gtk::Frame::builder().child(&d_notes).build();
    notes_frame.add_css_class("ratres-notes");
    let notes_group = adw::PreferencesGroup::builder().title(t("Note", "Notes")).build();
    notes_group.add(&notes_frame);
    let delete = gtk::Button::builder().label(t("Șterge lucrul", "Delete item")).halign(gtk::Align::Center).action_name("win.delete").build();
    delete.add_css_class("destructive-action");
    delete.add_css_class("pill");
    let detail = gtk::Box::new(gtk::Orientation::Vertical, 18);
    detail.set_margin_top(22);
    detail.set_margin_bottom(28);
    detail.set_margin_start(24);
    detail.set_margin_end(24);
    detail.append(&pic_frame);
    detail.append(&pic_buttons);
    detail.append(&main_group);
    detail.append(&place_group);
    detail.append(&notes_group);
    detail.append(&delete);
    let clamp = adw::Clamp::builder().maximum_size(620).child(&detail).build();
    let detail_scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).hexpand(true).build();
    let detail_empty = adw::StatusPage::builder()
        .icon_name("io.github.ThinkRoot99.Ratres")
        .title(t("Alege un lucru din listă", "Pick an item from the list"))
        .description(t("Detaliile lui apar aici și le poți schimba pe loc. Lucru nou: Ctrl+N.", "Its details show here, and you can change them right away. New item: Ctrl+N."))
        .build();
    let detail_stack = gtk::Stack::new();
    detail_stack.add_named(&detail_empty, Some("empty"));
    detail_stack.add_named(&detail_scroll, Some("item"));

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let side_sep = gtk::Separator::new(gtk::Orientation::Vertical);
    body.append(&side_scroll);
    body.append(&side_sep);
    body.append(&middle);
    body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    body.append(&detail_stack);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&body));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));
    window.set_content(Some(&view));

    let ui = Rc::new(Ui {
        window: window.clone(),
        manager: RefCell::new(ProductManager::new(PathBuf::from("products.json"))),
        base: PathBuf::from("."),
        filter: RefCell::new(Filter::All),
        selected: Cell::new(None),
        busy: Cell::new(false),
        save_timer: RefCell::new(None),
        last_deleted: RefCell::new(None),
        before_import: RefCell::new(None),
        before_descriptions: RefCell::new(None),
        incoming_descriptions: RefCell::new(BTreeMap::new()),
        descriptions: RefCell::new(crate::locatii::Descriptions::load(PathBuf::from(crate::locatii::FILE))),
        sidebar_filters: RefCell::new(Vec::new()),
        open_cats: RefCell::new(BTreeSet::new()),
        search,
        sidebar,
        list,
        list_title,
        list_count,
        list_stack,
        detail_stack,
        toasts,
        d_picture,
        d_picture_stack,
        d_remove_picture: d_remove_picture.clone(),
        d_name,
        d_category,
        d_sub,
        d_location,
        d_quantity,
        d_state,
        d_tags,
        d_notes,
    });
    wire(&ui, &choose_picture, &pic_frame);
    // Fereastra ține starea în viață cât e deschisă: toate legăturile de mai sus o țin doar slab (Weak),
    // ca să nu facă un cerc care n-ar mai elibera nimic. Fără rândul ăsta, starea dispare după pornire
    // și clicurile nu mai au la cine ajunge.
    let keep = ui.clone();
    window.connect_destroy(move |_| {
        let _ = &keep;
    });
    ui.refresh_sidebar();
    ui.refresh_list();
    window.present();
    ui.list.grab_focus();
    #[cfg(debug_assertions)]
    probe(&ui);
}

fn load_css() {
    let css = gtk::CssProvider::new();
    css.load_from_string(
        ".ratres-sidebar { background-color: var(--sidebar-bg-color); }
         .ratres-list row { padding: 8px 10px; border-radius: 10px; }
         .ratres-thumb { border-radius: 8px; background-color: alpha(currentColor, 0.07); }
         .ratres-picture { border-radius: 14px; background-color: alpha(currentColor, 0.04); }
         .ratres-notes { border-radius: 12px; }
         .ratres-notes textview, .ratres-notes text { background: none; }
         .ratres-count { font-size: 0.85em; padding: 0 7px; border-radius: 99px; background-color: alpha(currentColor, 0.08); }
         .ratres-qty { font-weight: 700; font-size: 0.9em; padding: 1px 8px; border-radius: 99px; background-color: alpha(var(--accent-bg-color), 0.15); color: var(--accent-color); }
         .ratres-state { font-size: 0.8em; font-weight: 700; padding: 1px 8px; border-radius: 99px; }
         .stare-nou { background-color: alpha(var(--success-bg-color), 0.18); color: var(--success-color); }
         .stare-folosit { background-color: alpha(currentColor, 0.08); }
         .stare-defect { background-color: alpha(var(--error-bg-color), 0.18); color: var(--error-color); }
         .stare-de-reparat { background-color: alpha(var(--warning-bg-color), 0.22); color: var(--warning-color); }
         .stare-de-vandut { background-color: alpha(var(--accent-bg-color), 0.15); color: var(--accent-color); }
         .ratres-section { font-size: 0.78em; font-weight: 800; letter-spacing: 0.06em; opacity: 0.55; margin: 12px 6px 2px; }",
    );
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        // varianta de dezvoltare își găsește iconița în dosarul proiectului
        if !crate::is_package() {
            gtk::IconTheme::for_display(&display).add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons"));
        }
    }
}

fn wire(ui: &Rc<Ui>, choose_picture: &gtk::Button, pic_frame: &gtk::Frame) {
    let w = &ui.window;
    let action = |name: &str, f: Rc<dyn Fn(&Rc<Ui>)>| {
        let a = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(ui);
        #[cfg(debug_assertions)]
        let traced = name.to_string();
        a.connect_activate(move |_, _| {
            // doar la dezvoltare: RATRES_URMA=1 spune fiecare comandă pornită, pentru probele cu taste adevărate
            #[cfg(debug_assertions)]
            if std::env::var_os("RATRES_URMA").is_some() {
                eprintln!("ACTIUNE {traced}");
            }
            if let Some(ui) = weak.upgrade() {
                f(&ui);
            }
        });
        w.add_action(&a);
    };
    action("new", Rc::new(|ui| ui.new_item()));
    action("delete", Rc::new(|ui| ui.delete_selected()));
    action("undo", Rc::new(|ui| ui.undo()));
    action("search", Rc::new(|ui| {
        ui.search.grab_focus();
    }));
    action("shortcuts", Rc::new(|ui| ui.show_shortcuts()));
    action("about", Rc::new(|ui| ui.show_about()));
    action("print", Rc::new(|ui| ui.print()));
    action("import", Rc::new(|ui| ui.import()));
    action("export", Rc::new(|ui| ui.export(Export::Archive)));
    action("export-csv", Rc::new(|ui| ui.export(Export::Csv)));
    action("export-json", Rc::new(|ui| ui.export(Export::Json)));
    action("undo-import", Rc::new(|ui| ui.undo_import()));
    action("print-labels", Rc::new(|ui| ui.print_labels()));
    action("print-this-label", Rc::new(|ui| ui.print_this_label()));
    action("tidy", Rc::new(|ui| ui.show_tidy()));
    action("edit-location", Rc::new(|ui| match ui.filter.borrow().clone() {
        Filter::Category(_) | Filter::Sub(..) if ui.search.text().trim().is_empty() => ui.edit_category(),
        _ => ui.edit_location(),
    }));
    action("fullscreen", Rc::new(|ui| ui.window.set_fullscreened(!ui.window.is_fullscreen())));
    action("maximize", Rc::new(|ui| ui.window.set_maximized(!ui.window.is_maximized())));
    action("help", Rc::new(|ui| {
        let url = if ro() { "https://ratres.thinkopen.ro/lang/ro/documentatie.html" } else { "https://ratres.thinkopen.ro/docs.html" };
        gtk::UriLauncher::new(url).launch(Some(&ui.window), gio::Cancellable::NONE, |_| {});
    }));
    action("quit", Rc::new(|ui| {
        ui.flush_save();
        if let Some(app) = ui.window.application() {
            app.quit();
        }
    }));
    ui.update_location_actions();
    if let Some(app) = w.application() {
        app.set_accels_for_action("win.print", &["<Control>p"]);
        app.set_accels_for_action("win.import", &["<Control>o"]);
        app.set_accels_for_action("win.export", &["<Control>e"]);
        app.set_accels_for_action("win.export-csv", &["<Control><Shift>e"]);
        app.set_accels_for_action("win.export-json", &["<Control><Shift>j"]);
        app.set_accels_for_action("win.print-labels", &["<Control><Shift>p"]);
        app.set_accels_for_action("win.tidy", &["<Control>t"]);
        app.set_accels_for_action("win.edit-location", &["<Shift>F2"]);
        app.set_accels_for_action("win.maximize", &["F11"]);
        app.set_accels_for_action("win.fullscreen", &["<Shift>F11"]);
        app.set_accels_for_action("win.help", &["F1"]);
        app.set_accels_for_action("win.quit", &["<Control>q"]);
        app.set_accels_for_action("win.new", &["<Control>n"]);
        app.set_accels_for_action("win.undo", &["<Control>z"]);
        app.set_accels_for_action("win.search", &["<Control>f"]);
        app.set_accels_for_action("win.shortcuts", &["<Control>question", "<Control>slash"]);
    }

    // clic dreapta pe o categorie, subcategorie sau locație (sau tasta Meniu / Shift+F10 pe ea): redenumește, etichetă
    let right = gtk::GestureClick::builder().button(3).build();
    let weak = Rc::downgrade(ui);
    right.connect_pressed(move |g, _, x, y| {
        let Some(ui) = weak.upgrade() else { return };
        let Some(row) = ui.sidebar.row_at_y(y as i32) else { return };
        if ui.location_menu(&row, Some((x, y))) {
            g.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    ui.sidebar.add_controller(right);
    let menu_key = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(ui);
    menu_key.connect_key_pressed(move |_, key, _, mods| {
        let Some(ui) = weak.upgrade() else { return glib::Propagation::Proceed };
        let wanted = key == gdk::Key::Menu || (key == gdk::Key::F10 && mods.contains(gdk::ModifierType::SHIFT_MASK));
        let row = gtk::prelude::GtkWindowExt::focus(&ui.window).and_then(|f| f.ancestor(gtk::ListBoxRow::static_type())).and_then(|r| r.downcast::<gtk::ListBoxRow>().ok());
        match row {
            Some(row) if wanted && ui.location_menu(&row, None) => glib::Propagation::Stop,
            _ => glib::Propagation::Proceed,
        }
    });
    ui.sidebar.add_controller(menu_key);

    // clic pe săgeata unei categorii: strânge sau deschide subcategoriile, fără să schimbe alegerea
    let arrow_click = gtk::GestureClick::builder().button(1).propagation_phase(gtk::PropagationPhase::Capture).build();
    let weak = Rc::downgrade(ui);
    arrow_click.connect_pressed(move |g, _, x, y| {
        let Some(ui) = weak.upgrade() else { return };
        let on_arrow = ui.sidebar.pick(x, y, gtk::PickFlags::DEFAULT).is_some_and(|w| w.widget_name() == "ratres-arrow" && w.downcast_ref::<gtk::Image>().is_some_and(|i| i.icon_name().is_some_and(|n| !n.is_empty())));
        let Some(row) = ui.sidebar.row_at_y(y as i32) else { return };
        if !on_arrow {
            return;
        }
        if let Some(Some(Filter::Category(c))) = ui.sidebar_filters.borrow().get(row.index() as usize).cloned() {
            g.set_state(gtk::EventSequenceState::Claimed);
            ui.toggle_cat(&c, None);
        }
    });
    ui.sidebar.add_controller(arrow_click);
    let arrow_keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(ui);
    arrow_keys.connect_key_pressed(move |_, key, _, _| {
        let Some(ui) = weak.upgrade() else { return glib::Propagation::Proceed };
        let open = match key {
            gdk::Key::Right | gdk::Key::KP_Right | gdk::Key::plus | gdk::Key::KP_Add => true,
            gdk::Key::Left | gdk::Key::KP_Left | gdk::Key::minus | gdk::Key::KP_Subtract => false,
            _ => return glib::Propagation::Proceed,
        };
        let current = ui.filter.borrow().clone();
        match current {
            Filter::Category(c) => {
                ui.toggle_cat(&c, Some(open));
                glib::Propagation::Stop
            }
            // ← pe o subcategorie urcă la categoria ei și o strânge
            Filter::Sub(c, _) if !open => {
                *ui.filter.borrow_mut() = Filter::Category(c.clone());
                ui.toggle_cat(&c, Some(false));
                ui.refresh_list();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    ui.sidebar.add_controller(arrow_keys);

    // alegerea din stânga
    let weak = Rc::downgrade(ui);
    ui.sidebar.connect_row_selected(move |_, row| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.busy.get() {
            return;
        }
        let Some(row) = row else { return };
        let f = ui.sidebar_filters.borrow().get(row.index() as usize).cloned().flatten();
        if let Some(f) = f {
            if let Filter::Category(c) = &f {
                ui.open_only(c);
            }
            *ui.filter.borrow_mut() = f;
            if !ui.search.text().is_empty() {
                ui.busy.set(true);
                ui.search.set_text("");
                ui.busy.set(false);
            }
            ui.refresh_list();
        }
    });
    // alegerea din listă
    let weak = Rc::downgrade(ui);
    ui.list.connect_row_selected(move |_, row| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.busy.get() {
            return;
        }
        ui.flush_save();
        let id = row.and_then(|r| r.widget_name().parse::<u64>().ok());
        ui.selected.set(id);
        ui.show_detail();
    });
    // Enter sau dublu clic pe un rând: la detalii, pe Nume
    let weak = Rc::downgrade(ui);
    ui.list.connect_row_activated(move |_, _| {
        if let Some(ui) = weak.upgrade() {
            ui.d_name.grab_focus();
        }
    });
    // căutarea
    let weak = Rc::downgrade(ui);
    ui.search.connect_search_changed(move |_| {
        if let Some(ui) = weak.upgrade()
            && !ui.busy.get()
        {
            ui.refresh_list();
        }
    });
    let weak = Rc::downgrade(ui);
    ui.search.connect_stop_search(move |s| {
        s.set_text("");
        if let Some(ui) = weak.upgrade() {
            ui.list.grab_focus();
        }
    });
    let weak = Rc::downgrade(ui);
    ui.search.connect_activate(move |_| {
        if let Some(ui) = weak.upgrade()
            && let Some(row) = ui.list.row_at_index(0)
        {
            ui.list.select_row(Some(&row));
            row.grab_focus();
        }
    });

    // detaliile se salvează singure, la o clipă după ce te oprești din scris
    for e in [&ui.d_name, &ui.d_category, &ui.d_sub, &ui.d_location, &ui.d_tags] {
        let weak = Rc::downgrade(ui);
        e.connect_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.schedule_save();
            }
        });
    }
    let weak = Rc::downgrade(ui);
    ui.d_quantity.connect_notify_local(Some("value"), move |_, _| {
        if let Some(ui) = weak.upgrade() {
            ui.schedule_save();
        }
    });
    let weak = Rc::downgrade(ui);
    ui.d_state.connect_selected_notify(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.schedule_save();
        }
    });
    let weak = Rc::downgrade(ui);
    ui.d_notes.buffer().connect_changed(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.schedule_save();
        }
    });

    // poza: buton, ștergere, tragere în fereastră
    let weak = Rc::downgrade(ui);
    choose_picture.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.choose_picture();
        }
    });
    let weak = Rc::downgrade(ui);
    ui.d_remove_picture.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.set_picture(None);
        }
    });
    let drop = gtk::DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
    let weak = Rc::downgrade(ui);
    drop.connect_drop(move |_, value, _, _| {
        let (Some(ui), Ok(file)) = (weak.upgrade(), value.get::<gio::File>()) else { return false };
        match file.path() {
            Some(p) => {
                ui.set_picture(Some(p));
                true
            }
            None => false,
        }
    });
    pic_frame.add_controller(drop);

    // tastele care nu sunt acțiuni: Delete, F2, Esc, Ctrl+1…9
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(ui);
    keys.connect_key_pressed(move |_, key, _, mods| {
        let Some(ui) = weak.upgrade() else { return glib::Propagation::Proceed };
        #[cfg(debug_assertions)]
        if std::env::var_os("RATRES_URMA").is_some() {
            let f = gtk::prelude::GtkWindowExt::focus(&ui.window);
            eprintln!("TASTA {} {mods:?} focus={:?}", key.name().unwrap_or_default(), f.map(|w| format!("{} {}", w.type_().name(), w.widget_name())));
        }
        let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
        let in_list = gtk::prelude::GtkWindowExt::focus(&ui.window).is_some_and(|f| f.is_ancestor(&ui.list) || f == *ui.list.upcast_ref::<gtk::Widget>());
        match key {
            gdk::Key::Delete | gdk::Key::KP_Delete if in_list => {
                ui.delete_selected();
                glib::Propagation::Stop
            }
            gdk::Key::F2 if !mods.contains(gdk::ModifierType::SHIFT_MASK) => {
                ui.d_name.grab_focus();
                glib::Propagation::Stop
            }
            gdk::Key::Escape if !in_list && !ui.search.has_focus() => {
                // din detalii, înapoi în listă, pe rândul ales
                ui.flush_save();
                match ui.list.selected_row() {
                    Some(r) => r.grab_focus(),
                    None => ui.list.grab_focus(),
                };
                glib::Propagation::Stop
            }
            k if ctrl => {
                let n = match k {
                    gdk::Key::_1 => 1, gdk::Key::_2 => 2, gdk::Key::_3 => 3, gdk::Key::_4 => 4, gdk::Key::_5 => 5,
                    gdk::Key::_6 => 6, gdk::Key::_7 => 7, gdk::Key::_8 => 8, gdk::Key::_9 => 9,
                    _ => return glib::Propagation::Proceed,
                };
                ui.jump_to_category(n);
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    w.add_controller(keys);

    let weak = Rc::downgrade(ui);
    w.connect_close_request(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.flush_save();
        }
        glib::Propagation::Proceed
    });
}

impl Ui {
    fn categories(&self) -> Vec<(String, Vec<(String, usize)>, usize)> {
        let m = self.manager.borrow();
        let mut cats: Vec<(String, Vec<(String, usize)>, usize)> = Vec::new();
        for p in m.products().iter().filter(|p| !p.categorie.trim().is_empty()) {
            let c = p.categorie.trim().to_string();
            let i = match cats.iter().position(|(x, _, _)| fold(x) == fold(&c)) {
                Some(i) => i,
                None => {
                    cats.push((c, Vec::new(), 0));
                    cats.len() - 1
                }
            };
            cats[i].2 += 1;
            for s in subcategories(&p.subcategorie) {
                match cats[i].1.iter().position(|(x, _)| fold(x) == fold(&s)) {
                    Some(j) => cats[i].1[j].1 += 1,
                    None => cats[i].1.push((s, 1)),
                }
            }
        }
        cats.sort_by_key(|(c, _, _)| fold(c));
        for c in &mut cats {
            c.1.sort_by_key(|(s, _)| fold(s));
        }
        cats
    }

    fn locations(&self) -> Vec<(String, usize)> {
        let m = self.manager.borrow();
        let mut out: Vec<(String, usize)> = Vec::new();
        for p in m.products().iter().filter(|p| !p.cutie.trim().is_empty()) {
            match out.iter().position(|(x, _)| fold(x) == fold(p.cutie.trim())) {
                Some(i) => out[i].1 += 1,
                None => out.push((p.cutie.trim().to_string(), 1)),
            }
        }
        out.sort_by_key(|(l, _)| fold(l));
        out
    }

    /// Deschide categoria aleasă și le strânge pe celelalte, ca lista din stânga să rămână scurtă.
    /// Se reface după semnalul în care a fost chemată (nu se poate reface lista din mijlocul alegerii).
    fn open_only(self: &Rc<Self>, category: &str) {
        let key = fold(category);
        let has_subs = self.categories().iter().any(|(c, s, _)| fold(c) == key && !s.is_empty());
        let mut open = self.open_cats.borrow_mut();
        let wanted: BTreeSet<String> = if has_subs { [key].into() } else { BTreeSet::new() };
        if *open == wanted {
            return;
        }
        *open = wanted;
        drop(open);
        self.refresh_sidebar_later();
    }

    /// Strânge (Some(false)), deschide (Some(true)) sau întoarce (None) o categorie, păstrând alegerea.
    fn toggle_cat(self: &Rc<Self>, category: &str, open: Option<bool>) {
        let key = fold(category);
        let now = self.open_cats.borrow().contains(&key);
        let want = open.unwrap_or(!now);
        if want == now {
            return;
        }
        if want {
            self.open_cats.borrow_mut().insert(key);
        } else {
            self.open_cats.borrow_mut().remove(&key);
            // o subcategorie aleasă care se ascunde lasă locul categoriei ei
            let parent = matches!(&*self.filter.borrow(), Filter::Sub(c, _) if fold(c) == fold(category));
            if parent {
                *self.filter.borrow_mut() = Filter::Category(category.to_string());
                self.refresh_list();
            }
        }
        self.refresh_sidebar_later();
    }

    /// Reface lista din stânga după semnalul curent; dacă focusul era în ea, rămâne pe rândul ales.
    fn refresh_sidebar_later(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(ui) = weak.upgrade() else { return };
            let had_focus = gtk::prelude::GtkWindowExt::focus(&ui.window).is_some_and(|f| f.is_ancestor(&ui.sidebar));
            ui.refresh_sidebar();
            if had_focus && let Some(row) = ui.sidebar.selected_row() {
                row.grab_focus();
            }
        });
    }

    fn refresh_sidebar(&self) {
        self.busy.set(true);
        while let Some(c) = self.sidebar.first_child() {
            self.sidebar.remove(&c);
        }
        let mut filters: Vec<Option<Filter>> = Vec::new();
        let total = self.manager.borrow().products().len();
        let none = self.manager.borrow().products().iter().filter(|p| p.categorie.trim().is_empty()).count();
        // arrow: None = fără loc de săgeată; Some(None) = loc gol; Some(Some(deschisă)) = săgeata categoriei
        let add_row = |filters: &mut Vec<Option<Filter>>, label: &str, count: usize, icon: Option<&str>, indent: bool, arrow: Option<Option<bool>>, f: Filter| {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            if indent {
                b.set_margin_start(52);
            }
            if let Some(a) = arrow {
                // săgeata care strânge sau deschide subcategoriile; categoriile fără subcategorii au un loc gol, ca să stea la rând
                let img = gtk::Image::from_icon_name(match a {
                    Some(true) => "pan-down-symbolic",
                    Some(false) => "pan-end-symbolic",
                    None => "",
                });
                img.set_widget_name("ratres-arrow");
                img.set_pixel_size(16);
                if a.is_some() {
                    img.set_tooltip_text(Some(t("Strânge sau deschide subcategoriile (← →)", "Collapse or expand the subcategories (← →)")));
                }
                b.append(&img);
            }
            if let Some(i) = icon {
                b.append(&gtk::Image::from_icon_name(i));
            }
            b.append(&gtk::Label::builder().label(label).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
            b.append(&gtk::Label::builder().label(count.to_string()).css_classes(["ratres-count", "dim-label"]).build());
            let row = gtk::ListBoxRow::builder().child(&b).build();
            self.sidebar.append(&row);
            filters.push(Some(f));
        };
        let add_section = |filters: &mut Vec<Option<Filter>>, label: &str| {
            let l = gtk::Label::builder().label(label.to_uppercase()).xalign(0.0).css_classes(["ratres-section"]).build();
            let row = gtk::ListBoxRow::builder().child(&l).selectable(false).activatable(false).focusable(false).build();
            self.sidebar.append(&row);
            filters.push(None);
        };
        add_row(&mut filters, t("Toate", "All items"), total, Some("view-grid-symbolic"), false, None, Filter::All);
        let cats = self.categories();
        if !cats.is_empty() || none > 0 {
            add_section(&mut filters, t("Categorii", "Categories"));
        }
        // subcategoria aleasă își ține categoria deschisă
        if let Filter::Sub(c, _) = &*self.filter.borrow() {
            self.open_cats.borrow_mut().insert(fold(c));
        }
        for (c, subs, n) in &cats {
            let open = self.open_cats.borrow().contains(&fold(c));
            let arrow = if subs.is_empty() { None } else { Some(open) };
            add_row(&mut filters, c, *n, Some("folder-symbolic"), false, Some(arrow), Filter::Category(c.clone()));
            if open {
                for (s, k) in subs {
                    add_row(&mut filters, s, *k, None, true, None, Filter::Sub(c.clone(), s.clone()));
                }
            }
        }
        if none > 0 {
            add_row(&mut filters, t("Fără categorie", "No category"), none, Some("folder-open-symbolic"), false, Some(None), Filter::NoCategory);
        }
        let locs = self.locations();
        if !locs.is_empty() {
            add_section(&mut filters, t("Locații", "Locations"));
        }
        for (l, n) in &locs {
            add_row(&mut filters, l, *n, Some("mark-location-symbolic"), false, None, Filter::Location(l.clone()));
        }
        // rămâne aleasă aceeași intrare, dacă mai există
        let current = self.filter.borrow().clone();
        let pos = filters.iter().position(|f| f.as_ref() == Some(&current)).unwrap_or(0);
        if pos == 0 && current != Filter::All {
            *self.filter.borrow_mut() = Filter::All;
        }
        *self.sidebar_filters.borrow_mut() = filters;
        if let Some(row) = self.sidebar.row_at_index(pos as i32) {
            self.sidebar.select_row(Some(&row));
        }
        self.busy.set(false);
    }

    fn visible_items(&self) -> Vec<Product> {
        let m = self.manager.borrow();
        let q = self.search.text().to_string();
        let mut items: Vec<Product> = if !q.trim().is_empty() {
            m.search(&q)
        } else {
            let f = self.filter.borrow();
            m.products()
                .iter()
                .filter(|p| match &*f {
                    Filter::All => true,
                    Filter::NoCategory => p.categorie.trim().is_empty(),
                    Filter::Category(c) => fold(p.categorie.trim()) == fold(c),
                    Filter::Sub(c, s) => fold(p.categorie.trim()) == fold(c) && subcategories(&p.subcategorie).iter().any(|x| fold(x) == fold(s)),
                    Filter::Location(l) => fold(p.cutie.trim()) == fold(l),
                })
                .cloned()
                .collect()
        };
        items.sort_by_key(|p| (fold(&p.categorie), fold(&p.subcategorie), fold(&p.produs)));
        items
    }

    fn refresh_list(&self) {
        self.update_location_actions();
        self.busy.set(true);
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let items = self.visible_items();
        let q = self.search.text().to_string();
        let title = if !q.trim().is_empty() {
            format!("{} {}", t("Rezultate pentru", "Results for"), quote(q.trim()))
        } else {
            match &*self.filter.borrow() {
                Filter::All => t("Toate", "All items").to_string(),
                Filter::NoCategory => t("Fără categorie", "No category").to_string(),
                Filter::Category(c) => c.clone(),
                Filter::Sub(c, s) => format!("{c} › {s}"),
                Filter::Location(l) => l.clone(),
            }
        };
        self.list_title.set_label(&title);
        let description = match &*self.filter.borrow() {
            Filter::Location(l) if q.trim().is_empty() => self.descriptions.borrow().get(l).map(str::to_string),
            _ => None,
        };
        self.list_count.set_label(&match description {
            Some(d) => format!("{} · {d}", count_text(items.len())),
            None => count_text(items.len()),
        });
        let mut selected_row = None;
        for p in &items {
            let row = self.item_row(p);
            if Some(p.id) == self.selected.get() {
                selected_row = Some(row.clone());
            }
            self.list.append(&row);
        }
        self.list_stack.set_visible_child_name(if items.is_empty() { "empty" } else { "list" });
        match selected_row {
            Some(r) => self.list.select_row(Some(&r)),
            None => {
                self.list.unselect_all();
                if self.selected.get().is_some() && !items.iter().any(|p| Some(p.id) == self.selected.get()) {
                    self.selected.set(None);
                    self.show_detail();
                }
            }
        }
        self.busy.set(false);
    }

    fn item_row(&self, p: &Product) -> gtk::ListBoxRow {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let thumb: gtk::Widget = match &p.cale_imagine {
            Some(path) if let Some(tex) = thumbnail(&self.base.join(path)) => {
                // mărime fixă: o poză mare ar crește altfel până la mărimea ei și ar înghiți numele
                let img = gtk::Image::from_paintable(Some(&tex));
                img.set_pixel_size(44);
                img.set_size_request(44, 44);
                img.set_overflow(gtk::Overflow::Hidden);
                img.upcast()
            }
            _ => {
                let i = gtk::Image::from_icon_name("package-x-generic-symbolic");
                i.set_pixel_size(22);
                i.set_size_request(44, 44);
                i.add_css_class("dim-label");
                i.upcast()
            }
        };
        thumb.add_css_class("ratres-thumb");
        thumb.set_valign(gtk::Align::Center);
        b.append(&thumb);
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        let name = if p.produs.trim().is_empty() { t("Fără nume", "No name").to_string() } else { p.produs.clone() };
        text.append(&gtk::Label::builder().label(name).xalign(0.0).css_classes(["heading"]).ellipsize(gtk::pango::EllipsizeMode::End).build());
        let mut sub: Vec<String> = Vec::new();
        if !p.cutie.trim().is_empty() {
            sub.push(p.cutie.trim().to_string());
        }
        let subs = subcategories(&p.subcategorie).join(", ");
        match (p.categorie.trim(), subs.as_str()) {
            ("", _) => {}
            (c, "") => sub.push(c.to_string()),
            (c, s) => sub.push(format!("{c} › {s}")),
        }
        if !sub.is_empty() {
            text.append(&gtk::Label::builder().label(sub.join(" · ")).xalign(0.0).css_classes(["dim-label", "caption"]).ellipsize(gtk::pango::EllipsizeMode::End).build());
        }
        b.append(&text);
        if let Some((key, r, e)) = STARI.iter().find(|(k, _, _)| !k.is_empty() && *k == p.stare) {
            let l = gtk::Label::builder().label(if ro() { *r } else { *e }).valign(gtk::Align::Center).build();
            l.add_css_class("ratres-state");
            l.add_css_class(&format!("stare-{key}"));
            b.append(&l);
        }
        if p.cantitate > 1 {
            b.append(&gtk::Label::builder().label(format!("× {}", p.cantitate)).valign(gtk::Align::Center).css_classes(["ratres-qty"]).build());
        }
        let row = gtk::ListBoxRow::builder().child(&b).build();
        row.set_widget_name(&p.id.to_string());
        row
    }

    fn current(&self) -> Option<Product> {
        self.selected.get().and_then(|id| self.manager.borrow().find_by_id(id).cloned())
    }

    fn show_detail(&self) {
        let Some(p) = self.current() else {
            self.detail_stack.set_visible_child_name("empty");
            return;
        };
        self.busy.set(true);
        self.d_name.set_text(&p.produs);
        self.d_category.set_text(&p.categorie);
        self.d_sub.set_text(&p.subcategorie);
        self.d_location.set_text(&p.cutie);
        self.d_quantity.set_value(p.cantitate.max(1) as f64);
        self.d_state.set_selected(STARI.iter().position(|(k, _, _)| *k == p.stare).unwrap_or(0) as u32);
        self.d_tags.set_text(&p.tag_uri.join(", "));
        self.d_notes.buffer().set_text(&p.note);
        self.show_picture(&p.cale_imagine);
        self.detail_stack.set_visible_child_name("item");
        self.busy.set(false);
    }

    fn show_picture(&self, path: &Option<String>) {
        match path {
            Some(path) if self.base.join(path).exists() => {
                self.d_picture.set_filename(Some(self.base.join(path)));
                self.d_picture_stack.set_visible_child_name("picture");
                self.d_remove_picture.set_visible(true);
            }
            _ => {
                self.d_picture.set_filename(None::<&Path>);
                self.d_picture_stack.set_visible_child_name("empty");
                self.d_remove_picture.set_visible(false);
            }
        }
    }

    fn schedule_save(self: &Rc<Self>) {
        if self.busy.get() || self.selected.get().is_none() {
            return;
        }
        if let Some(id) = self.save_timer.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(std::time::Duration::from_millis(450), move || {
            if let Some(ui) = weak.upgrade() {
                ui.save_timer.borrow_mut().take();
                ui.save_detail();
            }
        });
        *self.save_timer.borrow_mut() = Some(id);
    }

    /// Ce așteaptă să fie salvat se salvează acum (la schimbarea rândului, la închidere).
    fn flush_save(&self) {
        if let Some(id) = self.save_timer.borrow_mut().take() {
            id.remove();
            self.save_detail();
        }
    }

    fn save_detail(&self) {
        let Some(old) = self.current() else { return };
        let b = self.d_notes.buffer();
        let tags: Vec<String> = self.d_tags.text().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let new = Product {
            id: old.id,
            produs: self.d_name.text().trim().to_string(),
            cutie: self.d_location.text().trim().to_string(),
            tag_uri: tags,
            cale_imagine: old.cale_imagine.clone(),
            categorie: self.d_category.text().trim().to_string(),
            subcategorie: subcategories(&self.d_sub.text()).join(", "),
            cantitate: self.d_quantity.value().round().max(1.0) as u32,
            stare: STARI.get(self.d_state.selected() as usize).map(|s| s.0.to_string()).unwrap_or_default(),
            note: b.text(&b.start_iter(), &b.end_iter(), false).trim_end().to_string(),
        };
        if new == old {
            return;
        }
        self.manager.borrow_mut().update(old.id, new);
        self.refresh_sidebar();
        self.refresh_list();
    }

    fn new_item(self: &Rc<Self>) {
        self.flush_save();
        let (c, s) = match &*self.filter.borrow() {
            Filter::Category(c) => (c.clone(), String::new()),
            Filter::Sub(c, s) => (c.clone(), s.clone()),
            _ => (String::new(), String::new()),
        };
        let mut p = Product::new_in(&c, &s);
        if let Filter::Location(l) = &*self.filter.borrow() {
            p.cutie = l.clone();
        }
        self.manager.borrow_mut().add(p);
        let id = self.manager.borrow().products().iter().map(|p| p.id).max();
        self.busy.set(true);
        self.search.set_text("");
        self.busy.set(false);
        self.selected.set(id);
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
        self.d_name.grab_focus();
    }

    fn delete_selected(self: &Rc<Self>) {
        self.flush_save();
        let Some(p) = self.current() else {
            self.toast(t("Alege întâi lucrul pe care vrei să-l ștergi.", "First pick the item you want to delete."));
            return;
        };
        // rândul de dedesubt (sau de deasupra) devine cel ales
        let next = self.list.selected_row().and_then(|r| self.list.row_at_index(r.index() + 1).or_else(|| if r.index() > 0 { self.list.row_at_index(r.index() - 1) } else { None }));
        let next_id = next.and_then(|r| r.widget_name().parse::<u64>().ok());
        self.manager.borrow_mut().remove(p.id);
        let name = if p.produs.trim().is_empty() { t("Lucrul fără nume", "The unnamed item").to_string() } else { quote(p.produs.trim()) };
        *self.last_deleted.borrow_mut() = Some(p);
        self.selected.set(next_id);
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
        if let Some(r) = self.list.selected_row() {
            r.grab_focus();
        }
        let toast = adw::Toast::builder()
            .title(format!("{name} {}", t("a fost șters.", "was deleted.")))
            .button_label(t("Anulează", "Undo"))
            .action_name("win.undo")
            .timeout(8)
            .build();
        self.toasts.add_toast(toast);
    }

    fn undo(self: &Rc<Self>) {
        let Some(p) = self.last_deleted.borrow_mut().take() else {
            self.toast(t("Nu e niciun lucru șters de adus înapoi.", "There is no deleted item to bring back."));
            return;
        };
        let id = p.id;
        self.manager.borrow_mut().restore(p);
        self.selected.set(Some(id));
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
        if let Some(r) = self.list.selected_row() {
            r.grab_focus();
        }
    }

    fn jump_to_category(&self, n: usize) {
        let filters = self.sidebar_filters.borrow().clone();
        let mut k = 0;
        for (i, f) in filters.iter().enumerate() {
            if let Some(Filter::Category(_)) = f {
                k += 1;
                if k == n {
                    if let Some(row) = self.sidebar.row_at_index(i as i32) {
                        self.sidebar.select_row(Some(&row));
                        row.grab_focus();
                    }
                    return;
                }
            }
        }
    }

    fn choose_picture(self: &Rc<Self>) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(t("Poze", "Pictures")));
        filter.add_mime_type("image/*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder().title(t("Alege o poză", "Choose a picture")).filters(&filters).modal(true).build();
        let weak = Rc::downgrade(self);
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let (Some(ui), Ok(file)) = (weak.upgrade(), res)
                && let Some(p) = file.path()
            {
                ui.set_picture(Some(p));
            }
        });
    }

    fn set_picture(&self, source: Option<PathBuf>) {
        self.flush_save();
        let Some(mut p) = self.current() else { return };
        let old = p.cale_imagine.clone();
        p.cale_imagine = match source {
            Some(src) => match copy_image_to_app_folder(&src, &self.base.join("images")) {
                Ok(rel) => Some(rel),
                Err(_) => {
                    self.toasts.add_toast(adw::Toast::new(t("Poza nu a putut fi copiată.", "The picture could not be copied.")));
                    return;
                }
            },
            None => None,
        };
        let new = p.cale_imagine.clone();
        let id = p.id;
        self.manager.borrow_mut().update(id, p);
        let products: Vec<Product> = self.manager.borrow().products().to_vec();
        delete_orphaned_image(&products, &old, &new, &self.base);
        self.show_picture(&new);
        self.refresh_list();
    }

    fn toast(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::new(text));
    }

    /// Tipărește ce se vede acum în listă, grupat pe locații.
    fn print(self: &Rc<Self>) {
        self.flush_save();
        let items = self.visible_items();
        if items.is_empty() {
            self.toast(t("Nu e nimic de tipărit: lista e goală.", "There is nothing to print: the list is empty."));
            return;
        }
        super::tiparire::print(&self.window, self.list_title.text().to_string(), items, None);
    }

    /// Exportă toată lista: arhiva cu pozele sau tabelul CSV.
    fn export(self: &Rc<Self>, kind: Export) {
        self.flush_save();
        if self.manager.borrow().products().is_empty() {
            self.toast(t("Lista e goală, nu e nimic de exportat.", "The list is empty, there is nothing to export."));
            return;
        }
        let date = glib::DateTime::now_local().ok().and_then(|d| d.format("%Y-%m-%d").ok()).map(|s| s.to_string()).unwrap_or_default();
        let (ext, title) = match kind {
            Export::Archive => ("zip", t("Exportă lista, cu pozele", "Export the list, with pictures")),
            Export::Csv => ("csv", t("Exportă ca tabel", "Export as a spreadsheet")),
            Export::Json => ("json", t("Exportă ca listă JSON", "Export as a JSON list")),
        };
        let name = format!("ratres-{date}.{ext}");
        let dialog = gtk::FileDialog::builder()
            .title(title)
            .initial_name(name)
            .modal(true)
            .build();
        let weak = Rc::downgrade(self);
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let (Some(ui), Ok(file)) = (weak.upgrade(), res) else { return };
            let Some(path) = file.path() else { return };
            let mut products = ui.manager.borrow().products().to_vec();
            let n = products.len();
            let ok = match kind {
                Export::Csv => {
                    products.sort_by_key(|p| (fold(&p.cutie), fold(&p.categorie), fold(&p.subcategorie), fold(&p.produs)));
                    std::fs::write(&path, crate::arhiva::csv(&products, ro())).is_ok()
                }
                Export::Json => crate::arhiva::json(&products).is_ok_and(|j| std::fs::write(&path, j).is_ok()),
                Export::Archive => crate::arhiva::export_archive(&ui.base, &products, &ui.descriptions.borrow().all(), &path).is_ok(),
            };
            let file_name = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            if ok {
                ui.toast(&if ro() { format!("Gata: {} în {}.", count_text(n), quote(&file_name)) } else { format!("Done: {} in {}.", count_text(n), quote(&file_name)) });
            } else {
                ui.toast(t("Exportul n-a reușit: fișierul nu a putut fi scris.", "The export failed: the file could not be written."));
            }
        });
    }

    /// Importă o arhivă Ratres, un products.json (de exemplu din RootStock) sau un tabel CSV.
    fn import(self: &Rc<Self>) {
        self.flush_save();
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(t("Liste (.zip, .json, .csv)", "Lists (.zip, .json, .csv)")));
        filter.add_suffix("zip");
        filter.add_suffix("json");
        filter.add_suffix("csv");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder().title(t("Importă o listă", "Import a list")).filters(&filters).modal(true).build();
        let weak = Rc::downgrade(self);
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let (Some(ui), Ok(file)) = (weak.upgrade(), res) else { return };
            let Some(path) = file.path() else { return };
            ui.import_from(&path);
        });
    }

    fn import_from(self: &Rc<Self>, path: &Path) {
        use crate::arhiva::ImportError;
        let items = match crate::arhiva::import(path, &self.base.join("images")) {
            Ok(items) => items,
            Err(e) => {
                self.toast(match e {
                    ImportError::Compressed => t(
                        "Arhiva a fost refăcută de alt program, cu compresie. Importă arhiva făcută de Ratres sau fișierul products.json din ea.",
                        "The archive was remade by another program, with compression. Import the archive made by Ratres, or the products.json inside it.",
                    ),
                    ImportError::NoList => t("În arhivă nu e nicio listă Ratres (products.json).", "There is no Ratres list (products.json) in the archive."),
                    ImportError::NotAnArchive => t(
                        "Fișierul nu e o listă Ratres: alege o arhivă .zip făcută de Ratres, un products.json sau un tabel .csv.",
                        "This file is not a Ratres list: choose a .zip archive made by Ratres, a products.json or a .csv spreadsheet.",
                    ),
                    ImportError::Io => t("Fișierul nu a putut fi citit.", "The file could not be read."),
                    ImportError::CsvNoName => t(
                        "Tabelul n-are coloana „Nume”. Primul rând trebuie să aibă numele coloanelor; detalii în documentație.",
                        "The spreadsheet has no \"Name\" column. The first row must have the column names; details in the docs.",
                    ),
                });
                return;
            }
        };
        if items.is_empty() {
            self.toast(t("Lista din fișier e goală.", "The list in the file is empty."));
            return;
        }
        *self.incoming_descriptions.borrow_mut() = crate::arhiva::import_descriptions(path);
        if self.manager.borrow().products().is_empty() {
            self.finish_import(items, false);
            return;
        }
        let have = self.manager.borrow().products().len();
        let (heading, body) = if ro() {
            (
                format!("Imporți {}?", count_text(items.len())),
                format!("Le poți adăuga la lista ta, care are acum {}, sau poți pune lista din fișier în locul ei. Oricum ai alege, poți anula imediat după.", count_text(have)),
            )
        } else {
            (
                format!("Import {}?", count_text(items.len())),
                format!("You can add them to your list, which now has {}, or put the list from the file in its place. Either way, you can undo right after.", count_text(have)),
            )
        };
        let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
        dialog.add_responses(&[("cancel", t("Renunță", "Cancel")), ("replace", t("Înlocuiește lista", "Replace the list")), ("add", t("Adaugă", "Add"))]);
        dialog.set_response_appearance("replace", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("add"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        let items = RefCell::new(Some(items));
        dialog.connect_response(None, move |_, response| {
            let Some(ui) = weak.upgrade() else { return };
            let Some(items) = items.borrow_mut().take() else { return };
            match response {
                "add" => ui.finish_import(items, false),
                "replace" => ui.finish_import(items, true),
                _ => ui.drop_pictures(&items.iter().filter_map(|p| p.cale_imagine.clone()).collect::<Vec<_>>()),
            }
        });
        dialog.present(Some(&self.window));
    }

    fn finish_import(self: &Rc<Self>, items: Vec<Product>, replace: bool) {
        let n = items.len();
        let pictures: Vec<String> = items.iter().filter_map(|p| p.cale_imagine.clone()).collect();
        let before = self.manager.borrow().products().to_vec();
        *self.before_import.borrow_mut() = Some((before, pictures));
        *self.before_descriptions.borrow_mut() = Some(self.descriptions.borrow().all());
        let incoming = std::mem::take(&mut *self.incoming_descriptions.borrow_mut());
        self.descriptions.borrow_mut().add_missing(incoming);
        if replace {
            self.manager.borrow_mut().replace_all(items);
        } else {
            self.manager.borrow_mut().add_many(items);
        }
        *self.filter.borrow_mut() = Filter::All;
        self.selected.set(None);
        if !self.search.text().is_empty() {
            self.search.set_text("");
        }
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
        let text = match (replace, ro()) {
            (false, true) => format!("Am adăugat {}.", count_text(n)),
            (false, false) => format!("Added {}.", count_text(n)),
            (true, true) => format!("Lista are acum {} din fișier.", count_text(n)),
            (true, false) => format!("The list now has {} from the file.", count_text(n)),
        };
        let toast = adw::Toast::builder().title(text).button_label(t("Anulează", "Undo")).action_name("win.undo-import").timeout(10).build();
        self.toasts.add_toast(toast);
    }

    fn undo_import(self: &Rc<Self>) {
        let Some((before, pictures)) = self.before_import.borrow_mut().take() else { return };
        self.manager.borrow_mut().replace_all(before);
        if let Some(d) = self.before_descriptions.borrow_mut().take() {
            self.descriptions.borrow_mut().replace_all(d);
        }
        self.drop_pictures(&pictures);
        self.selected.set(None);
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
    }

    /// Șterge pozele aduse de un import la care s-a renunțat, dacă nu le mai folosește niciun lucru.
    fn drop_pictures(&self, pictures: &[String]) {
        let products = self.manager.borrow().products().to_vec();
        for pic in pictures {
            delete_orphaned_image(&products, &Some(pic.clone()), &None, &self.base);
        }
    }

    /// Locația aleasă în stânga, dacă e una.
    fn chosen_location(&self) -> Option<String> {
        match &*self.filter.borrow() {
            Filter::Location(l) if self.search.text().trim().is_empty() => Some(l.clone()),
            _ => None,
        }
    }

    /// Comenzile rămân mereu active: când n-au pe ce lucra, spun ce trebuie făcut întâi, în loc să pară stricate.
    fn update_location_actions(&self) {}

    /// Ține minte lista de dinainte de o schimbare mare (import, unire, categorii), ca Anulează s-o aducă înapoi.
    fn remember_before(&self) {
        let before = self.manager.borrow().products().to_vec();
        *self.before_import.borrow_mut() = Some((before, Vec::new()));
        *self.before_descriptions.borrow_mut() = Some(self.descriptions.borrow().all());
    }

    fn toast_with_undo(&self, text: &str) {
        let toast = adw::Toast::builder().title(text).button_label(t("Anulează", "Undo")).action_name("win.undo-import").timeout(10).build();
        self.toasts.add_toast(toast);
    }

    fn after_big_change(&self) {
        self.selected.set(None);
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
    }

    /// Meniul unei intrări din stânga: categorie, subcategorie sau locație. Întoarce false pentru celelalte rânduri.
    fn location_menu(self: &Rc<Self>, row: &gtk::ListBoxRow, at: Option<(f64, f64)>) -> bool {
        let filter = self.sidebar_filters.borrow().get(row.index() as usize).cloned().flatten();
        let model = gio::Menu::new();
        match filter {
            Some(Filter::Location(_)) => {
                model.append(Some(t("Numele și descrierea…", "Name and description…")), Some("win.edit-location"));
                model.append(Some(t("Tipărește eticheta…", "Print its label…")), Some("win.print-this-label"));
            }
            Some(Filter::Category(_)) => {
                model.append(Some(t("Redenumește categoria…", "Rename the category…")), Some("win.edit-location"));
                model.append(Some(t("Tipărește eticheta categoriei…", "Print the category's label…")), Some("win.print-this-label"));
            }
            Some(Filter::Sub(..)) => {
                model.append(Some(t("Redenumește subcategoria…", "Rename the subcategory…")), Some("win.edit-location"));
                model.append(Some(t("Tipărește eticheta categoriei…", "Print the category's label…")), Some("win.print-this-label"));
            }
            _ => return false,
        }
        if !self.search.text().is_empty() {
            self.search.set_text("");
        }
        self.sidebar.select_row(Some(row));
        let pop = gtk::PopoverMenu::from_model(Some(&model));
        pop.set_has_arrow(false);
        // pornește de la mouse spre dreapta, ca să nu iasă din fereastră pe partea stângă
        pop.set_halign(gtk::Align::Start);
        pop.set_position(gtk::PositionType::Bottom);
        match at {
            Some((x, y)) => {
                pop.set_parent(&self.sidebar);
                pop.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            }
            None => pop.set_parent(row),
        }
        pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });
        pop.popup();
        true
    }

    /// Redenumește categoria sau subcategoria aleasă în stânga. Numele uneia care există deja le unește.
    fn edit_category(self: &Rc<Self>) {
        self.flush_save();
        let (category, sub) = match self.filter.borrow().clone() {
            Filter::Category(c) => (c, None),
            Filter::Sub(c, s) => (c, Some(s)),
            _ => return,
        };
        let old = sub.clone().unwrap_or_else(|| category.clone());
        let name = adw::EntryRow::builder().title(t("Nume", "Name")).text(old.as_str()).activates_default(true).build();
        let fields = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        fields.append(&name);
        let (heading, body) = match (&sub, ro()) {
            (None, true) => ("Redenumești categoria?".to_string(), format!("Toate lucrurile din {} trec la noul nume. Dacă scrii numele unei categorii care există deja, cele două se unesc, cu tot cu subcategoriile lor.", quote(&old))),
            (None, false) => ("Rename the category?".to_string(), format!("Every item in {} moves to the new name. If you type the name of a category that already exists, the two are merged, with their subcategories.", quote(&old))),
            (Some(_), true) => ("Redenumești subcategoria?".to_string(), format!("Toate lucrurile din {} › {} trec la noul nume. Dacă scrii numele unei subcategorii care există deja în {}, cele două se unesc.", category, old, quote(&category))),
            (Some(_), false) => ("Rename the subcategory?".to_string(), format!("Every item in {} › {} moves to the new name. If you type the name of a subcategory that already exists in {}, the two are merged.", category, old, quote(&category))),
        };
        let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
        dialog.set_extra_child(Some(&fields));
        dialog.add_responses(&[("cancel", t("Renunță", "Cancel")), ("save", t("Redenumește", "Rename"))]);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        let n = name.clone();
        dialog.connect_response(Some("save"), move |_, _| {
            let Some(ui) = weak.upgrade() else { return };
            let new = n.text().trim().to_string();
            if new.is_empty() || new == old.trim() {
                return;
            }
            // dacă numele există deja (altfel scris), se păstrează scrierea lui
            let cats = ui.categories();
            let existing: Vec<String> = match &sub {
                None => cats.iter().map(|(c, _, _)| c.clone()).collect(),
                Some(_) => cats.iter().find(|(c, _, _)| fold(c) == fold(&category)).map(|(_, subs, _)| subs.iter().map(|(s, _)| s.clone()).collect()).unwrap_or_default(),
            };
            let target = existing.iter().find(|e| fold(e) == fold(&new) && fold(e) != fold(&old)).cloned().unwrap_or(new);
            let merged = existing.iter().any(|e| *e == target);
            ui.remember_before();
            let moved = match &sub {
                None => {
                    let k = ui.manager.borrow_mut().rename_category(&old, &target);
                    *ui.filter.borrow_mut() = Filter::Category(target.clone());
                    k
                }
                Some(_) => {
                    let k = ui.manager.borrow_mut().rename_subcategory(&category, &old, &target);
                    *ui.filter.borrow_mut() = Filter::Sub(category.clone(), target.clone());
                    k
                }
            };
            ui.after_big_change();
            ui.toast_with_undo(&match (merged, ro()) {
                (true, true) => format!("Am unit {} cu {}: {}.", quote(&old), quote(&target), moved_text(moved)),
                (true, false) => format!("Merged {} into {}: {} moved.", quote(&old), quote(&target), count_text(moved)),
                (false, true) => format!("Se numește acum {}.", quote(&target)),
                (false, false) => format!("It is now called {}.", quote(&target)),
            });
        });
        dialog.present(Some(&self.window));
        name.grab_focus();
    }

    /// Numele și descrierea locației alese. Un nume nou o redenumește; numele unei locații existente le unește.
    /// Descrierea apare pe etichetă și în codul QR, deasupra rezumatului.
    fn edit_location(self: &Rc<Self>) {
        self.flush_save();
        let Some(old) = self.chosen_location() else {
            self.toast(t(
                "Alege întâi în stânga o categorie, o subcategorie sau o locație, apoi deschide din nou comanda (sau dă clic dreapta pe ea).",
                "First pick a category, subcategory or location on the left, then open the command again (or right-click it).",
            ));
            return;
        };
        let old_description = self.descriptions.borrow().get(&old).unwrap_or_default().to_string();
        let name = adw::EntryRow::builder().title(t("Nume", "Name")).text(old.as_str()).activates_default(true).build();
        let description = adw::EntryRow::builder()
            .title(t("Descriere (pe etichetă, opțională)", "Description (on the label, optional)"))
            .text(old_description.as_str())
            .activates_default(true)
            .build();
        let fields = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        fields.append(&name);
        fields.append(&description);
        let body = t(
            "Un nume nou mută toate lucrurile din locație la el; numele unei locații care există deja le unește. Descrierea, de exemplu „piese de laptop vechi”, apare pe etichetă deasupra rezumatului.",
            "A new name moves every item in the location to it; the name of a location that already exists merges the two. The description, for example \"old laptop parts\", shows on the label above the summary.",
        );
        let dialog = adw::AlertDialog::new(Some(&old), Some(body));
        dialog.set_extra_child(Some(&fields));
        dialog.add_responses(&[("cancel", t("Renunță", "Cancel")), ("save", t("Salvează", "Save"))]);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        let (n, d) = (name.clone(), description.clone());
        dialog.connect_response(Some("save"), move |_, _| {
            let Some(ui) = weak.upgrade() else { return };
            let new = n.text().trim().to_string();
            let text = d.text().trim().to_string();
            let renamed = !new.is_empty() && new != old.trim();
            if !renamed && text == old_description {
                return;
            }
            ui.remember_before();
            let mut target = old.clone();
            let mut message = None;
            if renamed {
                // dacă locația există deja, păstrează scrierea ei
                target = ui.locations().into_iter().map(|(l, _)| l).find(|l| fold(l) == fold(&new) && fold(l) != fold(&old)).unwrap_or(new);
                let merged = ui.locations().iter().any(|(l, _)| *l == target);
                let moved = ui.manager.borrow_mut().rename_location(&old, &target);
                ui.descriptions.borrow_mut().rename(&old, &target);
                *ui.filter.borrow_mut() = Filter::Location(target.clone());
                message = Some(match (merged, ro()) {
                    (true, true) => format!("Am unit {} cu {}: {}.", quote(&old), quote(&target), moved_text(moved)),
                    (true, false) => format!("Merged {} into {}: {} moved.", quote(&old), quote(&target), count_text(moved)),
                    (false, true) => format!("Locația se numește acum {}.", quote(&target)),
                    (false, false) => format!("The location is now called {}.", quote(&target)),
                });
            }
            if text != old_description {
                ui.descriptions.borrow_mut().set(&target, &text);
            }
            ui.after_big_change();
            ui.toast_with_undo(&message.unwrap_or_else(|| t("Descrierea locației e salvată.", "The location's description is saved.").to_string()));
        });
        dialog.present(Some(&self.window));
        name.grab_focus();
    }

    /// Etichetele pentru locațiile date: nume, descriere, rezumat.
    fn labels(&self, products: &[Product], names: Vec<String>) -> Vec<super::tiparire::Label> {
        let d = self.descriptions.borrow();
        names
            .into_iter()
            .map(|l| (l.clone(), crate::ordine::categories_in(products, &l), d.get(&l).unwrap_or_default().to_string(), crate::ordine::location_summary(products, &l)))
            .collect()
    }

    /// Etichetele pe categorii: numele categoriei mare, iar în cod și în clar subcategoriile cu bucățile lor
    /// (lucrurile fără subcategorie, cu numele lor).
    fn category_labels(&self, products: &[Product], names: Vec<String>) -> Vec<super::tiparire::Label> {
        names.into_iter().map(|c| (c.clone(), crate::ordine::locations_in(products, &c), String::new(), crate::ordine::category_summary(products, &c))).collect()
    }

    /// Eticheta intrării alese în stânga (din meniul de clic dreapta): locația, sau categoria (și pentru o subcategorie).
    fn print_this_label(self: &Rc<Self>) {
        self.flush_save();
        let products = self.manager.borrow().products().to_vec();
        let labels = match self.filter.borrow().clone() {
            Filter::Location(l) => self.labels(&products, vec![l]),
            Filter::Category(c) | Filter::Sub(c, _) => self.category_labels(&products, vec![c]),
            _ => return,
        };
        super::tiparire::print_labels(&self.window, labels, None);
    }

    /// Etichetele: întâi alegi pe locații sau pe categorii. Ce e ales în stânga (o locație, o categorie sau o
    /// subcategorie) dă o singură etichetă; altfel câte una pentru fiecare locație sau categorie.
    fn print_labels(self: &Rc<Self>) {
        self.flush_save();
        let has_locations = !self.locations().is_empty();
        let has_categories = !self.categories().is_empty();
        if !has_locations && !has_categories {
            self.toast(t(
                "Nu ai încă nicio locație și nicio categorie: scrie unde sunt lucrurile sau din ce categorie fac parte, apoi tipărești etichetele.",
                "You have no locations or categories yet: fill in where your items are or which category they belong to, then print the labels.",
            ));
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some(t("Ce etichete tipărești?", "Which labels do you print?")),
            Some(t(
                "Pe locații: câte o etichetă pentru fiecare cutie sau loc, cu ce e în el. Pe categorii: câte o etichetă pentru fiecare categorie, cu subcategoriile ei. Dacă ai ales ceva în stânga, se tipărește doar eticheta aceea.",
                "By location: one label for each box or place, with what is in it. By category: one label for each category, with its subcategories. If you picked something on the left, only that label is printed.",
            )),
        );
        dialog.add_response("cancel", t("Renunță", "Cancel"));
        dialog.add_response("locations", t("Pe locații", "By location"));
        dialog.add_response("categories", t("Pe categorii", "By category"));
        dialog.set_response_enabled("locations", has_locations);
        dialog.set_response_enabled("categories", has_categories);
        let chosen_category = matches!(&*self.filter.borrow(), Filter::Category(_) | Filter::Sub(..));
        let default = if (chosen_category || !has_locations) && has_categories { "categories" } else { "locations" };
        dialog.set_response_appearance(default, adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some(default));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, response| {
            let Some(ui) = weak.upgrade() else { return };
            let products = ui.manager.borrow().products().to_vec();
            let labels = match response {
                "locations" => {
                    let names = match ui.chosen_location() {
                        Some(l) => vec![l],
                        None => ui.locations().into_iter().map(|(l, _)| l).collect(),
                    };
                    ui.labels(&products, names)
                }
                "categories" => {
                    let names = match &*ui.filter.borrow() {
                        Filter::Category(c) | Filter::Sub(c, _) => vec![c.clone()],
                        _ => ui.categories().into_iter().map(|(c, _, _)| c).collect(),
                    };
                    ui.category_labels(&products, names)
                }
                _ => return,
            };
            super::tiparire::print_labels(&ui.window, labels, None);
        });
        dialog.present(Some(&self.window));
    }

    /// Fereastra „Pune ordine în listă”: locațiile care par aceleași și categoriile sugerate.
    fn show_tidy(self: &Rc<Self>) {
        self.flush_save();
        let dialog = adw::Dialog::builder().title(t("Pune ordine în listă", "Tidy up the list")).content_width(620).content_height(640).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        view.set_content(Some(&holder));
        dialog.set_child(Some(&view));
        self.fill_tidy(&holder);
        dialog.present(Some(&self.window));
    }

    fn fill_tidy(self: &Rc<Self>, holder: &gtk::Box) {
        while let Some(c) = holder.first_child() {
            holder.remove(&c);
        }
        let products = self.manager.borrow().products().to_vec();
        let merges = crate::ordine::similar_locations(&products);
        let suggestions = crate::ordine::category_suggestions(&products);
        let misplaced = crate::ordine::categories_that_are_locations(&products);
        if merges.is_empty() && suggestions.is_empty() && misplaced.is_empty() {
            let page = adw::StatusPage::builder()
                .icon_name("emblem-ok-symbolic")
                .title(t("Totul e în ordine", "Everything is in order"))
                .description(t(
                    "Nicio locație nu pare o greșeală de tastare și niciun lucru fără categorie nu are o categorie clară de propus.",
                    "No location looks like a typo, and no item without a category has a clear category to suggest.",
                ))
                .vexpand(true)
                .build();
            holder.append(&page);
            return;
        }
        let page = adw::PreferencesPage::new();
        page.set_vexpand(true);
        holder.append(&page);
        let button = |label: &str| {
            let b = gtk::Button::builder().label(label).valign(gtk::Align::Center).build();
            b.add_css_class("flat");
            b
        };
        if !merges.is_empty() {
            let group = adw::PreferencesGroup::builder()
                .title(t("Locații care par aceleași", "Locations that look the same"))
                .description(t(
                    "O greșeală de tastare face o locație nouă. Unește-le, ca lucrurile să stea la un loc.",
                    "A typo makes a new location. Merge them, so the items are together.",
                ))
                .build();
            for m in merges {
                let subtitle = if ro() {
                    let what = if m.from_count == 1 { format!("Lucrul din {} trece", quote(&m.from)) } else { format!("Cele {} din {} trec", count_text(m.from_count), quote(&m.from)) };
                    format!("{what} în {}, care are {}.", quote(&m.into), count_text(m.into_count))
                } else {
                    let verb = if m.from_count == 1 { "moves" } else { "move" };
                    format!("{} in {} {verb} to {}, which has {}.", count_text(m.from_count), quote(&m.from), quote(&m.into), count_text(m.into_count))
                };
                let title = format!("{} → {}", m.from, m.into);
                let row = adw::ActionRow::builder().title(glib::markup_escape_text(&title).to_string()).subtitle(glib::markup_escape_text(&subtitle).to_string()).build();
                let b = button(t("Unește", "Merge"));
                let weak = Rc::downgrade(self);
                let h = holder.clone();
                b.connect_clicked(move |_| {
                    let Some(ui) = weak.upgrade() else { return };
                    ui.remember_before();
                    let n = ui.manager.borrow_mut().rename_location(&m.from, &m.into);
                    ui.descriptions.borrow_mut().rename(&m.from, &m.into);
                    ui.after_big_change();
                    ui.toast_with_undo(&if ro() { format!("Am unit {} cu {}: {}.", quote(&m.from), quote(&m.into), moved_text(n)) } else { format!("Merged {} into {}: {} moved.", quote(&m.from), quote(&m.into), count_text(n)) });
                    ui.fill_tidy(&h);
                });
                row.add_suffix(&b);
                group.add(&row);
            }
            page.add(&group);
        }
        if !misplaced.is_empty() {
            let all = button(t("Mută-le pe toate", "Move them all"));
            let group = adw::PreferencesGroup::builder()
                .title(t("Locații scrise la categorie", "Locations written as categories"))
                .description(t(
                    "Aceste lucruri au la „Categorie” numele unei locații. Cu Mută, numele trece la „Locație” (dacă lucrul n-are deja una) și categoria rămâne liberă.",
                    "These items have the name of a location as their category. Move puts the name under Location (if the item has none yet) and clears the category.",
                ))
                .header_suffix(&all)
                .build();
            let weak = Rc::downgrade(self);
            let h = holder.clone();
            let every = misplaced.clone();
            all.connect_clicked(move |_| {
                let Some(ui) = weak.upgrade() else { return };
                ui.remember_before();
                for m in &every {
                    ui.manager.borrow_mut().category_to_location(m.id);
                }
                ui.after_big_change();
                ui.toast_with_undo(&if ro() { format!("Am mutat categoria la locație pentru {}.", count_text(every.len())) } else { format!("Moved the category to the location for {}.", count_text(every.len())) });
                ui.fill_tidy(&h);
            });
            for m in misplaced {
                let subtitle = match (m.location.is_empty(), fold(&m.location) == fold(&m.category), ro()) {
                    (true, _, true) => format!("Categoria {} devine locația lui.", quote(&m.category)),
                    (true, _, false) => format!("The category {} becomes its location.", quote(&m.category)),
                    (false, true, true) => format!("Locația e deja {}; categoria se golește.", quote(&m.location)),
                    (false, true, false) => format!("The location is already {}; the category is cleared.", quote(&m.location)),
                    (false, false, true) => format!("Categoria {} se golește; locația rămâne {}.", quote(&m.category), quote(&m.location)),
                    (false, false, false) => format!("The category {} is cleared; the location stays {}.", quote(&m.category), quote(&m.location)),
                };
                let row = adw::ActionRow::builder().title(glib::markup_escape_text(&m.name).to_string()).subtitle(glib::markup_escape_text(&subtitle).to_string()).build();
                let b = button(t("Mută", "Move"));
                let weak = Rc::downgrade(self);
                let h = holder.clone();
                b.connect_clicked(move |_| {
                    let Some(ui) = weak.upgrade() else { return };
                    ui.remember_before();
                    ui.manager.borrow_mut().category_to_location(m.id);
                    ui.after_big_change();
                    ui.toast_with_undo(&if ro() { format!("{}: categoria a trecut la locație.", m.name) } else { format!("{}: the category moved to the location.", m.name) });
                    ui.fill_tidy(&h);
                });
                row.add_suffix(&b);
                group.add(&row);
            }
            page.add(&group);
        }
        if !suggestions.is_empty() {
            let all = button(t("Pune-le pe toate", "Apply all"));
            let group = adw::PreferencesGroup::builder()
                .title(t("Categorii sugerate", "Suggested categories"))
                .description(t(
                    "Pentru lucrurile fără categorie, după cele care au deja una. Le poți schimba oricând pe fișa lucrului.",
                    "For items without a category, based on the ones that already have one. You can change them any time on the item's card.",
                ))
                .header_suffix(&all)
                .build();
            let weak = Rc::downgrade(self);
            let h = holder.clone();
            let every = suggestions.clone();
            all.connect_clicked(move |_| {
                let Some(ui) = weak.upgrade() else { return };
                ui.remember_before();
                for s in &every {
                    ui.manager.borrow_mut().set_category(s.id, &s.category, &s.sub);
                }
                ui.after_big_change();
                ui.toast_with_undo(&if ro() { format!("Am pus categoria la {}.", count_text(every.len())) } else { format!("Set the category of {}.", count_text(every.len())) });
                ui.fill_tidy(&h);
            });
            for sg in suggestions {
                let cat = if sg.sub.is_empty() { sg.category.clone() } else { format!("{} › {}", sg.category, sg.sub) };
                let row = adw::ActionRow::builder().title(glib::markup_escape_text(&sg.name).to_string()).subtitle(glib::markup_escape_text(&cat).to_string()).build();
                let b = button(t("Pune", "Apply"));
                let weak = Rc::downgrade(self);
                let h = holder.clone();
                b.connect_clicked(move |_| {
                    let Some(ui) = weak.upgrade() else { return };
                    ui.remember_before();
                    ui.manager.borrow_mut().set_category(sg.id, &sg.category, &sg.sub);
                    ui.after_big_change();
                    ui.toast_with_undo(&if ro() { format!("{}: {}.", sg.name, cat) } else { format!("{}: {}.", sg.name, cat) });
                    ui.fill_tidy(&h);
                });
                row.add_suffix(&b);
                group.add(&row);
            }
            page.add(&group);
        }
    }

    fn show_shortcuts(&self) {
        let dialog = adw::ShortcutsDialog::new();
        let groups: [(&str, &[(&str, &str)]); 4] = [
            (
                t("Lucrurile", "Items"),
                &[
                    (t("Lucru nou", "New item"), "<Control>n"),
                    (t("Editează lucrul ales (la Nume)", "Edit the selected item (Name)"), "F2"),
                    (t("Înapoi în listă", "Back to the list"), "Escape"),
                    (t("Prin listă", "Through the list"), "Up Down"),
                    (t("Șterge lucrul ales (din listă)", "Delete the selected item (from the list)"), "Delete"),
                    (t("Adu înapoi ultimul lucru șters", "Bring back the last deleted item"), "<Control>z"),
                ],
            ),
            (
                t("Căutarea, categoriile și locațiile", "Search, categories and locations"),
                &[
                    (t("Caută", "Search"), "<Control>f"),
                    (t("Primul rezultat", "First result"), "Return"),
                    (t("Mergi la categoria 1…9", "Go to category 1…9"), "<Control>1"),
                    (t("Redenumește categoria, subcategoria sau locația aleasă", "Rename the selected category, subcategory or location"), "<Shift>F2"),
                    (t("Meniul intrării alese în stânga", "The menu of the entry selected on the left"), "<Shift>F10"),
                    (t("Deschide categoria aleasă (subcategoriile)", "Expand the selected category (subcategories)"), "Right"),
                    (t("Strânge categoria aleasă", "Collapse the selected category"), "Left"),
                ],
            ),
            (
                t("Lista", "The list"),
                &[
                    (t("Găsește greșeli și sugerează categorii", "Find mistakes and suggest categories"), "<Control>t"),
                    (t("Tipărește lucrurile afișate acum în listă", "Print the items the list shows now"), "<Control>p"),
                    (t("Tipărește etichete cu cod QR", "Print QR code labels"), "<Control><Shift>p"),
                    (t("Importă o listă", "Import a list"), "<Control>o"),
                    (t("Exportă lista, cu pozele", "Export the list, with pictures"), "<Control>e"),
                    (t("Exportă ca tabel (CSV)", "Export as a spreadsheet (CSV)"), "<Control><Shift>e"),
                    (t("Exportă ca listă (JSON)", "Export as a list (JSON)"), "<Control><Shift>j"),
                ],
            ),
            (
                t("Fereastra", "Window"),
                &[
                    (t("Meniul", "Menu"), "F10"),
                    (t("Mărește sau micșorează fereastra", "Maximize or restore the window"), "F11"),
                    (t("Ecran complet", "Full screen"), "<Shift>F11"),
                    (t("Documentația", "Documentation"), "F1"),
                    (t("Scurtăturile de taste", "Keyboard shortcuts"), "<Control>question"),
                    (t("Închide Ratres", "Quit Ratres"), "<Control>q"),
                ],
            ),
        ];
        for (title, items) in groups {
            let section = adw::ShortcutsSection::new(Some(title));
            for (label, accel) in items {
                section.add(adw::ShortcutsItem::new(label, accel));
            }
            dialog.add(section);
        }
        dialog.present(Some(&self.window));
    }

    fn show_about(&self) {
        let about = adw::AboutDialog::builder()
            .application_name("Ratres")
            .application_icon("io.github.ThinkRoot99.Ratres")
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("ThinkRoot")
            .comments(t(
                "Evidența lucrurilor tale, hardware-ul mai întâi: ce ai și unde e. Construit de Claude AI, testat de ThinkRoot.",
                "Keep track of your things, hardware first: what you have and where it is. Built by Claude AI, tested by ThinkRoot.",
            ))
            .website("https://ratres.thinkopen.ro")
            .support_url("mailto:contact@thinkopen.ro")
            .issue_url("https://github.com/ThinkRoot99/Ratres/issues")
            .license_type(gtk::License::Gpl30)
            .build();
        about.present(Some(&self.window));
    }
}

/// „un lucru s-a mutat”, „5 lucruri s-au mutat”.
fn moved_text(n: usize) -> String {
    if ro() {
        if n == 1 { "un lucru s-a mutat".into() } else { format!("{} s-au mutat", count_text(n)) }
    } else {
        format!("{} moved", count_text(n))
    }
}

pub(crate) fn count_text(n: usize) -> String {
    if ro() {
        match n {
            0 => "niciun lucru".into(),
            1 => "un lucru".into(),
            n if n % 100 >= 20 || n % 100 == 0 => format!("{n} de lucruri"),
            n => format!("{n} lucruri"),
        }
    } else if n == 1 {
        "1 item".into()
    } else {
        format!("{n} items")
    }
}

/// Doar la dezvoltare: RATRES_ALEGE=<nr> alege al n-lea rând din listă, RATRES_CAUTA=<text> caută,
/// RATRES_CATEGORIE=<nr> alege categoria, RATRES_LOCATIE=<nume> alege locația, RATRES_PNG=<fișier> face o captură a ferestrei și închide
/// (RATRES_SCARA=2 o face de două ori mai mare), RATRES_ACTIUNE=<nume> pornește acțiunea win.<nume>.
#[cfg(debug_assertions)]
fn probe(ui: &Rc<Ui>) {
    if std::env::var_os("RATRES_TEST").is_some() {
        selftest(ui);
        return;
    }
    if let Ok(f) = std::env::var("RATRES_EXPORTA") {
        let products = ui.manager.borrow().products().to_vec();
        let _ = crate::arhiva::export_archive(&ui.base, &products, &ui.descriptions.borrow().all(), Path::new(&f));
    }
    if let Ok(f) = std::env::var("RATRES_IMPORTA") {
        ui.import_from(Path::new(&f));
    }
    if std::env::var_os("RATRES_ORDINE").is_some() {
        ui.show_tidy();
    }
    if let Ok(f) = std::env::var("RATRES_ETICHETE_CATEGORII") {
        let products = ui.manager.borrow().products().to_vec();
        let labels = ui.category_labels(&products, ui.categories().into_iter().map(|(c, _, _)| c).collect());
        super::tiparire::print_labels(&ui.window, labels, Some(PathBuf::from(f)));
        ui.window.close();
        return;
    }
    if let Ok(f) = std::env::var("RATRES_ETICHETE") {
        let products = ui.manager.borrow().products().to_vec();
        let labels = ui.labels(&products, ui.locations().into_iter().map(|(l, _)| l).collect());
        super::tiparire::print_labels(&ui.window, labels, Some(PathBuf::from(f)));
        ui.window.close();
        return;
    }
    if let Ok(f) = std::env::var("RATRES_PDF") {
        let items = ui.visible_items();
        super::tiparire::print(&ui.window, ui.list_title.text().to_string(), items, Some(PathBuf::from(f)));
        ui.window.close();
        return;
    }
    let Ok(png) = std::env::var("RATRES_PNG") else { return };
    if let Ok(n) = std::env::var("RATRES_CATEGORIE").map(|v| v.parse::<usize>().unwrap_or(1)) {
        ui.jump_to_category(n);
    }
    if let Ok(loc) = std::env::var("RATRES_LOCATIE") {
        let filters = ui.sidebar_filters.borrow().clone();
        if let Some(i) = filters.iter().position(|f| matches!(f, Some(Filter::Location(l)) if *l == loc))
            && let Some(row) = ui.sidebar.row_at_index(i as i32)
        {
            ui.sidebar.select_row(Some(&row));
        }
    }
    if let Ok(q) = std::env::var("RATRES_CAUTA") {
        ui.search.set_text(&q);
    }
    if let Ok(n) = std::env::var("RATRES_ALEGE").map(|v| v.parse::<i32>().unwrap_or(0))
        && let Some(r) = ui.list.row_at_index(n)
    {
        ui.list.select_row(Some(&r));
    }
    if std::env::var_os("RATRES_SCURTATURI").is_some() {
        ui.show_shortcuts();
    }
    if let Ok(name) = std::env::var("RATRES_ACTIUNE") {
        gtk::prelude::WidgetExt::activate_action(&ui.window, &format!("win.{name}"), None).ok();
    }
    let w = ui.window.clone();
    let wait = std::env::var("RATRES_ASTEAPTA").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1500);
    glib::timeout_add_local_once(std::time::Duration::from_millis(wait), move || {
        let (width, height) = (w.width(), w.height());
        // RATRES_SCARA=2: captura de două ori mai mare, pentru ecranele dese (site, magazinele de aplicații)
        let scale = std::env::var("RATRES_SCARA").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        let paintable = gtk::WidgetPaintable::new(Some(&w));
        let snapshot = gtk::Snapshot::new();
        snapshot.scale(scale, scale);
        paintable.snapshot(&snapshot, width as f64, height as f64);
        if let (Some(node), Some(renderer)) = (snapshot.to_node(), w.native().and_then(|n| n.renderer())) {
            let texture = renderer.render_texture(&node, None);
            let _ = texture.save_to_png(&png);
        }
        w.close();
    });
}

/// Doar la dezvoltare (RATRES_TEST=1): folosește fereastra ca un om și spune ce s-a întâmplat.
#[cfg(debug_assertions)]
fn selftest(ui: &Rc<Ui>) {
    // doar o legătură slabă, ca la clicurile adevărate: dacă starea s-ar pierde, proba o spune
    let weak = Rc::downgrade(ui);
    glib::timeout_add_local_once(std::time::Duration::from_millis(600), move || {
        let Some(ui) = weak.upgrade() else {
            eprintln!("TEST EȘUAT: starea ferestrei s-a pierdut după pornire");
            std::process::exit(1);
        };
        let n0 = ui.manager.borrow().products().len();
        eprintln!("TEST pornire: {n0} lucruri, rânduri în listă: {}", count_rows(&ui.list));
        // clic pe al doilea rând
        if let Some(r) = ui.list.row_at_index(1) {
            r.activate();
            ui.list.select_row(Some(&r));
        }
        eprintln!("TEST rând ales: {:?}, detalii vizibile: {:?}", ui.selected.get(), ui.detail_stack.visible_child_name());
        ui.d_category.set_text("Componente");
        let ui2 = ui.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
            let id = ui2.selected.get();
            let cat = id.and_then(|i| ui2.manager.borrow().find_by_id(i).map(|p| p.categorie.clone()));
            let disk = std::fs::read_to_string("products.json").unwrap_or_default().contains("\"categorie\": \"Componente\"");
            eprintln!("TEST categorie după scriere: {cat:?}, pe disc: {disk}");
            gio::prelude::ActionGroupExt::activate_action(&ui2.window, "new", None);
            ui2.d_name.set_text("Lucru de probă");
            let ui3 = ui2.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
                let n1 = ui3.manager.borrow().products().len();
                let disk = std::fs::read_to_string("products.json").unwrap_or_default().contains("Lucru de probă");
                eprintln!("TEST lucru nou: {n0} -> {n1}, numele pe disc: {disk}, ales: {:?}", ui3.selected.get());
                ui3.window.close();
            });
        });
    });
}

#[cfg(debug_assertions)]
fn count_rows(l: &gtk::ListBox) -> i32 {
    let mut n = 0;
    while l.row_at_index(n).is_some() {
        n += 1;
    }
    n
}

/// Miniatura pentru listă: poza decupată pătrat, din mijloc, la 88×88 (44 de pixeli pe ecranele dese).
/// Se citește direct la mărimea mică, deci și pozele mari de pe telefon se încarcă repede.
fn thumbnail(path: &std::path::Path) -> Option<gdk::Texture> {
    use gtk::gdk_pixbuf::{InterpType, Pixbuf};
    const L: i32 = 88;
    let (_, w, h) = Pixbuf::file_info(path)?;
    if w <= 0 || h <= 0 {
        return None;
    }
    // latura mică ajunge la L, cealaltă păstrează proporția
    let (sw, sh) = if w < h { (L, (h as f64 * L as f64 / w as f64).round() as i32) } else { ((w as f64 * L as f64 / h as f64).round() as i32, L) };
    let pb = Pixbuf::from_file_at_scale(path, sw.max(L), sh.max(L), false).ok()?;
    let sq = pb.new_subpixbuf((pb.width() - L) / 2, (pb.height() - L) / 2, L, L);
    let sq = sq.scale_simple(L, L, InterpType::Bilinear).unwrap_or(sq);
    #[allow(deprecated)]
    Some(gdk::Texture::for_pixbuf(&sq))
}
