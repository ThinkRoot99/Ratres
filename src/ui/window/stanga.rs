//! Stânga: categoriile (care se strâng) și locațiile, cu meniul lor de clic dreapta.

use super::*;

/// O categorie din stânga: numele, subcategoriile ei (nume, câte lucruri) și câte lucruri are în total.
pub(super) type CategoryRow = (String, Vec<(String, usize)>, usize);

impl Ui {
    pub(super) fn categories(&self) -> Vec<CategoryRow> {
        let m = self.manager.borrow();
        let mut cats: Vec<CategoryRow> = Vec::new();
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

    pub(super) fn locations(&self) -> Vec<(String, usize)> {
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
    pub(super) fn open_only(self: &Rc<Self>, category: &str) {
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
    pub(super) fn toggle_cat(self: &Rc<Self>, category: &str, open: Option<bool>) {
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
    pub(super) fn refresh_sidebar_later(self: &Rc<Self>) {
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

    pub(super) fn refresh_sidebar(&self) {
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

    pub(super) fn jump_to_category(&self, n: usize) {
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

    /// Locația aleasă în stânga, dacă e una.
    pub(super) fn chosen_location(&self) -> Option<String> {
        match &*self.filter.borrow() {
            Filter::Location(l) if self.search.text().trim().is_empty() => Some(l.clone()),
            _ => None,
        }
    }

    /// Meniul unei intrări din stânga: categorie, subcategorie sau locație. Întoarce false pentru celelalte rânduri.
    pub(super) fn location_menu(self: &Rc<Self>, row: &gtk::ListBoxRow, at: Option<(f64, f64)>) -> bool {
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
}
