//! Mijlocul: lista lucrurilor alese în stânga sau găsite, cu miniaturile pozelor.

use super::*;

impl Ui {
    pub(super) fn visible_items(&self) -> Vec<Product> {
        let m = self.manager.borrow();
        let q = self.search.text().to_string();
        let mut items: Vec<Product> = if q.trim().is_empty() {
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
        } else {
            m.search(&q)
        };
        items.sort_by_key(|p| (fold(&p.categorie), fold(&p.subcategorie), fold(&p.produs)));
        items
    }

    pub(super) fn refresh_list(&self) {
        self.report_save_error();
        self.busy.set(true);
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let items = self.visible_items();
        let q = self.search.text().to_string();
        let title = if q.trim().is_empty() {
            match &*self.filter.borrow() {
                Filter::All => t("Toate", "All items").to_string(),
                Filter::NoCategory => t("Fără categorie", "No category").to_string(),
                Filter::Category(c) => c.clone(),
                Filter::Sub(c, s) => format!("{c} › {s}"),
                Filter::Location(l) => l.clone(),
            }
        } else {
            format!("{} {}", t("Rezultate pentru", "Results for"), quote(q.trim()))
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
        let chosen = self.chosen.borrow().clone();
        let mut selected_row = None;
        let mut chosen_rows = Vec::new();
        for p in &items {
            let row = self.item_row(p);
            if Some(p.id) == self.selected.get() {
                selected_row = Some(row.clone());
            }
            if chosen.contains(&p.id) {
                chosen_rows.push(row.clone());
            }
            self.list.append(&row);
        }
        self.list_stack.set_visible_child_name(if items.is_empty() { "empty" } else { "list" });
        self.list.unselect_all();
        if !chosen.is_empty() {
            // mai multe alese: rămân alese cele care se văd încă
            for r in &chosen_rows {
                self.list.select_row(Some(r));
            }
            self.busy.set(false);
            if chosen_rows.len() != chosen.len() {
                self.selection_changed();
            }
            return;
        }
        match selected_row {
            Some(r) => self.list.select_row(Some(&r)),
            None => {
                if self.selected.get().is_some() && !items.iter().any(|p| Some(p.id) == self.selected.get()) {
                    self.selected.set(None);
                    self.show_detail();
                }
            }
        }
        self.busy.set(false);
    }

    /// Miniatura din memorie, sau citită acum și ținută minte. Cheia are și data și mărimea fișierului: o poză
    /// nouă care primește numele uneia șterse nu ia miniatura veche.
    fn cached_thumbnail(&self, path: &Path) -> Option<gdk::Texture> {
        let meta = std::fs::metadata(path).ok()?;
        let key = (path.to_path_buf(), meta.modified().ok(), meta.len());
        if let Some(t) = self.thumbs.borrow().get(&key) {
            return Some(t.clone());
        }
        let t = thumbnail(path)?;
        self.thumbs.borrow_mut().insert(key, t.clone());
        Some(t)
    }

    /// Alege doar rândul dat (lista permite mai multe alese deodată).
    pub(super) fn select_only(&self, row: &gtk::ListBoxRow) {
        self.busy.set(true);
        self.list.unselect_all();
        self.busy.set(false);
        self.list.select_row(Some(row));
    }

    pub(super) fn item_row(&self, p: &Product) -> gtk::ListBoxRow {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let thumb: gtk::Widget = match &p.cale_imagine {
            Some(path) if let Some(tex) = self.cached_thumbnail(&self.base.join(path)) => {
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
}

/// Miniatura pentru listă: poza decupată pătrat, din mijloc, la 88×88 (44 de pixeli pe ecranele dese).
/// Se citește direct la mărimea mică, deci și pozele mari de pe telefon se încarcă repede.
pub(super) fn thumbnail(path: &std::path::Path) -> Option<gdk::Texture> {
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
