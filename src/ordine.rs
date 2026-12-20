//! Ordinea în listă: locațiile care par aceleași (o greșeală de tastare, „Curtia 02” lângă „Cutia 02”),
//! categoriile sugerate pentru lucrurile fără categorie și rezumatul unei locații, pentru eticheta cu cod QR.

use crate::i18n::t;
use crate::product::{Product, fold, subcategories};

/// Distanța de editare (inserări, ștergeri, înlocuiri) între două texte.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Numele despărțit în litere și numere: „Cutia 02” → („cutia”, [2]). Numerele se compară ca numere, ca „02” = „2”.
fn split_name(name: &str) -> (String, Vec<u64>) {
    let f = fold(name.trim());
    let letters: String = f.chars().filter(|c| c.is_alphabetic()).collect();
    let numbers = f
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(u64::MAX))
        .collect();
    (letters, numbers)
}

/// Două locații par aceleași dacă au aceleași numere și literele diferă cel mult printr-o greșeală mică
/// (o literă la nume scurte, două la cele mai lungi). „Cutia 1” și „Cutia 2” nu se potrivesc niciodată.
fn look_alike(a: &str, b: &str) -> bool {
    if fold(a.trim()) == fold(b.trim()) {
        return false;
    }
    let (la, na) = split_name(a);
    let (lb, nb) = split_name(b);
    if na != nb || la.chars().count() < 3 || lb.chars().count() < 3 {
        return false;
    }
    let allowed = if la.chars().count().max(lb.chars().count()) >= 8 { 2 } else { 1 };
    distance(&la, &lb) <= allowed
}

/// O unire propusă: lucrurile din `from` trec în `into`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    pub from: String,
    pub from_count: usize,
    pub into: String,
    pub into_count: usize,
}

/// Locațiile de la locul lor (fără spații în plus) cu numărul de lucruri.
fn locations(products: &[Product]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for p in products.iter().filter(|p| !p.cutie.trim().is_empty()) {
        match out.iter().position(|(x, _)| fold(x) == fold(p.cutie.trim())) {
            Some(i) => out[i].1 += 1,
            None => out.push((p.cutie.trim().to_string(), 1)),
        }
    }
    out
}

/// Locațiile care par greșeli de tastare ale altora. Cea cu mai puține lucruri trece în cea cu mai multe.
pub fn similar_locations(products: &[Product]) -> Vec<Merge> {
    let locs = locations(products);
    let mut out: Vec<Merge> = Vec::new();
    for (a, na) in &locs {
        // ținta: cea mai folosită locație asemănătoare, cu mai multe lucruri decât `a` (la egalitate, prima alfabetic)
        let target = locs
            .iter()
            .filter(|(b, nb)| look_alike(a, b) && (*nb > *na || (*nb == *na && fold(b) < fold(a))))
            .max_by(|x, y| x.1.cmp(&y.1).then_with(|| fold(&y.0).cmp(&fold(&x.0))));
        if let Some((b, nb)) = target {
            out.push(Merge { from: a.clone(), from_count: *na, into: b.clone(), into_count: *nb });
        }
    }
    out.sort_by_key(|m| fold(&m.from));
    out
}

// ---------- categoriile care sunt de fapt locații

/// Un lucru care are la categorie numele unei locații (de exemplu „Cutia 02”).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misplaced {
    pub id: u64,
    pub name: String,
    pub category: String,
    pub location: String,
}

/// Lucrurile la care categoria e numele unei locații din listă: numele de cutii scrise din greșeală la „Categorie”.
pub fn categories_that_are_locations(products: &[Product]) -> Vec<Misplaced> {
    let locs: Vec<String> = locations(products).into_iter().map(|(l, _)| fold(&l)).collect();
    products
        .iter()
        .filter(|p| !p.categorie.trim().is_empty() && locs.contains(&fold(p.categorie.trim())))
        .map(|p| Misplaced { id: p.id, name: p.produs.clone(), category: p.categorie.trim().to_string(), location: p.cutie.trim().to_string() })
        .collect()
}

// ---------- categoriile sugerate

/// Cuvintele care spun ceva despre un lucru: fără diacritice, de cel puțin două litere, fără numere și unități.
fn words(name: &str) -> Vec<String> {
    const SKIP: [&str; 14] = ["de", "la", "cu", "si", "din", "pentru", "the", "and", "for", "with", "gb", "tb", "mb", "mhz"];
    fold(name)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2 && w.chars().any(char::is_alphabetic) && !SKIP.contains(w))
        .map(str::to_string)
        .collect()
}

/// Termenii obișnuiți de hardware, pentru o listă care nu are încă din ce învăța: (cuvânt, categorie, subcategorie).
fn known_terms() -> Vec<(&'static str, &'static str, &'static str)> {
    let c = t("Componente", "Components");
    let cab = t("Cabluri", "Cables");
    let per = t("Periferice", "Peripherals");
    let net = t("Rețea", "Network");
    let sc = t("Scule", "Tools");
    vec![
        ("ssd", c, t("SSD-uri", "SSDs")),
        ("nvme", c, t("SSD-uri", "SSDs")),
        ("hdd", c, t("HDD-uri", "Hard drives")),
        ("ram", c, t("Memorie RAM", "Memory")),
        ("ddr3", c, t("Memorie RAM", "Memory")),
        ("ddr4", c, t("Memorie RAM", "Memory")),
        ("ddr5", c, t("Memorie RAM", "Memory")),
        ("dimm", c, t("Memorie RAM", "Memory")),
        ("gpu", c, t("Plăci video", "Graphics cards")),
        ("gtx", c, t("Plăci video", "Graphics cards")),
        ("rtx", c, t("Plăci video", "Graphics cards")),
        ("cpu", c, t("Procesoare", "Processors")),
        ("procesor", c, t("Procesoare", "Processors")),
        ("hdmi", cab, "HDMI"),
        ("displayport", cab, "DisplayPort"),
        ("usb", cab, "USB"),
        ("cablu", cab, ""),
        ("cable", cab, ""),
        ("mouse", per, t("Mouse-uri", "Mice")),
        ("tastatura", per, t("Tastaturi", "Keyboards")),
        ("keyboard", per, t("Tastaturi", "Keyboards")),
        ("monitor", per, t("Monitoare", "Monitors")),
        ("router", net, t("Routere", "Routers")),
        ("switch", net, t("Switch-uri", "Switches")),
        ("rj45", net, ""),
        ("cat6", net, ""),
        ("surubelnita", sc, t("De mână", "Hand tools")),
        ("surubelnite", sc, t("De mână", "Hand tools")),
        ("screwdriver", sc, t("De mână", "Hand tools")),
        ("bormasina", sc, t("Electrice", "Power tools")),
        ("drill", sc, t("Electrice", "Power tools")),
    ]
}

/// O categorie propusă pentru un lucru fără categorie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub id: u64,
    pub name: String,
    pub category: String,
    pub sub: String,
}

/// Categoriile propuse pentru lucrurile fără categorie. Mai întâi după lucrurile tale care au categorie: cuvintele
/// din nume care apar mereu la aceeași categorie (și subcategorie) o aleg; dacă lista n-are din ce învăța, după
/// termenii obișnuiți de hardware. Fără o potrivire clară, nu se propune nimic.
pub fn category_suggestions(products: &[Product]) -> Vec<Suggestion> {
    // cuvânt → (categorie, subcategorie) → de câte ori
    let mut seen: Vec<(String, String, String, usize)> = Vec::new();
    let misplaced = categories_that_are_locations(products);
    let learn_from = products.iter().filter(|p| !p.categorie.trim().is_empty() && !misplaced.iter().any(|m| m.id == p.id));
    for p in learn_from {
        let mut ws = words(&p.produs);
        ws.sort();
        ws.dedup();
        for w in ws {
            let (c, s) = (p.categorie.trim().to_string(), p.subcategorie.trim().to_string());
            match seen.iter_mut().find(|(x, y, z, _)| *x == w && fold(y) == fold(&c) && fold(z) == fold(&s)) {
                Some(e) => e.3 += 1,
                None => seen.push((w, c, s, 1)),
            }
        }
    }
    let mut out = Vec::new();
    for p in products.iter().filter(|p| p.categorie.trim().is_empty()) {
        let ws = words(&p.produs);
        // scorul fiecărei (categorie, subcategorie): pentru fiecare cuvânt, cât de sigur arată el spre ea
        let mut scores: Vec<(String, String, f64)> = Vec::new();
        for w in &ws {
            let hits: Vec<&(String, String, String, usize)> = seen.iter().filter(|e| e.0 == *w).collect();
            let total: usize = hits.iter().map(|e| e.3).sum();
            for e in hits {
                let share = e.3 as f64 / total as f64;
                match scores.iter_mut().find(|(c, s, _)| fold(c) == fold(&e.1) && fold(s) == fold(&e.2)) {
                    Some(x) => x.2 += share,
                    None => scores.push((e.1.clone(), e.2.clone(), share)),
                }
            }
        }
        scores.sort_by(|a, b| b.2.total_cmp(&a.2));
        let clear = match scores.as_slice() {
            [] => None,
            [one] => (one.2 >= 0.6).then_some(one),
            [a, b, ..] => (a.2 >= 0.6 && a.2 >= b.2 * 1.5).then_some(a),
        };
        let pick = clear.map(|(c, s, _)| (c.clone(), s.clone())).or_else(|| {
            known_terms().into_iter().find(|(k, _, _)| ws.iter().any(|w| w == k)).map(|(_, c, s)| (c.to_string(), s.to_string()))
        });
        if let Some((category, sub)) = pick {
            out.push(Suggestion { id: p.id, name: p.produs.clone(), category, sub });
        }
    }
    out
}

// ---------- rezumatul unei locații, pentru etichetă

/// Ce e într-o locație, pe subcategorii (sau categorii, pentru lucrurile fără subcategorie), cu numărul de bucăți,
/// de la cele mai multe la cele mai puține. Lucrurile fără categorie intră la „Altele”.
pub fn location_summary(products: &[Product], location: &str) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for p in products.iter().filter(|p| fold(p.cutie.trim()) == fold(location.trim())) {
        // un lucru cu mai multe subcategorii se numără la fiecare dintre ele
        let mut keys = subcategories(&p.subcategorie);
        if keys.is_empty() {
            keys.push(if p.categorie.trim().is_empty() { t("Altele", "Other").to_string() } else { p.categorie.trim().to_string() });
        }
        for key in keys {
            match out.iter_mut().find(|(k, _)| fold(k) == fold(&key)) {
                Some(e) => e.1 += p.cantitate.max(1),
                None => out.push((key, p.cantitate.max(1))),
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| fold(&a.0).cmp(&fold(&b.0))));
    out
}

/// Rezumatul unei categorii pentru eticheta ei: câte bucăți are fiecare subcategorie; lucrurile fără subcategorie
/// apar cu numele lor. Cele mai multe întâi.
pub fn category_summary(products: &[Product], category: &str) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for p in products.iter().filter(|p| fold(p.categorie.trim()) == fold(category.trim())) {
        let mut keys = subcategories(&p.subcategorie);
        if keys.is_empty() {
            keys.push(p.produs.trim().to_string());
        }
        for key in keys {
            match out.iter_mut().find(|(k, _)| fold(k) == fold(&key)) {
                Some(e) => e.1 += p.cantitate.max(1),
                None => out.push((key, p.cantitate.max(1))),
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| fold(&a.0).cmp(&fold(&b.0))));
    out
}

/// Valorile dintr-un câmp ale lucrurilor alese, fără repetări, cele mai dese întâi, despărțite prin virgulă.
fn distinct(products: &[Product], keep: impl Fn(&Product) -> bool, value: impl Fn(&Product) -> &str) -> String {
    let mut out: Vec<(String, usize)> = Vec::new();
    for p in products.iter().filter(|p| keep(p)) {
        let v = value(p).trim();
        if v.is_empty() {
            continue;
        }
        match out.iter_mut().find(|(k, _)| fold(k) == fold(v)) {
            Some(e) => e.1 += 1,
            None => out.push((v.to_string(), 1)),
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| fold(&a.0).cmp(&fold(&b.0))));
    out.into_iter().map(|(k, _)| k).collect::<Vec<_>>().join(", ")
}

/// Rândul mic de pe eticheta unei locații: categoriile lucrurilor din ea.
pub fn categories_in(products: &[Product], location: &str) -> String {
    distinct(products, |p| fold(p.cutie.trim()) == fold(location.trim()), |p| p.categorie.as_str())
}

/// Rândul mic de pe eticheta unei categorii: locațiile în care sunt lucrurile ei (gol dacă n-au locație).
pub fn locations_in(products: &[Product], category: &str) -> String {
    distinct(products, |p| fold(p.categorie.trim()) == fold(category.trim()), |p| p.cutie.as_str())
}

/// Cel mult atâtea rânduri în codul QR; restul se adună într-un rând „și încă …”, ca un cod să rămână ușor de citit.
pub const QR_LINES: usize = 12;

/// Cel mult atâtea litere are un rând din codul QR.
pub const QR_NAME: usize = 28;

/// Textul din codul QR: numele locației, descrierea ei (dacă are), apoi câte un rând pentru fiecare fel de lucruri.
/// Se citește cu orice telefon, fără aplicație și fără internet.
pub fn qr_text(location: &str, description: &str, summary: &[(String, u32)]) -> String {
    let mut lines = vec![location.trim().to_string()];
    if !description.trim().is_empty() {
        lines.push(description.trim().to_string());
    }
    for (k, n) in summary.iter().take(QR_LINES) {
        // numele lungi se scurtează, ca un cod cu multe rânduri să rămână ușor de citit de telefon
        let k = k.trim();
        let k = if k.chars().count() > QR_NAME { format!("{}…", k.chars().take(QR_NAME - 1).collect::<String>().trim_end()) } else { k.to_string() };
        lines.push(format!("{k} ({n})"));
    }
    if summary.len() > QR_LINES {
        let rest: u32 = summary[QR_LINES..].iter().map(|e| e.1).sum();
        lines.push(match (crate::i18n::ro(), rest) {
            (true, 1) => "și încă o bucată".to_string(),
            // „de” după 0 și după 20-99 din ultimele două cifre: 20 de, 120 de; nu după 2-19 sau 101-119
            (true, n) if n % 100 == 0 || n % 100 >= 20 => format!("și încă {n} de bucăți"),
            (true, n) => format!("și încă {n} bucăți"),
            (false, n) => format!("and {n} more"),
        });
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: u64, name: &str, loc: &str, cat: &str, sub: &str) -> Product {
        Product { id, produs: name.into(), cutie: loc.into(), categorie: cat.into(), subcategorie: sub.into(), cantitate: 1, ..Default::default() }
    }

    #[test]
    fn typos_are_found_but_other_numbers_are_not() {
        assert!(look_alike("Curtia 02", "Cutia 02"));
        assert!(look_alike("Cutia 2", "Cutia 02"));
        assert!(look_alike("Sertarul biroului", "Sertaru biroului"));
        assert!(!look_alike("Cutia 1", "Cutia 2"));
        assert!(!look_alike("Cutia 02", "Cutia 20"));
        assert!(!look_alike("Raft", "Rafturi mari"));
        assert!(!look_alike("Cutia 1", "cutia 1")); // e deja aceeași locație
    }

    #[test]
    fn the_smaller_location_goes_into_the_bigger_one() {
        let mut l: Vec<Product> = (1..=5).map(|i| p(i, "HDD", "Cutia 02", "", "")).collect();
        l.push(p(9, "SSD", "Curtia 02", "", ""));
        l.push(p(10, "Mouse", "Cutia 04", "", ""));
        l.push(p(11, "Tastatură", "Curtia 04", "", ""));
        let m = similar_locations(&l);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].from.as_str(), m[0].into.as_str(), m[0].from_count, m[0].into_count), ("Curtia 02", "Cutia 02", 1, 5));
        // la egalitate: prima alfabetic rămâne
        assert_eq!((m[1].from.as_str(), m[1].into.as_str()), ("Cutia 04", "Curtia 04"));
    }

    #[test]
    fn categories_are_learned_from_the_list() {
        let l = vec![
            p(1, "SSD Samsung 870", "", "Componente", "SSD-uri"),
            p(2, "SSD Crucial MX500", "", "Componente", "SSD-uri"),
            p(3, "Cablu HDMI 2 m", "", "Cabluri", "HDMI"),
            p(4, "SSD Kingston A400", "", "", ""),
            p(5, "Ceva necunoscut", "", "", ""),
            p(6, "Cablu HDMI lung", "", "", ""),
        ];
        let s = category_suggestions(&l);
        assert_eq!(s.iter().map(|x| (x.id, x.category.as_str(), x.sub.as_str())).collect::<Vec<_>>(), [(4, "Componente", "SSD-uri"), (6, "Cabluri", "HDMI")]);
    }

    #[test]
    fn box_names_written_as_categories_are_found_and_not_learned() {
        let l = vec![
            p(1, "SSD Samsung", "Cutia 02", "Cutia 02", ""),
            p(2, "SSD Crucial", "", "cutia 02", ""),
            p(3, "HDD WD", "Cutia 02", "Componente", "HDD-uri"),
            p(4, "SSD Kingston", "Cutia 01", "", ""),
        ];
        let m = categories_that_are_locations(&l);
        assert_eq!(m.iter().map(|x| x.id).collect::<Vec<_>>(), [1, 2]);
        // „Cutia 02” nu e propusă drept categorie pentru alt SSD; rămân termenii obișnuiți
        let s = category_suggestions(&l);
        assert_eq!(s.iter().find(|x| x.id == 4).map(|x| x.category.as_str()), Some(t("Componente", "Components")));
    }

    #[test]
    fn an_item_with_several_subcategories_counts_under_each() {
        let l = vec![p(1, "SSD NVMe", "Cutia 1", "Componente", "SSD-uri, NVMe"), p(2, "SSD SATA", "Cutia 1", "Componente", "SSD-uri")];
        assert_eq!(location_summary(&l, "Cutia 1"), [("SSD-uri".to_string(), 2), ("NVMe".to_string(), 1)]);
    }

    #[test]
    fn known_terms_help_an_empty_list() {
        let s = category_suggestions(&[p(1, "Router TP-Link", "", "", ""), p(2, "Mouse Logitech", "", "", "")]);
        assert_eq!(s.len(), 2);
        assert!(s.iter().all(|x| !x.category.is_empty()));
    }

    #[test]
    fn the_label_sums_pieces_by_kind() {
        let mut l = vec![p(1, "HDD a", "Cutia 1", "Componente", "HDD-uri"), p(2, "HDD b", "cutia 1", "Componente", "HDD-uri"), p(3, "Cablu", "Cutia 1", "Cabluri", ""), p(4, "Alt", "Cutia 2", "", "")];
        l[0].cantitate = 3;
        let s = location_summary(&l, "Cutia 1");
        assert_eq!(s, [("HDD-uri".to_string(), 4), ("Cabluri".to_string(), 1)]);
        assert_eq!(qr_text("Cutia 1", "", &s), "Cutia 1\nHDD-uri (4)\nCabluri (1)");
        let list = vec![p(1, "WD Blue", "", "Stocare", "HDD"), p(2, "Seagate", "", "Stocare", "HDD"), p(3, "Samsung 860", "", "Stocare", "SSD"), p(4, "Stick 32 GB", "", "Stocare", ""), p(5, "Mouse", "", "Periferice", "")];
        let names = |v: Vec<(String, u32)>| v.into_iter().map(|(k, n)| format!("{k} ({n})")).collect::<Vec<_>>();
        assert_eq!(names(category_summary(&list, "stocare")), ["HDD (2)", "SSD (1)", "Stick 32 GB (1)"]);
        assert_eq!(names(category_summary(&list, "Periferice")), ["Mouse (1)"]);
        assert_eq!(locations_in(&list, "Stocare"), "");
        let placed = vec![p(1, "WD", "Cutia 2", "Stocare", "HDD"), p(2, "SSD", "Cutia 1", "Stocare", ""), p(3, "Seagate", "Cutia 2", "Stocare", ""), p(4, "Mouse", "Cutia 1", "Periferice", "")];
        assert_eq!(locations_in(&placed, "stocare"), "Cutia 2, Cutia 1");
        assert_eq!(categories_in(&placed, "Cutia 1"), "Periferice, Stocare");
        let long = vec![("Cablu ethernet Cat 8 ARISKEEN 20 metri, 40 Gbps".to_string(), 1)];
        assert_eq!(qr_text("Cabluri", "", &long), "Cabluri\nCablu ethernet Cat 8 ARISKE… (1)");
        assert_eq!(qr_text("Cutia 1", " piese vechi ", &s[..1]), "Cutia 1\npiese vechi\nHDD-uri (4)");
    }
}
