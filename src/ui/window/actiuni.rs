//! Comenzile ferestrei (meniu, taste) și legăturile dintre bucățile ei: ce se întâmplă la clic, la scris, la taste.

use super::*;

pub(super) fn wire(ui: &Rc<Ui>, choose_picture: &gtk::Button, pic_frame: &gtk::Frame) {
    let w = &ui.window;
    // o comandă a ferestrei (win.<nume>), legată slab de stare
    fn add(ui: &Rc<Ui>, name: &str, f: impl Fn(&Rc<Ui>) + 'static) {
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
        ui.window.add_action(&a);
    }
    let action = |name: &str, f: fn(&Rc<Ui>)| add(ui, name, f);
    action("new", |ui| ui.new_item());
    action("delete", |ui| ui.delete_selected());
    action("duplicate", |ui| ui.duplicate_selected());
    action("undo", |ui| ui.undo());
    action("search", |ui| {
        ui.search.grab_focus();
    });
    action("shortcuts", |ui| ui.show_shortcuts());
    action("about", |ui| ui.show_about());
    action("print", |ui| ui.print());
    action("import", |ui| ui.import());
    action("export", |ui| ui.export(Export::Archive));
    action("export-csv", |ui| ui.export(Export::Csv));
    action("export-json", |ui| ui.export(Export::Json));
    action("undo-import", |ui| ui.undo_import());
    action("print-labels", |ui| ui.print_labels());
    action("print-this-label", |ui| ui.print_this_label());
    action("tidy", |ui| ui.show_tidy());
    action("edit-location", |ui| match ui.filter.borrow().clone() {
        Filter::Category(_) | Filter::Sub(..) if ui.search.text().trim().is_empty() => ui.edit_category(),
        _ => ui.edit_location(),
    });
    action("fullscreen", |ui| ui.window.set_fullscreened(!ui.window.is_fullscreen()));
    action("maximize", |ui| ui.window.set_maximized(!ui.window.is_maximized()));
    action("help", |ui| {
        let url = if ro() { "https://ratres.thinkopen.ro/lang/ro/documentatie.html" } else { "https://ratres.thinkopen.ro/docs.html" };
        gtk::UriLauncher::new(url).launch(Some(&ui.window), gio::Cancellable::NONE, |_| {});
    });
    action("quit", |ui| {
        ui.flush_save();
        if let Some(app) = ui.window.application() {
            app.quit();
        }
    });
    if let Some(app) = w.application() {
        app.set_accels_for_action("win.print", &["<Primary>p"]);
        app.set_accels_for_action("win.import", &["<Primary>o"]);
        app.set_accels_for_action("win.export", &["<Primary>e"]);
        app.set_accels_for_action("win.export-csv", &["<Primary><Shift>e"]);
        app.set_accels_for_action("win.export-json", &["<Primary><Shift>j"]);
        app.set_accels_for_action("win.print-labels", &["<Primary><Shift>p"]);
        app.set_accels_for_action("win.tidy", &["<Primary>t"]);
        app.set_accels_for_action("win.edit-location", &["<Shift>F2"]);
        app.set_accels_for_action("win.maximize", &["F11"]);
        app.set_accels_for_action("win.fullscreen", &["<Shift>F11"]);
        app.set_accels_for_action("win.help", &["F1"]);
        app.set_accels_for_action("win.quit", &["<Primary>q"]);
        app.set_accels_for_action("win.new", &["<Primary>n"]);
        app.set_accels_for_action("win.duplicate", &["<Primary>d"]);
        app.set_accels_for_action("win.undo", &["<Primary>z"]);
        app.set_accels_for_action("win.search", &["<Primary>f"]);
        app.set_accels_for_action("win.shortcuts", &["<Primary>question", "<Primary>slash"]);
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
    ui.list.connect_selected_rows_changed(move |_| {
        if let Some(ui) = weak.upgrade()
            && !ui.busy.get()
        {
            ui.selection_changed();
        }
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
            ui.select_only(&row);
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
        let ctrl = crate::i18n::primary(mods);
        let in_list = gtk::prelude::GtkWindowExt::focus(&ui.window).is_some_and(|f| f.is_ancestor(&ui.list) || f == *ui.list.upcast_ref::<gtk::Widget>());
        match key {
            // pe Mac, tasta „delete” trimite BackSpace
            gdk::Key::Delete | gdk::Key::KP_Delete if in_list => {
                ui.delete_selected();
                glib::Propagation::Stop
            }
            gdk::Key::BackSpace if in_list && cfg!(target_os = "macos") => {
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
