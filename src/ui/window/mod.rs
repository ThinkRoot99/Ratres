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

mod actiuni;
mod curatenie;
mod despre;
mod detalii;
mod etichete;
mod fisiere;
mod lista;
mod mai_multe;
#[cfg(debug_assertions)]
mod proba;
mod redenumire;
mod stanga;

use actiuni::wire;
#[cfg(debug_assertions)]
use proba::probe;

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

/// Cheia unei miniaturi: fișierul, data și mărimea lui.
type ThumbKey = (PathBuf, Option<std::time::SystemTime>, u64);

pub struct Ui {
    window: adw::ApplicationWindow,
    manager: RefCell<ProductManager>,
    base: PathBuf,
    filter: RefCell<Filter>,
    selected: Cell<Option<u64>>,
    busy: Cell<bool>,
    save_timer: RefCell<Option<glib::SourceId>>,
    last_deleted: RefCell<Option<Product>>,
    /// lucrurile alese deodată în listă, când sunt cel puțin două (altfel e gol și contează `selected`)
    chosen: RefCell<Vec<u64>>,
    many: mai_multe::ManyPanel,
    /// miniaturile deja citite, ca lista să nu decodeze pozele din nou la fiecare schimbare
    thumbs: RefCell<std::collections::HashMap<ThumbKey, gdk::Texture>>,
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
        .tooltip_text(crate::i18n::keys(&format!("{} (Ctrl+N)", t("Lucru nou", "New item"))))
        .action_name("win.new")
        .build();
    add.add_css_class("suggested-action");
    header.pack_start(&add);
    let search = gtk::SearchEntry::builder()
        .placeholder_text(crate::i18n::keys(t("Caută în tot: nume, locație, categorie, etichete (Ctrl+F)", "Search everything: name, location, category, tags (Ctrl+F)")))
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
    first.append(Some(t("Fă o copie a lucrului ales", "Copy the selected item")), Some("win.duplicate"));
    first.append_submenu(Some(t("Ordine și locații", "Tidying and locations")), &section(&[
        (t("Găsește greșeli și sugerează categorii…", "Find mistakes and suggest categories…"), "win.tidy"),
        (t("Redenumește categoria, subcategoria sau locația aleasă…", "Rename the selected category, subcategory or location…"), "win.edit-location"),
        (t("Anulează ultima ștergere sau schimbare mare", "Undo the last deletion or big change"), "win.undo"),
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
    // un clic alege, dublu clic sau Enter duce la detalii; Ctrl+clic și Shift+clic aleg mai multe
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Multiple).activate_on_single_click(false).build();
    list.add_css_class("navigation-sidebar");
    list.add_css_class("ratres-list");
    let list_scroll = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let list_empty = adw::StatusPage::builder()
        .icon_name("edit-find-symbolic")
        .title(t("Nimic aici", "Nothing here"))
        .description(crate::i18n::keys(t("Încearcă alt cuvânt sau altă categorie, ori adaugă un lucru nou cu Ctrl+N.", "Try another word or category, or add a new item with Ctrl+N.")))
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
    let copy = gtk::Button::builder().label(t("Fă o copie", "Make a copy")).action_name("win.duplicate").build();
    copy.add_css_class("pill");
    let bottom_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    bottom_buttons.set_halign(gtk::Align::Center);
    bottom_buttons.append(&copy);
    bottom_buttons.append(&delete);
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
    detail.append(&bottom_buttons);
    let clamp = adw::Clamp::builder().maximum_size(620).child(&detail).build();
    let detail_scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).hexpand(true).build();
    let detail_empty = adw::StatusPage::builder()
        .icon_name("io.github.ThinkRoot99.Ratres")
        .title(t("Alege un lucru din listă", "Pick an item from the list"))
        .description(crate::i18n::keys(t("Detaliile lui apar aici și le poți schimba pe loc. Lucru nou: Ctrl+N.", "Its details show here, and you can change them right away. New item: Ctrl+N.")))
        .build();
    let detail_stack = gtk::Stack::new();
    detail_stack.add_named(&detail_empty, Some("empty"));
    detail_stack.add_named(&detail_scroll, Some("item"));
    let (many_page, many) = mai_multe::panel();
    detail_stack.add_named(&many_page, Some("many"));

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
        chosen: RefCell::new(Vec::new()),
        many,
        thumbs: RefCell::new(std::collections::HashMap::new()),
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
    mai_multe::wire_many(&ui);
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

