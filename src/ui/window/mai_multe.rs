//! Mai multe lucruri alese deodată (Ctrl+clic, Shift+clic, Shift+↑↓, Ctrl+A): în dreapta apare un panou care le
//! schimbă pe toate dintr-o dată (categoria, subcategoriile, locația, starea, etichete în plus) sau le șterge.

use super::*;
use crate::product_manager::BulkChange;

/// Panoul din dreapta pentru mai multe lucruri alese.
pub(super) struct ManyPanel {
    title: gtk::Label,
    pieces: gtk::Label,
    category: adw::EntryRow,
    sub: adw::EntryRow,
    location: adw::EntryRow,
    state: adw::ComboRow,
    tags: adw::EntryRow,
    apply: gtk::Button,
    delete: gtk::Button,
    /// ce scria în câmpuri când s-a deschis panoul: se schimbă doar câmpurile atinse
    initial: RefCell<[String; 3]>,
    initial_state: Cell<u32>,
}

/// Valoarea comună a unui câmp, sau None dacă lucrurile au valori diferite.
fn common(items: &[Product], value: impl Fn(&Product) -> String) -> Option<String> {
    let first = value(items.first()?);
    items.iter().all(|p| fold(&value(p)) == fold(&first)).then_some(first)
}

pub(super) fn panel() -> (gtk::Widget, ManyPanel) {
    let icon = gtk::Image::from_icon_name("edit-select-all-symbolic");
    icon.set_pixel_size(48);
    icon.add_css_class("dim-label");
    let title = gtk::Label::builder().css_classes(["title-2"]).wrap(true).build();
    let pieces = gtk::Label::builder().css_classes(["dim-label"]).wrap(true).build();
    let hint = gtk::Label::builder()
        .label(t(
            "Ce scrii aici se pune la toate. Câmpurile pe care nu le atingi rămân cum sunt la fiecare.",
            "What you write here goes to all of them. The fields you leave alone stay as they are on each item.",
        ))
        .css_classes(["dim-label", "caption"])
        .wrap(true)
        .justify(gtk::Justification::Center)
        .build();
    let category = adw::EntryRow::builder().title(t("Categorie", "Category")).build();
    let sub = adw::EntryRow::builder().title(t("Subcategorii, despărțite prin virgulă", "Subcategories, separated by commas")).build();
    let location = adw::EntryRow::builder().title(t("Locație", "Location")).build();
    let mut names: Vec<&str> = vec![t("Neschimbată", "Unchanged")];
    names.extend(STARI.iter().map(|(_, r, e)| if ro() { *r } else { *e }));
    let state = adw::ComboRow::builder().title(t("Stare", "State")).model(&gtk::StringList::new(&names)).build();
    let tags = adw::EntryRow::builder().title(t("Adaugă etichete, despărțite prin virgulă", "Add tags, separated by commas")).build();
    let group = adw::PreferencesGroup::builder().title(t("Schimbă la toate", "Change on all of them")).build();
    for r in [category.upcast_ref::<gtk::Widget>(), sub.upcast_ref(), location.upcast_ref(), state.upcast_ref(), tags.upcast_ref()] {
        group.add(r);
    }
    let apply = gtk::Button::builder().label(t("Aplică la toate", "Apply to all")).build();
    apply.add_css_class("suggested-action");
    apply.add_css_class("pill");
    let delete = gtk::Button::builder().build();
    delete.add_css_class("destructive-action");
    delete.add_css_class("pill");
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    buttons.set_halign(gtk::Align::Center);
    buttons.append(&apply);
    buttons.append(&delete);
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(32);
    page.set_margin_bottom(28);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.append(&icon);
    page.append(&title);
    page.append(&pieces);
    page.append(&hint);
    group.set_margin_top(12);
    page.append(&group);
    buttons.set_margin_top(12);
    page.append(&buttons);
    let clamp = adw::Clamp::builder().maximum_size(620).child(&page).build();
    let scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).hexpand(true).build();
    let panel = ManyPanel { title, pieces, category, sub, location, state, tags, apply, delete, initial: RefCell::new(Default::default()), initial_state: Cell::new(0) };
    (scroll.upcast(), panel)
}

pub(super) fn wire_many(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    ui.many.apply.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.apply_many();
        }
    });
    let weak = Rc::downgrade(ui);
    ui.many.delete.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.delete_many();
        }
    });
    // Enter într-un câmp = Aplică la toate
    for e in [&ui.many.category, &ui.many.sub, &ui.many.location, &ui.many.tags] {
        let weak = Rc::downgrade(ui);
        e.connect_entry_activated(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.apply_many();
            }
        });
    }
}

impl Ui {
    /// Id-urile rândurilor alese în listă, în ordinea din listă.
    pub(super) fn chosen_ids(&self) -> Vec<u64> {
        let mut rows = self.list.selected_rows();
        rows.sort_by_key(gtk::prelude::ListBoxRowExt::index);
        rows.iter().filter_map(|r| r.widget_name().parse::<u64>().ok()).collect()
    }

    /// Alegerea din listă s-a schimbat: un lucru → detaliile lui; mai multe → panoul pentru toate.
    pub(super) fn selection_changed(&self) {
        self.flush_save();
        let ids = self.chosen_ids();
        if ids.len() > 1 {
            self.selected.set(None);
            *self.chosen.borrow_mut() = ids;
            self.show_many();
        } else {
            self.chosen.borrow_mut().clear();
            self.selected.set(ids.first().copied());
            self.show_detail();
        }
    }

    pub(super) fn chosen_products(&self) -> Vec<Product> {
        let ids = self.chosen.borrow();
        self.manager.borrow().products().iter().filter(|p| ids.contains(&p.id)).cloned().collect()
    }

    pub(super) fn show_many(&self) {
        let items = self.chosen_products();
        let n = items.len();
        let pieces: u32 = items.iter().map(|p| p.cantitate.max(1)).sum();
        let m = &self.many;
        m.title.set_label(&if ro() { format!("Ai ales {}", count_text(n)) } else { format!("{} selected", count_text(n)) });
        m.pieces.set_label(&if ro() {
            match pieces {
                1 => "o bucată".to_string(),
                p if p % 100 >= 20 || p % 100 == 0 => format!("{p} de bucăți în total"),
                p => format!("{p} bucăți în total"),
            }
        } else {
            format!("{pieces} pieces in total")
        });
        m.delete.set_label(&if ro() { format!("Șterge cele {}", count_text(n)) } else { format!("Delete the {}", count_text(n)) });
        let differ = t(" (diferite)", " (differ)");
        let fill = |row: &adw::EntryRow, title: &str, value: Option<String>| -> String {
            row.set_title(&format!("{title}{}", if value.is_none() { differ } else { "" }));
            let v = value.unwrap_or_default();
            row.set_text(&v);
            v
        };
        let c = fill(&m.category, t("Categorie", "Category"), common(&items, |p| p.categorie.trim().to_string()));
        let s = fill(&m.sub, t("Subcategorii, despărțite prin virgulă", "Subcategories, separated by commas"), common(&items, |p| subcategories(&p.subcategorie).join(", ")));
        let l = fill(&m.location, t("Locație", "Location"), common(&items, |p| p.cutie.trim().to_string()));
        *m.initial.borrow_mut() = [c, s, l];
        let state = common(&items, |p| p.stare.clone()).and_then(|st| STARI.iter().position(|(k, _, _)| *k == st)).map_or(0, |i| i as u32 + 1);
        m.state.set_selected(state);
        m.initial_state.set(state);
        m.tags.set_text("");
        self.detail_stack.set_visible_child_name("many");
    }

    /// Ce s-a schimbat în panou față de cum s-a deschis.
    fn many_change(&self) -> BulkChange {
        let m = &self.many;
        let initial = m.initial.borrow();
        let touched = |row: &adw::EntryRow, was: &str| {
            let now = row.text().trim().to_string();
            (now != was.trim()).then_some(now)
        };
        BulkChange {
            categorie: touched(&m.category, &initial[0]),
            subcategorie: touched(&m.sub, &initial[1]),
            cutie: touched(&m.location, &initial[2]),
            stare: (m.state.selected() != m.initial_state.get())
                .then(|| STARI.get(m.state.selected().saturating_sub(1) as usize).map(|s| s.0.to_string()).unwrap_or_default()),
            add_tags: m.tags.text().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        }
    }

    pub(super) fn apply_many(self: &Rc<Self>) {
        let change = self.many_change();
        if change.is_empty() {
            self.toast(t("N-ai schimbat nimic: scrie în câmpurile pe care vrei să le pui la toate.", "Nothing changed: write in the fields you want to set on all of them."));
            return;
        }
        let ids = self.chosen.borrow().clone();
        self.remember_before();
        let n = self.manager.borrow_mut().change_many(&ids, &change);
        self.refresh_sidebar();
        self.refresh_list();
        if !self.chosen.borrow().is_empty() {
            self.show_many();
        }
        self.toast_with_undo(&if ro() { format!("Am schimbat {}.", count_text(n)) } else { format!("Changed {}.", count_text(n)) });
    }

    /// Câte o copie a lucrului ales sau a tuturor celor alese (Ctrl+D). Cu un singur lucru, copia se deschide cu
    /// numele gata de schimbat; cu mai multe, copiile rămân alese. Anulează le scoate.
    pub(super) fn duplicate_selected(self: &Rc<Self>) {
        self.flush_save();
        let ids = if self.chosen.borrow().len() > 1 { self.chosen.borrow().clone() } else { self.selected.get().into_iter().collect() };
        if ids.is_empty() {
            self.toast(t("Alege întâi lucrul din care vrei o copie.", "First pick the item you want to copy."));
            return;
        }
        self.remember_before();
        let new = self.manager.borrow_mut().duplicate(&ids, t("(copie)", "(copy)"));
        let Some(&first) = new.first() else { return };
        self.refresh_sidebar();
        if new.len() == 1 {
            self.chosen.borrow_mut().clear();
            self.selected.set(Some(first));
            self.refresh_list();
            self.show_detail();
            self.d_name.grab_focus();
            self.toast_with_undo(t("Am făcut o copie. Scrie-i numele.", "Made a copy. Type its name."));
        } else {
            self.chosen.borrow_mut().clone_from(&new);
            self.selected.set(None);
            // rândul cu focusul dispare la refacerea listei; GTK ar muta focusul pe un rând nou și l-ar alege doar
            // pe el, așa că focusul trece întâi pe primul rând al copiilor, cu toate copiile alese
            self.refresh_list();
            self.busy.set(true);
            if let Some(r) = self.list.selected_rows().into_iter().min_by_key(gtk::prelude::ListBoxRowExt::index) {
                r.grab_focus();
            }
            for r in self.list.selected_rows() {
                self.list.select_row(Some(&r));
            }
            self.busy.set(false);
            self.selection_changed();
            self.toast_with_undo(&if ro() { format!("Am făcut copii pentru {}.", count_text(new.len())) } else { format!("Made copies of {}.", count_text(new.len())) });
        }
    }

    pub(super) fn delete_many(self: &Rc<Self>) {
        let ids = self.chosen.borrow().clone();
        if ids.is_empty() {
            return;
        }
        self.remember_before();
        let n = self.manager.borrow_mut().remove_many(&ids);
        self.chosen.borrow_mut().clear();
        self.selected.set(None);
        self.refresh_sidebar();
        self.refresh_list();
        self.show_detail();
        self.list.grab_focus();
        self.toast_with_undo(&if ro() { format!("Am șters {}.", count_text(n)) } else { format!("Deleted {}.", count_text(n)) });
    }
}
