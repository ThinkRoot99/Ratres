//! Dreapta: detaliile lucrului ales, salvate singure; lucru nou, ștergere, Anulează, poza.

use super::*;

impl Ui {
    pub(super) fn current(&self) -> Option<Product> {
        self.selected.get().and_then(|id| self.manager.borrow().find_by_id(id).cloned())
    }

    pub(super) fn show_detail(&self) {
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
        self.show_picture(p.cale_imagine.as_deref());
        self.detail_stack.set_visible_child_name("item");
        self.busy.set(false);
    }

    pub(super) fn show_picture(&self, path: Option<&str>) {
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

    pub(super) fn schedule_save(self: &Rc<Self>) {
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
    pub(super) fn flush_save(&self) {
        if let Some(id) = self.save_timer.borrow_mut().take() {
            id.remove();
            self.save_detail();
        }
    }

    pub(super) fn save_detail(&self) {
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

    pub(super) fn new_item(self: &Rc<Self>) {
        self.flush_save();
        let (c, s) = match &*self.filter.borrow() {
            Filter::Category(c) => (c.clone(), String::new()),
            Filter::Sub(c, s) => (c.clone(), s.clone()),
            _ => (String::new(), String::new()),
        };
        let mut p = Product::new_in(&c, &s);
        if let Filter::Location(l) = &*self.filter.borrow() {
            p.cutie.clone_from(l);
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

    pub(super) fn delete_selected(self: &Rc<Self>) {
        self.flush_save();
        if self.chosen.borrow().len() > 1 {
            self.delete_many();
            return;
        }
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
        // Anulează (Ctrl+Z) aduce înapoi doar ultima schimbare
        self.before_import.borrow_mut().take();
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

    pub(super) fn undo(self: &Rc<Self>) {
        let Some(p) = self.last_deleted.borrow_mut().take() else {
            // ultima schimbare a fost una mare (import, mai multe lucruri, ordine): Anulează o desface pe ea
            if self.before_import.borrow().is_some() {
                self.undo_import();
            } else {
                self.toast(t("Nu e nimic de anulat.", "There is nothing to undo."));
            }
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

    pub(super) fn choose_picture(self: &Rc<Self>) {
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

    pub(super) fn set_picture(&self, source: Option<PathBuf>) {
        self.flush_save();
        let Some(mut p) = self.current() else { return };
        let old = p.cale_imagine.clone();
        p.cale_imagine = match source {
            Some(src) => if let Ok(rel) = copy_image_to_app_folder(&src, &self.base.join("images")) { Some(rel) } else {
                self.toasts.add_toast(adw::Toast::new(t("Poza nu a putut fi copiată.", "The picture could not be copied.")));
                return;
            },
            None => None,
        };
        let new = p.cale_imagine.clone();
        let id = p.id;
        self.manager.borrow_mut().update(id, p);
        let products: Vec<Product> = self.manager.borrow().products().to_vec();
        delete_orphaned_image(&products, old.as_deref(), new.as_deref(), &self.base);
        self.show_picture(new.as_deref());
        self.refresh_list();
    }

    pub(super) fn toast(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::new(text));
    }

    /// Dacă o salvare n-a reușit, o spune (altfel schimbările s-ar pierde fără să știi).
    pub(super) fn report_save_error(&self) {
        let error = self.manager.borrow().take_save_error().or_else(|| self.descriptions.borrow().take_save_error());
        let Some(e) = error else { return };
        let text = match e.kind() {
            std::io::ErrorKind::StorageFull => t("Nu am putut salva lista: discul e plin.", "Could not save the list: the disk is full.").to_string(),
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
                t("Nu am putut salva lista: nu am voie să scriu în dosarul ei.", "Could not save the list: no permission to write to its folder.").to_string()
            }
            _ => format!("{} ({e})", t("Nu am putut salva lista", "Could not save the list")),
        };
        self.toasts.add_toast(adw::Toast::builder().title(text).timeout(0).build());
    }
}
