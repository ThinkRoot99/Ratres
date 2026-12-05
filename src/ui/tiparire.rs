//! Tipărirea listei, grupată pe locații: pentru fiecare cutie, raft sau sertar, ce e în el.
//! Se tipărește ce se vede în listă (toate, o categorie, o locație sau rezultatele căutării).
//! Fereastra de tipărire a sistemului poate salva și ca PDF.

use crate::i18n::{ro, t};
use crate::product::{Product, STARI, fold};
use gtk::prelude::*;
use gtk::{cairo, pango};
use std::cell::RefCell;
use std::rc::Rc;

enum Line {
    Location(String, usize),
    Item(Product),
}

const MARGIN: f64 = 0.0; // marginile le pune imprimanta (pagina din fereastra de tipărire)
const H_TITLE: f64 = 34.0;
const H_COLS: f64 = 22.0;
const H_LOCATION: f64 = 30.0;
const H_ITEM: f64 = 17.0;
const H_FOOTER: f64 = 22.0;

/// Grupează lucrurile pe locații, în ordine alfabetică (fără diacritice); lucrurile fără locație la sfârșit.
fn lines(products: &[Product]) -> Vec<Line> {
    let mut by_loc: Vec<(String, Vec<Product>)> = Vec::new();
    for p in products {
        let loc = p.cutie.trim().to_string();
        match by_loc.iter_mut().find(|(l, _)| fold(l) == fold(&loc)) {
            Some((_, v)) => v.push(p.clone()),
            None => by_loc.push((loc, vec![p.clone()])),
        }
    }
    by_loc.sort_by(|a, b| (a.0.is_empty(), fold(&a.0)).cmp(&(b.0.is_empty(), fold(&b.0))));
    let mut out = Vec::new();
    for (loc, mut items) in by_loc {
        items.sort_by_key(|p| fold(&p.produs));
        let name = if loc.is_empty() { t("Fără locație", "No location").to_string() } else { loc };
        out.push(Line::Location(name, items.len()));
        out.extend(items.into_iter().map(Line::Item));
    }
    out
}

/// Împarte rândurile pe pagini; o locație nu rămâne singură la capătul paginii, fără niciun lucru sub ea.
fn paginate(lines: Vec<Line>, height: f64) -> Vec<Vec<Line>> {
    let mut pages: Vec<Vec<Line>> = vec![Vec::new()];
    let mut y = H_TITLE + H_COLS;
    let room = height - H_FOOTER;
    let mut it = lines.into_iter().peekable();
    while let Some(line) = it.next() {
        let need = match &line {
            Line::Location(..) => H_LOCATION + H_ITEM,
            Line::Item(_) => H_ITEM,
        };
        if y + need > room && !pages.last().is_some_and(Vec::is_empty) {
            pages.push(Vec::new());
            y = H_TITLE + H_COLS;
        }
        y += match &line {
            Line::Location(..) => H_LOCATION,
            Line::Item(_) => H_ITEM,
        };
        pages.last_mut().unwrap().push(line);
    }
    pages
}

fn text(cr: &cairo::Context, ctx: &gtk::PrintContext, s: &str, font: &str, x: f64, y: f64, w: f64, right: bool, gray: bool) {
    let layout = ctx.create_pango_layout();
    layout.set_font_description(Some(&pango::FontDescription::from_string(font)));
    layout.set_text(s);
    layout.set_width((w * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    if right {
        layout.set_alignment(pango::Alignment::Right);
    }
    let shade = if gray { 0.38 } else { 0.0 };
    cr.set_source_rgb(shade, shade, shade);
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, &layout);
}

fn rule(cr: &cairo::Context, x: f64, y: f64, w: f64, width: f64, shade: f64) {
    cr.set_source_rgb(shade, shade, shade);
    cr.set_line_width(width);
    cr.move_to(x, y);
    cr.line_to(x + w, y);
    let _ = cr.stroke();
}

fn state_name(key: &str) -> &'static str {
    if key.is_empty() {
        return "";
    }
    STARI.iter().find(|s| s.0 == key).map(|s| if ro() { s.1 } else { s.2 }).unwrap_or("")
}

/// Deschide fereastra de tipărire pentru lucrurile date. `title` spune ce se tipărește („Toate”, „Cutia 2”…).
pub fn print(window: &impl IsA<gtk::Window>, title: String, products: Vec<Product>, pdf: Option<std::path::PathBuf>) {
    let op = gtk::PrintOperation::new();
    op.set_unit(gtk::Unit::Points);
    op.set_embed_page_setup(true);
    op.set_job_name(&format!("Ratres - {title}"));
    let pages: Rc<RefCell<Vec<Vec<Line>>>> = Rc::new(RefCell::new(Vec::new()));
    let source = RefCell::new(Some(products));

    let p = pages.clone();
    op.connect_begin_print(move |op, ctx| {
        let list = source.borrow_mut().take().unwrap_or_default();
        let split = paginate(lines(&list), ctx.height() - 2.0 * MARGIN);
        op.set_n_pages(split.len().max(1) as i32);
        *p.borrow_mut() = split;
    });

    let date = gtk::glib::DateTime::now_local().ok().and_then(|d| d.format("%d.%m.%Y").ok()).map(|s| s.to_string()).unwrap_or_default();
    let p = pages.clone();
    op.connect_draw_page(move |op, ctx, n| {
        let cr = ctx.cairo_context();
        let w = ctx.width() - 2.0 * MARGIN;
        let h = ctx.height() - 2.0 * MARGIN;
        let x = MARGIN;
        let pages = p.borrow();
        let total = pages.len().max(1);
        let _ = op;

        // titlul și coloanele, pe fiecare pagină
        text(&cr, ctx, &format!("Ratres · {title}"), "Sans Bold 14", x, MARGIN, w * 0.7, false, false);
        text(&cr, ctx, &date, "Sans 9", x + w * 0.7, MARGIN + 4.0, w * 0.3, true, true);
        let cols = [
            (t("Lucru", "Item"), 0.0, 0.46, false),
            (t("Categorie", "Category"), 0.48, 0.30, false),
            (t("Stare", "State"), 0.80, 0.12, false),
            (t("Buc.", "Qty"), 0.92, 0.08, true),
        ];
        let y0 = MARGIN + H_TITLE;
        for (label, at, width, right) in cols {
            text(&cr, ctx, label, "Sans Bold 8", x + w * at, y0, w * width, right, true);
        }
        rule(&cr, x, y0 + H_COLS - 6.0, w, 0.8, 0.0);

        let mut y = y0 + H_COLS;
        if let Some(lines) = pages.get(n as usize) {
            for line in lines {
                match line {
                    Line::Location(name, count) => {
                        y += 8.0;
                        let what = crate::ui::window::count_text(*count);
                        text(&cr, ctx, &format!("{name}  ·  {what}"), "Sans Bold 11", x, y, w, false, false);
                        y += H_LOCATION - 8.0;
                    }
                    Line::Item(p) => {
                        let subs = crate::product::subcategories(&p.subcategorie).join(", ");
                        let cat = match (p.categorie.trim(), subs.as_str()) {
                            ("", _) => String::new(),
                            (c, "") => c.to_string(),
                            (c, s) => format!("{c} › {s}"),
                        };
                        text(&cr, ctx, &p.produs, "Sans 9.5", x, y, w * 0.46, false, false);
                        text(&cr, ctx, &cat, "Sans 9", x + w * 0.48, y + 0.5, w * 0.30, false, true);
                        text(&cr, ctx, state_name(&p.stare), "Sans 9", x + w * 0.80, y + 0.5, w * 0.12, false, true);
                        text(&cr, ctx, &p.cantitate.to_string(), "Sans 9.5", x + w * 0.92, y, w * 0.08, true, false);
                        rule(&cr, x, y + H_ITEM - 2.5, w, 0.3, 0.8);
                        y += H_ITEM;
                    }
                }
            }
        }

        let page = if ro() { format!("Pagina {} din {}", n + 1, total) } else { format!("Page {} of {}", n + 1, total) };
        text(&cr, ctx, &page, "Sans 8", x, MARGIN + h - 12.0, w, true, true);
    });

    let parent = window.clone().upcast::<gtk::Window>();
    // doar la probe: salvează direct ca PDF, fără fereastra de tipărire
    let action = match pdf {
        Some(f) => {
            op.set_export_filename(f);
            gtk::PrintOperationAction::Export
        }
        None => gtk::PrintOperationAction::PrintDialog,
    };
    if let Err(e) = op.run(action, Some(&parent)) {
        eprintln!("Ratres: tipărirea n-a pornit: {e}");
    }
}

// ---------- etichetele pentru cutii

/// O etichetă: numele locației, descrierea ei (poate fi goală) și ce e în ea (fel de lucruri, bucăți).
pub type Label = (String, String, Vec<(String, u32)>);

const LABEL_COLS: usize = 2;
const LABEL_ROWS: usize = 4;

fn draw_qr(cr: &cairo::Context, text: &str, x: f64, y: f64, size: f64) {
    // ECI 26 spune cititorului că textul e UTF-8; fără el, diacriticele pot fi ghicite greșit
    let mut segs = vec![qrcodegen::QrSegment::make_eci(26)];
    segs.push(qrcodegen::QrSegment::make_bytes(text.as_bytes()));
    let Ok(qr) = qrcodegen::QrCode::encode_segments(&segs, qrcodegen::QrCodeEcc::Medium) else { return };
    let n = qr.size();
    let quiet = 2;
    let cell = size / (n + 2 * quiet) as f64;
    cr.set_source_rgb(0.0, 0.0, 0.0);
    for j in 0..n {
        for i in 0..n {
            if qr.get_module(i, j) {
                // puțin peste margine, ca pătratele vecine să nu lase fire albe la tipărire
                cr.rectangle(x + (i + quiet) as f64 * cell, y + (j + quiet) as f64 * cell, cell + 0.05, cell + 0.05);
            }
        }
    }
    let _ = cr.fill();
}

/// Tipărește etichetele, câte opt pe o foaie A4, cu linii punctate pentru tăiat. Fiecare are numele locației mare,
/// codul QR cu rezumatul (se citește cu orice telefon, fără aplicație și fără internet) și același rezumat în clar.
pub fn print_labels(window: &impl IsA<gtk::Window>, labels: Vec<Label>, pdf: Option<std::path::PathBuf>) {
    let op = gtk::PrintOperation::new();
    op.set_unit(gtk::Unit::Points);
    op.set_embed_page_setup(true);
    op.set_job_name(&format!("Ratres - {}", t("etichete", "labels")));
    let per_page = LABEL_COLS * LABEL_ROWS;
    op.set_n_pages(labels.len().div_ceil(per_page).max(1) as i32);
    op.connect_draw_page(move |_, ctx, n| {
        let cr = ctx.cairo_context();
        let (w, h) = (ctx.width() / LABEL_COLS as f64, ctx.height() / LABEL_ROWS as f64);
        let pad = 14.0;
        for (k, (name, description, summary)) in labels.iter().skip(n as usize * per_page).take(per_page).enumerate() {
            let x = (k % LABEL_COLS) as f64 * w;
            let y = (k / LABEL_COLS) as f64 * h;
            // conturul, punctat, pentru tăiat
            cr.set_source_rgb(0.6, 0.6, 0.6);
            cr.set_line_width(0.5);
            cr.set_dash(&[3.0, 3.0], 0.0);
            cr.rectangle(x + 2.0, y + 2.0, w - 4.0, h - 4.0);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);

            text(&cr, ctx, name, "Sans Bold 20", x + pad, y + pad - 2.0, w - 2.0 * pad, false, false);
            let mut top = y + pad + 34.0;
            if !description.trim().is_empty() {
                text(&cr, ctx, description.trim(), "Sans Italic 10", x + pad, top - 6.0, w - 2.0 * pad, false, true);
                top += 14.0;
            }
            let qr_size = (h - (top - y) - pad).min(w * 0.46);
            draw_qr(&cr, &crate::ordine::qr_text(name, description, summary), x + pad - 6.0, top - 4.0, qr_size);
            // același rezumat, în clar, lângă cod
            let tx = x + pad + qr_size + 4.0;
            let tw = w - (tx - x) - pad;
            let line_h = 13.0;
            let room = ((y + h - pad - top) / line_h).floor() as usize;
                        let mut shown = 0;
            for (i, (kind, count)) in summary.iter().enumerate() {
                if i + 1 >= room && i + 1 < summary.len() {
                    let rest: u32 = summary[i..].iter().map(|e| e.1).sum();
                    let more = if ro() { format!("și încă {rest}") } else { format!("and {rest} more") };
                    text(&cr, ctx, &more, "Sans Italic 8.5", tx, top + i as f64 * line_h, tw, false, true);
                    break;
                }
                text(&cr, ctx, kind, "Sans 9", tx, top + i as f64 * line_h, tw - 26.0, false, false);
                text(&cr, ctx, &count.to_string(), "Sans Bold 9", tx + tw - 26.0, top + i as f64 * line_h, 26.0, true, false);
                shown += 1;
            }
            if shown == 0 {
                text(&cr, ctx, t("(goală)", "(empty)"), "Sans Italic 9", tx, top, tw, false, true);
            }
        }
    });
    let parent = window.clone().upcast::<gtk::Window>();
    let action = match pdf {
        Some(f) => {
            op.set_export_filename(f);
            gtk::PrintOperationAction::Export
        }
        None => gtk::PrintOperationAction::PrintDialog,
    };
    if let Err(e) = op.run(action, Some(&parent)) {
        eprintln!("Ratres: tipărirea etichetelor n-a pornit: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, loc: &str) -> Product {
        Product { produs: name.into(), cutie: loc.into(), cantitate: 1, ..Default::default() }
    }

    #[test]
    fn groups_by_location_alphabetically_with_no_location_last() {
        let l = lines(&[p("Zar", "Cutia 2"), p("Fără loc", ""), p("Ac", "cutia 2"), p("Bec", "Debara")]);
        let shape: Vec<String> = l
            .iter()
            .map(|x| match x {
                Line::Location(n, c) => format!("[{n} {c}]"),
                Line::Item(p) => p.produs.clone(),
            })
            .collect();
        let none = format!("[{} 1]", t("Fără locație", "No location"));
        assert_eq!(shape, ["[Cutia 2 2]", "Ac", "Zar", "[Debara 1]", "Bec", none.as_str(), "Fără loc"]);
    }

    #[test]
    fn a_location_never_ends_a_page_alone() {
        // loc pentru titlu + coloane + exact o locație și un lucru
        let height = H_TITLE + H_COLS + H_LOCATION + H_ITEM + H_FOOTER + 1.0;
        let pages = paginate(lines(&[p("A", "Cutia 1"), p("B", "Cutia 2")]), height);
        assert_eq!(pages.len(), 2);
        assert!(matches!(pages[1][0], Line::Location(..)));
        assert_eq!(pages[0].len(), 2);
    }
}
