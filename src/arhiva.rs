//! Exportul și importul listei.
//!
//! Arhiva Ratres e un ZIP obișnuit, fără compresie (pozele sunt deja comprimate): products.json și dosarul images/
//! cu pozele folosite. Se deschide cu orice program de arhive. Importul primește o astfel de arhivă sau un
//! products.json (de exemplu lista din RootStock), cu pozele din dosarul images/ de lângă el.
//! Tabelul (CSV) se exportă pentru LibreOffice sau Excel și se poate importa înapoi, ca și un tabel făcut de mână:
//! coloanele se recunosc după numele din primul rând (în română sau engleză), în orice ordine; doar „Nume” e obligatorie.

use crate::product::{Product, STARI};
use crate::product_manager::copy_image_to_app_folder;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

// ---------- ZIP fără compresie

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Scrie un ZIP cu fișierele date (nume, conținut), fără compresie. Numele sunt UTF-8.
fn write_zip(dest: &Path, files: &[(String, Vec<u8>)]) -> io::Result<()> {
    let tmp = dest.with_extension("zip.tmp");
    let mut out = io::BufWriter::new(fs::File::create(&tmp)?);
    let mut central = Vec::new();
    let mut offset: u32 = 0;
    let (time, date) = dos_now();
    let too_big = || io::Error::other("arhivă prea mare");
    let count = u16::try_from(files.len()).map_err(|_| io::Error::other("prea multe fișiere pentru o arhivă"))?;
    for (name, data) in files {
        let crc = crc32(data);
        let size = u32::try_from(data.len()).map_err(|_| io::Error::other("fișier prea mare"))?;
        let n = name.as_bytes();
        let n_len = u16::try_from(n.len()).map_err(|_| io::Error::other("nume de fișier prea lung"))?;
        // antetul local
        let mut h = Vec::with_capacity(30 + n.len());
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        h.extend_from_slice(&20u16.to_le_bytes()); // versiunea necesară
        h.extend_from_slice(&0x0800u16.to_le_bytes()); // numele în UTF-8
        h.extend_from_slice(&0u16.to_le_bytes()); // fără compresie
        h.extend_from_slice(&time.to_le_bytes());
        h.extend_from_slice(&date.to_le_bytes());
        h.extend_from_slice(&crc.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&n_len.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(n);
        out.write_all(&h)?;
        out.write_all(data)?;
        // intrarea din cuprins
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&time.to_le_bytes());
        central.extend_from_slice(&date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&n_len.to_le_bytes());
        central.extend_from_slice(&[0; 12]); // extra, comentariu, disc, atribute interne, atribute externe
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(n);
        offset = u32::try_from(h.len() + data.len()).ok().and_then(|l| offset.checked_add(l)).ok_or_else(too_big)?;
    }
    out.write_all(&central)?;
    let mut end = Vec::with_capacity(22);
    end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    end.extend_from_slice(&[0; 4]);
    let central_len = u32::try_from(central.len()).map_err(|_| too_big())?;
    offset.checked_add(central_len).ok_or_else(too_big)?;
    end.extend_from_slice(&count.to_le_bytes());
    end.extend_from_slice(&count.to_le_bytes());
    end.extend_from_slice(&central_len.to_le_bytes());
    end.extend_from_slice(&offset.to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    out.write_all(&end)?;
    out.flush()?;
    drop(out);
    fs::rename(&tmp, dest)
}

fn dos_now() -> (u16, u16) {
    let now = gtk::glib::DateTime::now_local().ok();
    match now {
        Some(d) => (
            ((d.hour() as u16) << 11) | ((d.minute() as u16) << 5) | (d.second() as u16 / 2),
            (((d.year() - 1980).max(0) as u16) << 9) | ((d.month() as u16) << 5) | d.day_of_month() as u16,
        ),
        None => (0, 0x21),
    }
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// Citește fișierele dintr-un ZIP fără compresie (cum le scrie Ratres). Dosarele se sar.
fn read_zip(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, ImportError> {
    let bad = || ImportError::NotAnArchive;
    // sfârșitul cuprinsului: căutat de la coadă (poate urma un comentariu)
    let start = bytes.len().saturating_sub(22 + 65_535);
    let eocd = (start..bytes.len().saturating_sub(21)).rev().find(|&i| u32_at(bytes, i) == Some(0x0605_4b50)).ok_or_else(bad)?;
    let count = u16_at(bytes, eocd + 10).ok_or_else(bad)? as usize;
    let mut p = u32_at(bytes, eocd + 16).ok_or_else(bad)? as usize;
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(bytes, p) != Some(0x0201_4b50) {
            return Err(bad());
        }
        let method = u16_at(bytes, p + 10).ok_or_else(bad)?;
        let size = u32_at(bytes, p + 20).ok_or_else(bad)? as usize;
        let name_len = u16_at(bytes, p + 28).ok_or_else(bad)? as usize;
        let extra_len = u16_at(bytes, p + 30).ok_or_else(bad)? as usize;
        let comment_len = u16_at(bytes, p + 32).ok_or_else(bad)? as usize;
        let local = u32_at(bytes, p + 42).ok_or_else(bad)? as usize;
        let name = String::from_utf8_lossy(bytes.get(p + 46..p + 46 + name_len).ok_or_else(bad)?).replace('\\', "/");
        p += 46 + name_len + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        if method != 0 {
            return Err(ImportError::Compressed);
        }
        if u32_at(bytes, local) != Some(0x0403_4b50) {
            return Err(bad());
        }
        let data_at = local + 30 + u16_at(bytes, local + 26).ok_or_else(bad)? as usize + u16_at(bytes, local + 28).ok_or_else(bad)? as usize;
        files.push((name, bytes.get(data_at..data_at + size).ok_or_else(bad)?.to_vec()));
    }
    Ok(files)
}

// ---------- exportul

/// Face arhiva: products.json și pozele folosite. Întoarce câte lucruri au intrat.
pub fn export_archive(base: &Path, products: &[Product], descriptions: &std::collections::BTreeMap<String, String>, dest: &Path) -> io::Result<usize> {
    let json = serde_json::to_vec_pretty(products).map_err(io::Error::other)?;
    let mut files = vec![("products.json".to_string(), json)];
    if !descriptions.is_empty() {
        files.push((crate::locatii::FILE.to_string(), crate::locatii::to_json(descriptions)));
    }
    let mut seen = std::collections::HashSet::new();
    for p in products {
        if let Some(rel) = p.cale_imagine.as_deref().filter(|r| r.starts_with("images/") && !r.contains(".."))
            && seen.insert(rel.to_string())
            && let Ok(data) = fs::read(base.join(rel))
        {
            files.push((rel.to_string(), data));
        }
    }
    write_zip(dest, &files)?;
    Ok(products.len())
}

/// Lista ca JSON, la fel ca products.json din ~/.ratres: fără poze, dar cu căile lor, ca un dosar images/ pus
/// lângă fișier să le aducă înapoi la import.
pub fn json(products: &[Product]) -> serde_json::Result<String> {
    serde_json::to_string_pretty(products)
}

fn csv_field(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Tabelul, cu antetul în limba aplicației. Începe cu BOM, ca Excel să citească diacriticele.
pub fn csv(products: &[Product], ro: bool) -> String {
    let head: [&str; 8] = if ro {
        ["Nume", "Categorie", "Subcategorie", "Locație", "Cantitate", "Stare", "Etichete", "Note"]
    } else {
        ["Name", "Category", "Subcategory", "Location", "Quantity", "State", "Tags", "Notes"]
    };
    let mut out = String::from("\u{feff}");
    out.push_str(&head.iter().map(|h| csv_field(h)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for p in products {
        let state = STARI.iter().find(|s| s.0 == p.stare).map_or("", |s| if ro { s.1 } else { s.2 });
        let state = if p.stare.is_empty() { "" } else { state };
        let row = [
            csv_field(&p.produs),
            csv_field(&p.categorie),
            csv_field(&p.subcategorie),
            csv_field(&p.cutie),
            p.cantitate.to_string(),
            csv_field(state),
            csv_field(&p.tag_uri.join(", ")),
            csv_field(&p.note),
        ];
        out.push_str(&row.join(","));
        out.push_str("\r\n");
    }
    out
}

// ---------- importul

#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Nici arhivă Ratres, nici products.json.
    NotAnArchive,
    /// Arhivă refăcută cu compresie de alt program.
    Compressed,
    /// Arhiva n-are products.json sau acesta nu se poate citi.
    NoList,
    /// Tabelul n-are coloana cu numele lucrului.
    CsvNoName,
    Io,
}

/// Citește lucrurile dintr-o arhivă Ratres sau dintr-un products.json și le pune pozele în images_dir.
/// Lucrurile întoarse n-au id (îl dă ProductManager la adăugare).
/// Descrierile locațiilor dintr-o arhivă Ratres (locations.json lângă products.json), sau din locations.json de
/// lângă un products.json importat. Lipsesc la tabele și la listele fără ele.
pub fn import_descriptions(src: &Path) -> std::collections::BTreeMap<String, String> {
    let Ok(bytes) = fs::read(src) else { return std::collections::BTreeMap::default() };
    if bytes.starts_with(b"PK") {
        let Ok(files) = read_zip(&bytes) else { return std::collections::BTreeMap::default() };
        let list = files.iter().filter(|(n, _)| n == "products.json" || n.ends_with("/products.json")).min_by_key(|(n, _)| n.matches('/').count());
        let Some((list, _)) = list else { return std::collections::BTreeMap::default() };
        let want = format!("{}{}", &list[..list.len() - "products.json".len()], crate::locatii::FILE);
        return files.iter().find(|(n, _)| *n == want).map(|(_, b)| crate::locatii::parse(b)).unwrap_or_default();
    }
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        let side = src.with_file_name(crate::locatii::FILE);
        if side != src {
            return fs::read(side).map(|b| crate::locatii::parse(&b)).unwrap_or_default();
        }
    }
    std::collections::BTreeMap::default()
}

pub fn import(src: &Path, images_dir: &Path) -> Result<Vec<Product>, ImportError> {
    let bytes = fs::read(src).map_err(|_| ImportError::Io)?;
    if bytes.starts_with(b"PK") {
        return import_zip(&bytes, images_dir);
    }
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        return import_csv(&String::from_utf8_lossy(&bytes));
    }
    let mut products: Vec<Product> = serde_json::from_slice(&bytes).map_err(|_| ImportError::NotAnArchive)?;
    let dir = src.parent().map(Path::to_path_buf).unwrap_or_default();
    for p in &mut products {
        p.id = 0;
        p.cale_imagine = p
            .cale_imagine
            .take()
            .filter(|r| is_safe_relative(r))
            .map(|r| dir.join(r))
            .filter(|f| f.is_file())
            .and_then(|f| copy_image_to_app_folder(&f, images_dir).ok());
    }
    Ok(products)
}

/// O cale de poză din listă: relativă și fără „..”, ca importul să nu poată copia fișiere din alte locuri.
fn is_safe_relative(r: &str) -> bool {
    let p = Path::new(r);
    !r.is_empty() && p.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir))
}

fn import_zip(bytes: &[u8], images_dir: &Path) -> Result<Vec<Product>, ImportError> {
    let files = read_zip(bytes)?;
    // products.json din rădăcină sau dintr-un singur dosar (dacă arhiva a fost refăcută cu un dosar în jur)
    let (list_name, list) = files
        .iter()
        .filter(|(n, _)| n == "products.json" || n.ends_with("/products.json"))
        .min_by_key(|(n, _)| n.matches('/').count())
        .ok_or(ImportError::NoList)?;
    let prefix = &list_name[..list_name.len() - "products.json".len()];
    let mut products: Vec<Product> = serde_json::from_slice(list).map_err(|_| ImportError::NoList)?;
    // dosarul de lucru stă lângă poze (în dosarul aplicației), nu în /tmp, unde alți utilizatori pot pune ceva înainte
    let tmp = images_dir.parent().unwrap_or(images_dir).join(".import-tmp");
    let _ = fs::remove_dir_all(&tmp);
    for p in &mut products {
        p.id = 0;
        let Some(rel) = p.cale_imagine.take().filter(|r| r.starts_with("images/") && is_safe_relative(r)) else { continue };
        let Some((_, data)) = files.iter().find(|(n, _)| *n == format!("{prefix}{rel}")) else { continue };
        let name = Path::new(&rel).file_name().map(PathBuf::from).unwrap_or_default();
        let staged = tmp.join(&name);
        if fs::create_dir_all(&tmp).is_ok() && fs::write(&staged, data).is_ok() {
            p.cale_imagine = copy_image_to_app_folder(&staged, images_dir).ok();
            let _ = fs::remove_file(&staged);
        }
    }
    let _ = fs::remove_dir_all(&tmp);
    Ok(products)
}

// ---------- importul din tabel

/// Desparte textul CSV în rânduri și câmpuri: ghilimele duble, ghilimele dublate în interior, rânduri noi în câmpuri.
fn parse_csv(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == sep {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|f| !f.trim().is_empty()));
    rows
}

/// Ce coloană e ce: după numele din antet, fără diacritice și fără litere mari, în română sau engleză.
fn column_of(header: &str) -> Option<usize> {
    let h = crate::product::fold(header.trim());
    let names: [&[&str]; 8] = [
        &["nume", "name", "lucru", "item", "produs", "denumire"],
        &["categorie", "category"],
        &["subcategorie", "subcategory"],
        &["locatie", "location", "cutie", "box", "loc", "place"],
        &["cantitate", "quantity", "buc", "buc.", "bucati", "qty", "count"],
        &["stare", "state", "status", "condition"],
        &["etichete", "tags", "eticheta", "tag"],
        &["note", "notes", "nota", "observatii", "comments"],
    ];
    names.iter().position(|n| n.contains(&h.as_str()))
}

/// Starea din tabel: cheia din fișier sau numele din meniu, în română sau engleză; altceva rămâne nespus.
fn state_of(text: &str) -> String {
    let f = crate::product::fold(text.trim());
    STARI
        .iter()
        .find(|s| !s.0.is_empty() && (f == s.0 || f == crate::product::fold(s.1) || f == crate::product::fold(s.2)))
        .map(|s| s.0.to_string())
        .unwrap_or_default()
}

fn import_csv(text: &str) -> Result<Vec<Product>, ImportError> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let sep = [';', ',', '\t'].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap_or(',');
    let mut rows = parse_csv(text, sep).into_iter();
    let header = rows.next().ok_or(ImportError::CsvNoName)?;
    let cols: Vec<Option<usize>> = header.iter().map(|h| column_of(h)).collect();
    if !cols.contains(&Some(0)) {
        return Err(ImportError::CsvNoName);
    }
    let mut products = Vec::new();
    for row in rows {
        let mut p = Product { cantitate: 1, ..Default::default() };
        for (i, value) in row.iter().enumerate() {
            let v = value.trim();
            match cols.get(i).copied().flatten() {
                Some(0) => p.produs = v.to_string(),
                Some(1) => p.categorie = v.to_string(),
                Some(2) => p.subcategorie = v.to_string(),
                Some(3) => p.cutie = v.to_string(),
                Some(4) => p.cantitate = v.parse::<u32>().ok().filter(|n| *n > 0).unwrap_or(1),
                Some(5) => p.stare = state_of(v),
                Some(6) => p.tag_uri = v.split([',', ';']).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
                Some(7) => p.note = value.trim_end().to_string(),
                _ => {}
            }
        }
        if !p.produs.is_empty() {
            products.push(p);
        }
    }
    Ok(products)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ratres_arhiva_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn item(name: &str, loc: &str, img: Option<&str>) -> Product {
        Product { id: 7, produs: name.into(), cutie: loc.into(), cale_imagine: img.map(Into::into), cantitate: 2, stare: "nou".into(), ..Default::default() }
    }

    #[test]
    fn crc32_matches_the_standard() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn export_then_import_keeps_items_and_pictures() {
        let a = temp_dir("dus");
        fs::create_dir_all(a.join("images")).unwrap();
        fs::write(a.join("images/ssd.png"), b"poza ssd").unwrap();
        let list = vec![item("SSD", "Cutia 1", Some("images/ssd.png")), item("Cablu „HDMI”", "Sertar", None)];
        let zip = a.join("lista.zip");
        let descs = std::collections::BTreeMap::from([("Cutia 1".to_string(), "piese vechi".to_string())]);
        assert_eq!(export_archive(&a, &list, &descs, &zip).unwrap(), 2);
        assert_eq!(import_descriptions(&zip), descs);

        let b = temp_dir("intors");
        fs::create_dir_all(b.join("images")).unwrap();
        fs::write(b.join("images/ssd.png"), b"alta poza, deja acolo").unwrap();
        let got = import(&zip, &b.join("images")).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].produs, "SSD");
        assert_eq!(got[0].id, 0);
        assert_eq!(got[1].produs, "Cablu „HDMI”");
        // poza nu o suprascrie pe cea care era deja acolo
        let rel = got[0].cale_imagine.clone().unwrap();
        assert_ne!(rel, "images/ssd.png");
        assert_eq!(fs::read(b.join(&rel)).unwrap(), b"poza ssd");
        assert_eq!(fs::read(b.join("images/ssd.png")).unwrap(), b"alta poza, deja acolo");
        assert_eq!(got[1].cale_imagine, None);
    }

    #[test]
    fn a_list_cannot_point_its_pictures_outside_its_folder() {
        let a = temp_dir("cai_afara");
        fs::create_dir_all(a.join("lista")).unwrap();
        fs::write(a.join("secret.jpg"), b"nu se copiaza").unwrap();
        let abs = a.join("secret.jpg");
        let list = format!(r#"[{{"produs":"A","cale_imagine":"../secret.jpg"}},{{"produs":"B","cale_imagine":"{}"}}]"#, abs.display());
        fs::write(a.join("lista/products.json"), list).unwrap();
        let got = import(&a.join("lista/products.json"), &a.join("dest/images")).unwrap();
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|p| p.cale_imagine.is_none()));
        assert!(!a.join("dest/images/secret.jpg").exists());
    }

    #[test]
    fn safe_relative_paths() {
        assert!(is_safe_relative("images/a.jpg"));
        assert!(is_safe_relative("./images/a.jpg"));
        assert!(!is_safe_relative(""));
        assert!(!is_safe_relative("../a.jpg"));
        assert!(!is_safe_relative("images/../../a.jpg"));
        assert!(!is_safe_relative("/etc/hostname"));
    }

    #[test]
    fn imports_an_old_products_json_with_its_pictures() {
        let a = temp_dir("vechi");
        fs::create_dir_all(a.join("images")).unwrap();
        fs::write(a.join("images/hdd.jpg"), b"hdd").unwrap();
        fs::write(a.join("products.json"), r#"[{"produs":"HDD","cutie":"Cutia 02","tag_uri":["sata"],"cale_imagine":"images/hdd.jpg"},{"produs":"Mouse","cutie":"Raft","tag_uri":[],"cale_imagine":"images/lipsa.jpg"}]"#).unwrap();
        let b = temp_dir("vechi_dest");
        let got = import(&a.join("products.json"), &b.join("images")).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].cale_imagine.as_deref(), Some("images/hdd.jpg"));
        assert_eq!(fs::read(b.join("images/hdd.jpg")).unwrap(), b"hdd");
        assert_eq!(got[1].cale_imagine, None);
    }

    #[test]
    fn a_json_list_needs_only_the_names() {
        let a = temp_dir("json_minim");
        fs::write(a.join("l.json"), r#"[{"produs":"SSD"},{"produs":"Cablu","cutie":"Cutia 3","cantitate":4,"stare":"folosit"}]"#).unwrap();
        let got = import(&a.join("l.json"), &a.join("images")).unwrap();
        assert_eq!((got[0].produs.as_str(), got[0].cutie.as_str(), got[0].cantitate), ("SSD", "", 1));
        assert_eq!((got[1].cutie.as_str(), got[1].cantitate, got[1].stare.as_str()), ("Cutia 3", 4, "folosit"));
    }

    #[test]
    fn the_examples_in_the_docs_import_as_described() {
        let a = temp_dir("documentatie");
        let examples: [(&str, &str, usize); 6] = [
            ("t.csv", r"Nume;Locație
SSD Samsung 870 EVO 1 TB;Cutia 1
Cablu HDMI 2 m;Cutia 3", 2),
            ("t.csv", r#""Nume","Categorie","Subcategorie","Locație","Cantitate","Stare","Etichete","Note"
"SSD Samsung 870 EVO 1 TB","Componente","SSD-uri","Cutia 1",2,"Nou","sata, 2.5",""
"Cablu HDMI 2 m","Cabluri","HDMI","Cutia 3",4,"Folosit","","Unul are mufa slăbită.""#, 2),
            ("l.json", r#"[
  {
    "produs": "SSD Samsung 870 EVO 1 TB",
    "cutie": "Cutia 1",
    "categorie": "Componente",
    "subcategorie": "SSD-uri",
    "cantitate": 2,
    "stare": "nou",
    "tag_uri": ["sata", "2.5"],
    "note": "",
    "cale_imagine": "images/ssd.png"
  },
  {
    "produs": "Cablu HDMI 2 m",
    "cutie": "Cutia 3"
  }
]"#, 2),
            ("t.csv", r#"Name,Location
Samsung 870 EVO 1 TB SSD,Box 1
"HDMI cable, 2 m",Box 3"#, 2),
            ("t.csv", r#""Name","Category","Subcategory","Location","Quantity","State","Tags","Notes"
"Samsung 870 EVO 1 TB SSD","Components","SSDs","Box 1",2,"New","sata, 2.5",""
"HDMI cable, 2 m","Cables","HDMI","Box 3",4,"Used","","One has a loose plug.""#, 2),
            ("l.json", r#"[
  {
    "produs": "Samsung 870 EVO 1 TB SSD",
    "cutie": "Box 1",
    "categorie": "Components",
    "subcategorie": "SSDs",
    "cantitate": 2,
    "stare": "nou",
    "tag_uri": ["sata", "2.5"],
    "note": "",
    "cale_imagine": "images/ssd.png"
  },
  {
    "produs": "HDMI cable, 2 m",
    "cutie": "Box 3"
  }
]"#, 2),
        ];
        for (i, (file, text, n)) in examples.iter().enumerate() {
            let f = a.join(format!("{i}-{file}"));
            fs::write(&f, text).unwrap();
            let got = import(&f, &a.join("images")).unwrap();
            assert_eq!(got.len(), *n, "{file}");
            assert!(got.iter().all(|p| !p.produs.is_empty() && !p.cutie.is_empty()), "{file}");
        }
    }

    #[test]
    fn exported_json_imports_back() {
        let a = temp_dir("json_dus_intors");
        let mut p = item("SSD", "Cutia 1", None);
        p.id = 0;
        fs::write(a.join("l.json"), json(std::slice::from_ref(&p)).unwrap()).unwrap();
        assert_eq!(import(&a.join("l.json"), &a.join("images")).unwrap(), vec![p]);
    }

    #[test]
    fn rejects_what_is_not_a_list() {
        let a = temp_dir("rau");
        fs::write(a.join("x.txt"), "nu e listă").unwrap();
        assert_eq!(import(&a.join("x.txt"), &a.join("images")), Err(ImportError::NotAnArchive));
        write_zip(&a.join("gol.zip"), &[("altceva.txt".into(), b"x".to_vec())]).unwrap();
        assert_eq!(import(&a.join("gol.zip"), &a.join("images")), Err(ImportError::NoList));
    }

    #[test]
    fn imports_back_the_exported_csv() {
        let mut p = item("Cablu \"lung\", 2 m", "Cutia 3", None);
        p.id = 0;
        p.cale_imagine = None;
        p.categorie = "Cabluri".into();
        p.subcategorie = "HDMI".into();
        p.tag_uri = vec!["hdmi".into(), "2m".into()];
        p.note = "pe două rânduri\nal doilea".into();
        for ro in [true, false] {
            let a = temp_dir(if ro { "csv_ro" } else { "csv_en" });
            fs::write(a.join("lista.csv"), csv(std::slice::from_ref(&p), ro)).unwrap();
            assert_eq!(import(&a.join("lista.csv"), &a.join("images")).unwrap(), vec![p.clone()]);
        }
    }

    #[test]
    fn imports_a_hand_made_spreadsheet() {
        let a = temp_dir("csv_mana");
        // punct și virgulă (LibreOffice în română), coloane în altă ordine, una necunoscută, fără diacritice în antet
        fs::write(a.join("t.csv"), "Locatie;Nume;Pret;Stare;Buc.\nCutia 1;SSD 1 TB;300;folosit;2\n;;;;\nDebara;Bormașină;;De reparat;\nRaft;Mouse;;ceva;zero\n").unwrap();
        let got = import(&a.join("t.csv"), &a.join("images")).unwrap();
        assert_eq!(got.len(), 3);
        assert_eq!((got[0].produs.as_str(), got[0].cutie.as_str(), got[0].stare.as_str(), got[0].cantitate), ("SSD 1 TB", "Cutia 1", "folosit", 2));
        assert_eq!((got[1].stare.as_str(), got[1].cantitate), ("de-reparat", 1));
        assert_eq!((got[2].stare.as_str(), got[2].cantitate), ("", 1));
        fs::write(a.join("fara.csv"), "Locatie,Stare\nCutia 1,Nou\n").unwrap();
        assert_eq!(import(&a.join("fara.csv"), &a.join("images")), Err(ImportError::CsvNoName));
    }

    #[test]
    fn csv_quotes_and_translates_the_state() {
        let mut p = item("Cablu \"lung\", 2 m", "Cutia 3", None);
        p.tag_uri = vec!["hdmi".into(), "2m".into()];
        let ro = csv(std::slice::from_ref(&p), true);
        assert!(ro.starts_with("\u{feff}\"Nume\",\"Categorie\""));
        assert!(ro.contains("\"Cablu \"\"lung\"\", 2 m\",\"\",\"\",\"Cutia 3\",2,\"Nou\",\"hdmi, 2m\",\"\"\r\n"));
        assert!(csv(&[p], false).contains("\"New\""));
    }
}
