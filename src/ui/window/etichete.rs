//! Etichetele cu cod QR, pe locații sau pe categorii.

use super::*;

impl Ui {
    /// Etichetele pentru locațiile date: nume, descriere, rezumat.
    pub(super) fn labels(&self, products: &[Product], names: Vec<String>) -> Vec<crate::ui::tiparire::Label> {
        let d = self.descriptions.borrow();
        names
            .into_iter()
            .map(|l| (l.clone(), crate::ordine::categories_in(products, &l), d.get(&l).unwrap_or_default().to_string(), crate::ordine::location_summary(products, &l)))
            .collect()
    }

    /// Etichetele pe categorii: numele categoriei mare, iar în cod și în clar subcategoriile cu bucățile lor
    /// (lucrurile fără subcategorie, cu numele lor).
    pub(super) fn category_labels(&self, products: &[Product], names: Vec<String>) -> Vec<crate::ui::tiparire::Label> {
        names.into_iter().map(|c| (c.clone(), crate::ordine::locations_in(products, &c), String::new(), crate::ordine::category_summary(products, &c))).collect()
    }

    /// Eticheta intrării alese în stânga (din meniul de clic dreapta): locația, sau categoria (și pentru o subcategorie).
    pub(super) fn print_this_label(self: &Rc<Self>) {
        self.flush_save();
        let products = self.manager.borrow().products().to_vec();
        let labels = match self.filter.borrow().clone() {
            Filter::Location(l) => self.labels(&products, vec![l]),
            Filter::Category(c) | Filter::Sub(c, _) => self.category_labels(&products, vec![c]),
            _ => return,
        };
        crate::ui::tiparire::print_labels(&self.window, labels, None);
    }

    /// Etichetele: întâi alegi pe locații sau pe categorii. Ce e ales în stânga (o locație, o categorie sau o
    /// subcategorie) dă o singură etichetă; altfel câte una pentru fiecare locație sau categorie.
    pub(super) fn print_labels(self: &Rc<Self>) {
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
            crate::ui::tiparire::print_labels(&ui.window, labels, None);
        });
        dialog.present(Some(&self.window));
    }
}
