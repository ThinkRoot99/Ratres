//! „Găsește greșeli și sugerează categorii”: locații scrise greșit, cutii puse la categorie, categorii propuse.

use super::*;

impl Ui {
    /// Fereastra „Pune ordine în listă”: locațiile care par aceleași și categoriile sugerate.
    pub(super) fn show_tidy(self: &Rc<Self>) {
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

    pub(super) fn fill_tidy(self: &Rc<Self>, holder: &gtk::Box) {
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
                    ui.toast_with_undo(&format!("{}: {}.", sg.name, cat));
                    ui.fill_tidy(&h);
                });
                row.add_suffix(&b);
                group.add(&row);
            }
            page.add(&group);
        }
    }
}
