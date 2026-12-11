//! Redenumirea unei categorii, subcategorii sau locații (și descrierea locației).

use super::*;

impl Ui {
    /// Redenumește categoria sau subcategoria aleasă în stânga. Numele uneia care există deja le unește.
    pub(super) fn edit_category(self: &Rc<Self>) {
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
            let merged = existing.contains(&target);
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
    pub(super) fn edit_location(self: &Rc<Self>) {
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
}
