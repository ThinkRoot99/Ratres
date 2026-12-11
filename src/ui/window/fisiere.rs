//! Tipărirea listei, importul și exportul, cu Anulează pentru schimbările mari.

use super::*;

impl Ui {
    /// Tipărește ce se vede acum în listă, grupat pe locații.
    pub(super) fn print(self: &Rc<Self>) {
        self.flush_save();
        let items = self.visible_items();
        if items.is_empty() {
            self.toast(t("Nu e nimic de tipărit: lista e goală.", "There is nothing to print: the list is empty."));
            return;
        }
        crate::ui::tiparire::print(&self.window, self.list_title.text().to_string(), items, None);
    }

    /// Exportă toată lista: arhiva cu pozele sau tabelul CSV.
    pub(super) fn export(self: &Rc<Self>, kind: Export) {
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
    pub(super) fn import(self: &Rc<Self>) {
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

    pub(super) fn import_from(self: &Rc<Self>, path: &Path) {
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

    pub(super) fn finish_import(self: &Rc<Self>, items: Vec<Product>, replace: bool) {
        let n = items.len();
        let pictures: Vec<String> = items.iter().filter_map(|p| p.cale_imagine.clone()).collect();
        let before = self.manager.borrow().products().to_vec();
        *self.before_import.borrow_mut() = Some((before, pictures));
        self.last_deleted.borrow_mut().take();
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

    pub(super) fn undo_import(self: &Rc<Self>) {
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
    pub(super) fn drop_pictures(&self, pictures: &[String]) {
        let products = self.manager.borrow().products().to_vec();
        for pic in pictures {
            delete_orphaned_image(&products, &Some(pic.clone()), &None, &self.base);
        }
    }

    /// Ține minte lista de dinainte de o schimbare mare (import, unire, categorii), ca Anulează s-o aducă înapoi.
    pub(super) fn remember_before(&self) {
        let before = self.manager.borrow().products().to_vec();
        *self.before_import.borrow_mut() = Some((before, Vec::new()));
        self.last_deleted.borrow_mut().take();
        *self.before_descriptions.borrow_mut() = Some(self.descriptions.borrow().all());
    }

    pub(super) fn toast_with_undo(&self, text: &str) {
        let toast = adw::Toast::builder().title(text).button_label(t("Anulează", "Undo")).action_name("win.undo-import").timeout(10).build();
        self.toasts.add_toast(toast);
    }

    pub(super) fn after_big_change(&self) {
        self.selected.set(None);
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
    }
}
