//! Doar la dezvoltare: probele fără ecran (capturi, PDF-uri, test cu clicuri), pornite din variabile RATRES_*.

use super::*;

/// Doar la dezvoltare: RATRES_ALEGE=<nr> alege al n-lea rând din listă, RATRES_CAUTA=<text> caută,
/// RATRES_CATEGORIE=<nr> alege categoria, RATRES_LOCATIE=<nume> alege locația, RATRES_PNG=<fișier> face o captură a ferestrei și închide
/// (RATRES_SCARA=2 o face de două ori mai mare), RATRES_ACTIUNE=<nume> pornește acțiunea win.<nume>.
#[cfg(debug_assertions)]
pub(super) fn probe(ui: &Rc<Ui>) {
    if std::env::var_os("RATRES_TEST").is_some() {
        selftest(ui);
        return;
    }
    if let Ok(f) = std::env::var("RATRES_EXPORTA") {
        let products = ui.manager.borrow().products().to_vec();
        let _ = crate::arhiva::export_archive(&ui.base, &products, &ui.descriptions.borrow().all(), Path::new(&f));
    }
    if let Ok(f) = std::env::var("RATRES_IMPORTA") {
        ui.import_from(Path::new(&f));
    }
    if std::env::var_os("RATRES_ORDINE").is_some() {
        ui.show_tidy();
    }
    if let Ok(f) = std::env::var("RATRES_ETICHETE_CATEGORII") {
        let products = ui.manager.borrow().products().to_vec();
        let labels = ui.category_labels(&products, ui.categories().into_iter().map(|(c, _, _)| c).collect());
        crate::ui::tiparire::print_labels(&ui.window, labels, Some(PathBuf::from(f)));
        ui.window.close();
        return;
    }
    if let Ok(f) = std::env::var("RATRES_ETICHETE") {
        let products = ui.manager.borrow().products().to_vec();
        let labels = ui.labels(&products, ui.locations().into_iter().map(|(l, _)| l).collect());
        crate::ui::tiparire::print_labels(&ui.window, labels, Some(PathBuf::from(f)));
        ui.window.close();
        return;
    }
    if let Ok(f) = std::env::var("RATRES_PDF") {
        let items = ui.visible_items();
        crate::ui::tiparire::print(&ui.window, ui.list_title.text().to_string(), items, Some(PathBuf::from(f)));
        ui.window.close();
        return;
    }
    let Ok(png) = std::env::var("RATRES_PNG") else { return };
    if let Ok(n) = std::env::var("RATRES_CATEGORIE").map(|v| v.parse::<usize>().unwrap_or(1)) {
        ui.jump_to_category(n);
    }
    if let Ok(loc) = std::env::var("RATRES_LOCATIE") {
        let filters = ui.sidebar_filters.borrow().clone();
        if let Some(i) = filters.iter().position(|f| matches!(f, Some(Filter::Location(l)) if *l == loc))
            && let Some(row) = ui.sidebar.row_at_index(i as i32)
        {
            ui.sidebar.select_row(Some(&row));
        }
    }
    if let Ok(q) = std::env::var("RATRES_CAUTA") {
        ui.search.set_text(&q);
    }
    // RATRES_ALEGE=2 alege al treilea rând; RATRES_ALEGE=0,2,3 alege mai multe deodată
    if let Ok(v) = std::env::var("RATRES_ALEGE") {
        for (k, n) in v.split(',').filter_map(|n| n.trim().parse::<i32>().ok()).enumerate() {
            if let Some(r) = ui.list.row_at_index(n) {
                if k == 0 {
                    ui.select_only(&r);
                } else {
                    ui.list.select_row(Some(&r));
                }
            }
        }
    }
    if std::env::var_os("RATRES_SCURTATURI").is_some() {
        ui.show_shortcuts();
    }
    if let Ok(name) = std::env::var("RATRES_ACTIUNE") {
        gtk::prelude::WidgetExt::activate_action(&ui.window, &format!("win.{name}"), None).ok();
    }
    let w = ui.window.clone();
    let wait = std::env::var("RATRES_ASTEAPTA").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1500);
    glib::timeout_add_local_once(std::time::Duration::from_millis(wait), move || {
        let (width, height) = (w.width(), w.height());
        // RATRES_SCARA=2: captura de două ori mai mare, pentru ecranele dese (site, magazinele de aplicații)
        let scale = std::env::var("RATRES_SCARA").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        let paintable = gtk::WidgetPaintable::new(Some(&w));
        let snapshot = gtk::Snapshot::new();
        snapshot.scale(scale, scale);
        paintable.snapshot(&snapshot, width as f64, height as f64);
        if let (Some(node), Some(renderer)) = (snapshot.to_node(), w.native().and_then(|n| n.renderer())) {
            let texture = renderer.render_texture(&node, None);
            let _ = texture.save_to_png(&png);
        }
        w.close();
    });
}

/// Doar la dezvoltare (RATRES_TEST=1): folosește fereastra ca un om și spune ce s-a întâmplat.
#[cfg(debug_assertions)]
fn selftest(ui: &Rc<Ui>) {
    // doar o legătură slabă, ca la clicurile adevărate: dacă starea s-ar pierde, proba o spune
    let weak = Rc::downgrade(ui);
    glib::timeout_add_local_once(std::time::Duration::from_millis(600), move || {
        let Some(ui) = weak.upgrade() else {
            eprintln!("TEST EȘUAT: starea ferestrei s-a pierdut după pornire");
            std::process::exit(1);
        };
        let n0 = ui.manager.borrow().products().len();
        eprintln!("TEST pornire: {n0} lucruri, rânduri în listă: {}", count_rows(&ui.list));
        // clic pe al doilea rând
        if let Some(r) = ui.list.row_at_index(1) {
            r.activate();
            ui.select_only(&r);
        }
        eprintln!("TEST rând ales: {:?}, detalii vizibile: {:?}", ui.selected.get(), ui.detail_stack.visible_child_name());
        ui.d_category.set_text("Componente");
        let ui2 = ui.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
            let id = ui2.selected.get();
            let cat = id.and_then(|i| ui2.manager.borrow().find_by_id(i).map(|p| p.categorie.clone()));
            let disk = std::fs::read_to_string("products.json").unwrap_or_default().contains("\"categorie\": \"Componente\"");
            eprintln!("TEST categorie după scriere: {cat:?}, pe disc: {disk}");
            gio::prelude::ActionGroupExt::activate_action(&ui2.window, "new", None);
            ui2.d_name.set_text("Lucru de probă");
            let ui3 = ui2.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
                let n1 = ui3.manager.borrow().products().len();
                let disk = std::fs::read_to_string("products.json").unwrap_or_default().contains("Lucru de probă");
                eprintln!("TEST lucru nou: {n0} -> {n1}, numele pe disc: {disk}, ales: {:?}", ui3.selected.get());
                ui3.window.close();
            });
        });
    });
}

#[cfg(debug_assertions)]
fn count_rows(l: &gtk::ListBox) -> i32 {
    let mut n = 0;
    while l.row_at_index(n).is_some() {
        n += 1;
    }
    n
}
