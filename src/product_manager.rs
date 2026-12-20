use crate::product::{fold, Product};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct ProductManager {
    products: Vec<Product>,
    data_file: PathBuf,
    /// Ultima salvare care n-a reușit (disc plin, fără drept de scriere), până o arată fereastra.
    save_error: std::cell::Cell<Option<io::Error>>,
}

/// O bucată din textul în care se caută: un cuvânt sau un număr (cu zecimale: „2.5” și „2,5” sunt același număr).
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Num(String),
}

/// Taie textul (deja trecut prin `fold`) în cuvinte și numere: la spații și semne, și între litere și cifre
/// („ddr4” → „ddr”, „4”; „1tb” → „1”, „tb”). Virgula sau punctul dintre două cifre rămâne în număr.
fn tokens(s: &str) -> Vec<Tok> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let mut n = String::new();
            while i < chars.len() {
                let d = chars[i];
                if d.is_ascii_digit() {
                    n.push(d);
                } else if (d == '.' || d == ',') && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() && !n.contains('.') {
                    n.push('.');
                } else {
                    break;
                }
                i += 1;
            }
            out.push(Tok::Num(n));
        } else if c.is_alphanumeric() {
            let mut w = String::new();
            while i < chars.len() && chars[i].is_alphanumeric() && !chars[i].is_ascii_digit() {
                w.push(chars[i]);
                i += 1;
            }
            out.push(Tok::Word(w));
        } else {
            i += 1;
        }
    }
    out
}

/// Grupele căutării: fiecare cuvânt scris e o grupă („ddr4”, „usb-c”), iar un număr singur se lipește de
/// cuvântul care urmează („2 tb” se caută ca „2tb”).
fn phrases(words: &[String]) -> Vec<Vec<Tok>> {
    let mut out: Vec<Vec<Tok>> = Vec::new();
    let mut lipeste = false;
    for w in words {
        let t = tokens(w);
        if t.is_empty() {
            continue;
        }
        let only_num = t.len() == 1 && matches!(t[0], Tok::Num(_));
        match out.last_mut() {
            Some(prev) if lipeste && matches!(t[0], Tok::Word(_)) => prev.extend(t),
            _ => out.push(t),
        }
        lipeste = only_num;
    }
    out
}

/// „01” și „1” sunt același număr; „2.5” și „2.50” la fel.
fn same_number(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        let (int, frac) = s.split_once('.').unwrap_or((s, ""));
        let int = int.trim_start_matches('0');
        let frac = frac.trim_end_matches('0');
        (if int.is_empty() { "0" } else { int }).to_string() + if frac.is_empty() { "" } else { "." } + frac
    };
    norm(a) == norm(b)
}

/// Un cuvânt al locației, cu numerele scrise la fel („01” → „1”), ca „cutia 1” să fie „Cutia 01”.
fn key_word(w: &str) -> String {
    if w.chars().all(|c| c.is_ascii_digit()) { w.trim_start_matches('0').to_string().max("0".into()) } else { w.to_string() }
}

/// Numele unei locații, pregătit pentru comparat: fără diacritice, fără litere mari, cu numerele scrise la fel.
fn loc_key(s: &str) -> Vec<String> {
    fold(s.trim()).split_whitespace().map(key_word).collect()
}

/// O grupă se potrivește dacă apare la rând în text: cuvintele de la începutul unui cuvânt, numerele întregi.
fn matches_phrase(all: &[Tok], phrase: &[Tok]) -> bool {
    all.windows(phrase.len()).any(|w| {
        w.iter().zip(phrase).all(|(t, q)| match (t, q) {
            (Tok::Word(t), Tok::Word(q)) => t.starts_with(q.as_str()),
            (Tok::Num(t), Tok::Num(q)) => same_number(t, q),
            _ => false,
        })
    })
}

/// O schimbare pentru mai multe lucruri deodată: câmpurile care sunt `Some` se pun la toate (și gol, ca să golească),
/// etichetele din `add_tags` se adaugă la cele pe care le au deja.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BulkChange {
    pub categorie: Option<String>,
    pub subcategorie: Option<String>,
    pub cutie: Option<String>,
    pub stare: Option<String>,
    pub add_tags: Vec<String>,
}

impl BulkChange {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Pune schimbarea pe un lucru. Întoarce true dacă lucrul s-a schimbat.
    pub fn apply(&self, p: &mut Product) -> bool {
        let before = p.clone();
        if let Some(c) = &self.categorie {
            p.categorie = c.trim().to_string();
        }
        if let Some(s) = &self.subcategorie {
            p.subcategorie = crate::product::subcategories(s).join(", ");
        }
        if let Some(l) = &self.cutie {
            p.cutie = l.trim().to_string();
        }
        if let Some(st) = &self.stare {
            p.stare.clone_from(st);
        }
        for tag in self.add_tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            if !p.tag_uri.iter().any(|x| fold(x) == fold(tag)) {
                p.tag_uri.push(tag.to_string());
            }
        }
        *p != before
    }
}

impl ProductManager {
    pub fn new(data_file: PathBuf) -> Self {
        let mut manager = Self {
            products: Vec::new(),
            data_file,
            save_error: std::cell::Cell::new(None),
        };
        manager.load();
        manager
    }

    pub fn products(&self) -> &[Product] {
        &self.products
    }

    pub fn find_by_id(&self, id: u64) -> Option<&Product> {
        self.products.iter().find(|p| p.id == id)
    }

    pub fn add(&mut self, mut product: Product) {
        product.id = self.next_id();
        self.products.push(product);
        self.save();
    }

    pub fn update(&mut self, id: u64, mut updated: Product) {
        if let Some(pos) = self.products.iter().position(|p| p.id == id) {
            updated.id = id;
            self.products[pos] = updated;
            self.save();
        }
    }

    pub fn remove(&mut self, id: u64) {
        let before = self.products.len();
        self.products.retain(|p| p.id != id);
        if self.products.len() != before {
            self.save();
        }
    }

    /// Schimbă mai multe lucruri deodată și salvează o singură dată. Întoarce câte s-au schimbat.
    pub fn change_many(&mut self, ids: &[u64], change: &BulkChange) -> usize {
        let n = self.products.iter_mut().filter(|p| ids.contains(&p.id)).map(|p| change.apply(p)).filter(|&changed| changed).count();
        if n > 0 {
            self.save();
        }
        n
    }

    /// Șterge mai multe lucruri deodată și salvează o singură dată. Întoarce câte s-au șters.
    pub fn remove_many(&mut self, ids: &[u64]) -> usize {
        let before = self.products.len();
        self.products.retain(|p| !ids.contains(&p.id));
        let n = before - self.products.len();
        if n > 0 {
            self.save();
        }
        n
    }

    /// Face câte o copie a fiecărui lucru dat, cu `suffix` adăugat la nume (aceeași poză, aceleași câmpuri),
    /// și salvează o singură dată. Întoarce id-urile copiilor, în ordinea dată.
    pub fn duplicate(&mut self, ids: &[u64], suffix: &str) -> Vec<u64> {
        let copies: Vec<Product> = ids.iter().filter_map(|id| self.find_by_id(*id).cloned()).collect();
        let mut new_ids = Vec::new();
        for (id, mut p) in (self.next_id()..).zip(copies) {
            p.id = id;
            let name = p.produs.trim_end().to_string();
            p.produs = if name.is_empty() { suffix.trim().to_string() } else { format!("{name} {suffix}") };
            new_ids.push(id);
            self.products.push(p);
        }
        if !new_ids.is_empty() {
            self.save();
        }
        new_ids
    }

    /// Adaugă lucrurile importate, fiecare cu un id nou, și salvează o singură dată.
    pub fn add_many(&mut self, products: Vec<Product>) {
        for (id, mut p) in (self.next_id()..).zip(products) {
            p.id = id;
            self.products.push(p);
        }
        self.save();
    }

    /// Pune lista dată în locul celei de acum. Lucrurile fără id primesc unul; cele cu id (lista de dinainte,
    /// la Anulează) și-l păstrează.
    pub fn replace_all(&mut self, products: Vec<Product>) {
        self.products = Vec::new();
        let mut next = products.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        for mut p in products {
            if p.id == 0 {
                p.id = next;
                next += 1;
            }
            self.products.push(p);
        }
        self.save();
    }

    /// Mută toate lucrurile dintr-o locație în alta (aceeași fără diacritice și litere mari). Dacă noul nume e al unei
    /// locații existente, cele două se unesc. Întoarce câte lucruri s-au mutat.
    pub fn rename_location(&mut self, old: &str, new: &str) -> usize {
        let (old_f, new) = (fold(old.trim()), new.trim());
        let mut n = 0;
        for p in self.products.iter_mut().filter(|p| fold(p.cutie.trim()) == old_f) {
            p.cutie = new.to_string();
            n += 1;
        }
        if n > 0 {
            self.save();
        }
        n
    }

    /// Redenumește o categorie la toate lucrurile ei. Numele unei categorii existente le unește. Întoarce câte s-au schimbat.
    pub fn rename_category(&mut self, old: &str, new: &str) -> usize {
        let (old_f, new) = (fold(old.trim()), new.trim());
        let mut n = 0;
        for p in self.products.iter_mut().filter(|p| fold(p.categorie.trim()) == old_f) {
            p.categorie = new.to_string();
            n += 1;
        }
        if n > 0 {
            self.save();
        }
        n
    }

    /// Redenumește o subcategorie a unei categorii, la toate lucrurile care o au (și când au mai multe). Numele unei
    /// subcategorii existente le unește. Întoarce câte lucruri s-au schimbat.
    pub fn rename_subcategory(&mut self, category: &str, old: &str, new: &str) -> usize {
        let (cat_f, old_f, new) = (fold(category.trim()), fold(old.trim()), new.trim());
        let mut n = 0;
        for p in self.products.iter_mut().filter(|p| fold(p.categorie.trim()) == cat_f) {
            let subs = crate::product::subcategories(&p.subcategorie);
            if subs.iter().any(|s| fold(s) == old_f) {
                let renamed: Vec<String> = subs.into_iter().map(|s| if fold(&s) == old_f { new.to_string() } else { s }).collect();
                p.subcategorie = crate::product::subcategories(&renamed.join(",")).join(", ");
                n += 1;
            }
        }
        if n > 0 {
            self.save();
        }
        n
    }

    /// Categoria unui lucru era de fapt o locație: dacă lucrul n-are locație, o primește; categoria se golește
    /// (subcategoria, dacă era, urcă în locul ei).
    pub fn category_to_location(&mut self, id: u64) {
        if let Some(p) = self.products.iter_mut().find(|p| p.id == id) {
            if p.cutie.trim().is_empty() {
                p.cutie = p.categorie.trim().to_string();
            }
            p.categorie = std::mem::take(&mut p.subcategorie);
            self.save();
        }
    }

    /// Pune categoria și subcategoria unui lucru.
    pub fn set_category(&mut self, id: u64, category: &str, sub: &str) {
        if let Some(p) = self.products.iter_mut().find(|p| p.id == id) {
            p.categorie = category.to_string();
            p.subcategorie = sub.to_string();
            self.save();
        }
    }

    /// Pune înapoi un lucru șters (Anulează), cu același id.
    pub fn restore(&mut self, product: Product) {
        if self.find_by_id(product.id).is_none() {
            self.products.push(product);
            self.products.sort_by_key(|p| p.id);
            self.save();
        }
    }

    /// Caută fără diacritice și fără litere mari, în nume, locație, categorie, subcategorie, etichete și note.
    /// Mai multe cuvinte: lucrul trebuie să le aibă pe toate („ddr4 laptop”).
    /// Cuvintele se potrivesc de la începutul unui cuvânt („sertar” găsește „Sertăraș”, „ram” nu găsește „Programator”),
    /// numerele doar întregi („2” nu găsește „2.5” sau „250”), iar un număr urmat de unitate se caută împreună
    /// („2 tb”, „2tb” și „2 TB” sunt același lucru; „2 tb” nu găsește un disc de 1 TB de 2,5").
    /// Numele întreg al unei locații („cutia 2”) înseamnă chiar locația aceea: altfel „2” s-ar potrivi și cu „2 TB”.
    pub fn search(&self, query: &str) -> Vec<Product> {
        let mut words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
        let location = self.whole_location_in(&mut words);
        self.products
            .iter()
            .filter(|p| location.as_ref().is_none_or(|l| &loc_key(&p.cutie) == l))
            .filter(|p| {
                let all = tokens(&fold(&format!("{} {} {} {} {} {}", p.produs, p.cutie, p.categorie, p.subcategorie, p.tag_uri.join(" "), p.note)));
                phrases(&words).iter().all(|ph| matches_phrase(&all, ph))
            })
            .cloned()
            .collect()
    }

    /// Caută în cuvintele căutării, unul după altul, numele întreg al unei locații existente de cel puțin două cuvinte
    /// (cea mai lungă câștigă), îl scoate dintre cuvinte și îl întoarce. O locație dintr-un singur cuvânt („Sertar”)
    /// rămâne un cuvânt obișnuit, ca „sertar” să găsească în continuare și „Sertăraș” din altă cutie.
    fn whole_location_in(&self, words: &mut Vec<String>) -> Option<Vec<String>> {
        let mut best: Option<(usize, Vec<String>)> = None;
        for p in &self.products {
            let loc = loc_key(&p.cutie);
            if loc.len() < 2 || loc.len() > words.len() || best.as_ref().is_some_and(|(_, b)| b.len() >= loc.len()) {
                continue;
            }
            if let Some(start) = words.windows(loc.len()).position(|w| w.iter().map(|x| key_word(x)).eq(loc.iter().cloned())) {
                best = Some((start, loc));
            }
        }
        let (start, loc) = best?;
        words.drain(start..start + loc.len());
        Some(loc)
    }

    fn next_id(&self) -> u64 {
        self.products.iter().map(|p| p.id).max().unwrap_or(0) + 1
    }

    fn load(&mut self) {
        if let Some(products) = Self::read_products(&self.data_file) {
            self.finish_load(products);
            return;
        }

        // products.json lipsește sau e corupt (ex: scriere întreruptă de o
        // cădere de curent) -- încearcă backup-ul înainte să renunțăm la o
        // listă goală.
        let backup = Self::backup_path(&self.data_file);
        if let Some(products) = Self::read_products(&backup) {
            self.finish_load(products);
            self.save(); // restaurează imediat products.json din backup
            return;
        }

        self.products = Vec::new();
    }

    fn finish_load(&mut self, mut products: Vec<Product>) {
        // Atribuie id-uri unice produselor migrate din Java (care nu au id în JSON,
        // deci pornesc toate cu valoarea implicită 0).
        let mut next_id = products.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let mut changed = false;
        for p in &mut products {
            if p.id == 0 {
                p.id = next_id;
                next_id += 1;
                changed = true;
            }
        }

        self.products = products;
        if changed {
            self.save();
        }
    }

    fn read_products(path: &Path) -> Option<Vec<Product>> {
        if !path.exists() {
            return None;
        }
        let data = fs::read_to_string(path).ok()?;
        serde_json::from_str(&data).ok()
    }

    fn save(&self) {
        if let Err(e) = self.try_save() {
            self.save_error.set(Some(e));
        }
    }

    /// Eroarea ultimei salvări nereușite, o singură dată (apoi se uită).
    pub fn take_save_error(&self) -> Option<io::Error> {
        self.save_error.take()
    }

    fn try_save(&self) -> io::Result<()> {
        if let Some(parent) = self.data_file.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&self.products).map_err(io::Error::other)?;

        // Păstrează ultima versiune bună cunoscută înainte de suprascriere,
        // ca să existe din ce recupera dacă noua scriere ar fi întreruptă
        // sau dacă fișierul ar ajunge corupt.
        if self.data_file.exists() {
            let _ = fs::copy(&self.data_file, Self::backup_path(&self.data_file));
        }

        // Scriere atomică: scrie într-un fișier temporar, apoi redenumește
        // peste cel vechi. Redenumirea e atomică pe același sistem de
        // fișiere, deci products.json e mereu fie varianta veche completă,
        // fie cea nouă completă -- niciodată pe jumătate scris.
        let tmp_path = Self::tmp_path(&self.data_file);
        let written = fs::File::create(&tmp_path).and_then(|mut f| {
            io::Write::write_all(&mut f, json.as_bytes())?;
            // pe disc înainte de redenumire: după o pană de curent nu rămâne un fișier gol în locul listei
            f.sync_all()
        });
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
        fs::rename(&tmp_path, &self.data_file)
    }

    fn backup_path(data_file: &Path) -> PathBuf {
        let mut name = data_file.file_name().unwrap_or_default().to_os_string();
        name.push(".bak");
        data_file.with_file_name(name)
    }

    fn tmp_path(data_file: &Path) -> PathBuf {
        let mut name = data_file.file_name().unwrap_or_default().to_os_string();
        name.push(".tmp");
        data_file.with_file_name(name)
    }
}

/// Copiază imaginea aleasă în folderul "images" de lângă aplicație, astfel încât
/// produsele să rămână portabile între calculatoare. Port 1:1 al
/// ProductApp.copyImageToAppFolder din versiunea Java.
pub fn copy_image_to_app_folder(source_file: &Path, images_dir: &Path) -> io::Result<String> {
    fs::create_dir_all(images_dir)?;

    let name = source_file
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "calea pozei nu are nume de fișier"))?
        .to_string_lossy()
        .to_string();
    if let Some(parent) = source_file.parent()
        && parent.canonicalize().ok() == images_dir.canonicalize().ok()
    {
        return Ok(format!("images/{name}"));
    }

    let (base_name, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => (name[..dot].to_string(), name[dot..].to_string()),
        _ => (name.clone(), String::new()),
    };

    let mut dest_file = images_dir.join(&name);
    let mut counter = 1;
    while dest_file.exists() {
        dest_file = images_dir.join(format!("{base_name}_{counter}{extension}"));
        counter += 1;
    }

    fs::copy(source_file, &dest_file)?;
    Ok(format!("images/{}", dest_file.file_name().unwrap_or_default().to_string_lossy()))
}

/// Șterge fișierul vechi din images/ atunci când imaginea unui produs a fost
/// înlocuită sau eliminată la editare, dacă nu mai e folosit de alt produs.
/// Port 1:1 al ProductApp.deleteOrphanedImage din versiunea Java.
pub fn delete_orphaned_image(
    products: &[Product],
    old_image_path: Option<&str>,
    new_image_path: Option<&str>,
    base_dir: &Path,
) {
    let old_path = match old_image_path {
        Some(p) if !p.is_empty() => p,
        _ => return,
    };
    if old_image_path == new_image_path {
        return;
    }
    if !old_path.starts_with("images/") {
        return;
    }
    let still_used = products
        .iter()
        .any(|p| p.cale_imagine.as_deref() == Some(old_path));
    if !still_used {
        let _ = fs::remove_file(base_dir.join(old_path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_copies_every_field_with_a_new_id_and_a_marked_name() {
        let dir = temp_dir("duplicate");
        let mut m = ProductManager::new(dir.join("products.json"));
        let mut a = Product::new_in("Componente", "SSD-uri");
        a.produs = "SSD 1 TB".into();
        a.cutie = "Cutia 1".into();
        a.cantitate = 3;
        a.tag_uri = vec!["sata".into()];
        a.cale_imagine = Some("images/ssd.png".into());
        m.add(a);
        m.add(Product::new_in("", ""));
        let ids: Vec<u64> = m.products().iter().map(|p| p.id).collect();
        let new = m.duplicate(&ids, "(copie)");
        assert_eq!(new.len(), 2);
        assert_eq!(m.products().len(), 4);
        let c = m.find_by_id(new[0]).unwrap();
        let o = m.find_by_id(ids[0]).unwrap();
        assert_eq!(c.produs, "SSD 1 TB (copie)");
        assert_eq!((&c.cutie, &c.categorie, &c.subcategorie, c.cantitate, &c.tag_uri, &c.cale_imagine), (&o.cutie, &o.categorie, &o.subcategorie, o.cantitate, &o.tag_uri, &o.cale_imagine));
        assert_eq!(m.find_by_id(new[1]).unwrap().produs, "(copie)");
        assert!(new.iter().all(|id| !ids.contains(id)));
        // salvat pe disc
        assert_eq!(ProductManager::new(dir.join("products.json")).products().len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn change_many_sets_only_the_given_fields_and_adds_tags() {
        let root = temp_dir("change_many");
        let mut m = ProductManager::new(root.join("products.json"));
        m.add(Product { produs: "HDD".into(), cutie: "Cutia 1".into(), categorie: "Stocare".into(), tag_uri: vec!["sata".into()], ..Default::default() });
        m.add(Product { produs: "SSD".into(), cutie: "Cutia 2".into(), categorie: "Stocare".into(), stare: "nou".into(), ..Default::default() });
        m.add(Product { produs: "Mouse".into(), cutie: "Raft".into(), ..Default::default() });
        let ids: Vec<u64> = m.products().iter().take(2).map(|p| p.id).collect();
        let change = BulkChange { cutie: Some(" Cutia 3 ".into()), add_tags: vec!["SATA".into(), "vechi".into()], ..Default::default() };
        assert_eq!(m.change_many(&ids, &change), 2);
        let p = m.products();
        assert_eq!((p[0].cutie.as_str(), p[1].cutie.as_str(), p[2].cutie.as_str()), ("Cutia 3", "Cutia 3", "Raft"));
        assert_eq!(p[0].tag_uri, ["sata", "vechi"]);
        assert_eq!(p[1].stare, "nou");
        assert_eq!(p[0].categorie, "Stocare");
        // aceeași schimbare din nou nu mai schimbă nimic
        assert_eq!(m.change_many(&ids, &change), 0);
        assert!(BulkChange::default().is_empty());
        assert_eq!(m.remove_many(&ids), 2);
        assert_eq!(ProductManager::new(root.join("products.json")).products().len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ratres_test_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_image_avoids_name_collisions() {
        let root = temp_dir("copy_collision");
        let images_dir = root.join("images");
        let source = root.join("foto.jpg");
        fs::write(&source, b"fake").unwrap();

        let p1 = copy_image_to_app_folder(&source, &images_dir).unwrap();
        assert_eq!(p1, "images/foto.jpg");
        assert!(images_dir.join("foto.jpg").exists());

        let p2 = copy_image_to_app_folder(&source, &images_dir).unwrap();
        assert_eq!(p2, "images/foto_1.jpg");
        assert!(images_dir.join("foto_1.jpg").exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reselecting_already_copied_image_does_not_duplicate() {
        let root = temp_dir("reselect");
        let images_dir = root.join("images");
        fs::create_dir_all(&images_dir).unwrap();
        let already_there = images_dir.join("x.jpg");
        fs::write(&already_there, b"fake").unwrap();

        let result = copy_image_to_app_folder(&already_there, &images_dir).unwrap();
        assert_eq!(result, "images/x.jpg");
        // nu trebuie sa apara x_1.jpg
        assert!(!images_dir.join("x_1.jpg").exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn orphaned_image_is_deleted_when_no_longer_used() {
        let root = temp_dir("orphan_delete");
        let images_dir = root.join("images");
        fs::create_dir_all(&images_dir).unwrap();
        fs::write(images_dir.join("old.jpg"), b"fake").unwrap();

        let products = vec![Product {
            id: 1,
            cutie: "C".into(),
            produs: "P".into(),
            tag_uri: vec![],
            cale_imagine: Some("images/new.jpg".to_string()),
            ..Default::default()
        }];

        delete_orphaned_image(
            &products,
            Some("images/old.jpg"),
            Some("images/new.jpg"),
            &root,
        );

        assert!(!root.join("images/old.jpg").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn image_still_used_by_another_product_is_not_deleted() {
        let root = temp_dir("orphan_keep");
        let images_dir = root.join("images");
        fs::create_dir_all(&images_dir).unwrap();
        fs::write(images_dir.join("shared.jpg"), b"fake").unwrap();

        let products = vec![Product {
            id: 2,
            cutie: "C2".into(),
            produs: "P2".into(),
            tag_uri: vec![],
            cale_imagine: Some("images/shared.jpg".to_string()),
            ..Default::default()
        }];

        delete_orphaned_image(
            &products,
            Some("images/shared.jpg"),
            None,
            &root,
        );

        assert!(root.join("images/shared.jpg").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn add_update_remove_and_search_roundtrip() {
        let root = temp_dir("crud");
        let data_file = root.join("products.json");
        let mut manager = ProductManager::new(data_file.clone());

        manager.add(Product {
            id: 0,
            cutie: "Cutia 1".into(),
            produs: "Seagate HDD".into(),
            tag_uri: vec!["hdd".into(), "seagate".into()],
            cale_imagine: None,
            ..Default::default()
        });
        assert_eq!(manager.products().len(), 1);
        let id = manager.products()[0].id;
        assert!(id > 0);

        let results = manager.search("seagate");
        assert_eq!(results.len(), 1);

        manager.update(
            id,
            Product {
                id: 0,
                cutie: "Cutia 2".into(),
                produs: "Samsung SSD".into(),
                tag_uri: vec!["ssd".into()],
                cale_imagine: None,
                ..Default::default()
            },
        );
        assert_eq!(manager.products()[0].produs, "Samsung SSD");
        assert_eq!(manager.products()[0].id, id, "id-ul trebuie sa ramana stabil dupa update");
        assert_eq!(manager.search("seagate").len(), 0);

        manager.remove(id);
        assert_eq!(manager.products().len(), 0);

        // reincarcare de pe disc trebuie sa reflecte starea finala (goala)
        let reloaded = ProductManager::new(data_file);
        assert_eq!(reloaded.products().len(), 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_failed_save_is_reported_once() {
        let dir = temp_dir("salvare_esuata");
        fs::create_dir_all(&dir).unwrap();
        // un fișier în locul dosarului: lista nu are unde să fie scrisă
        fs::write(dir.join("nu-e-dosar"), b"x").unwrap();
        let mut m = ProductManager::new(dir.join("nu-e-dosar/products.json"));
        assert!(m.take_save_error().is_none());
        m.add(Product::new_in("Componente", "SSD-uri"));
        assert!(m.take_save_error().is_some());
        assert!(m.take_save_error().is_none());
    }

    #[test]
    fn save_leaves_no_leftover_tmp_file_and_creates_backup() {
        let root = temp_dir("atomic_save");
        let data_file = root.join("products.json");
        let mut manager = ProductManager::new(data_file);

        manager.add(Product {
            id: 0,
            cutie: "C1".into(),
            produs: "Primul".into(),
            tag_uri: vec![],
            cale_imagine: None,
            ..Default::default()
        });
        // La primul add nu exista inca products.json, deci nu se creeaza backup.
        assert!(!root.join("products.json.bak").exists());
        assert!(!root.join("products.json.tmp").exists());

        manager.add(Product {
            id: 0,
            cutie: "C2".into(),
            produs: "Al doilea".into(),
            tag_uri: vec![],
            cale_imagine: None,
            ..Default::default()
        });
        // A doua salvare trebuie sa fi facut backup starii anterioare.
        assert!(root.join("products.json.bak").exists());
        assert!(!root.join("products.json.tmp").exists());

        let backup_content = fs::read_to_string(root.join("products.json.bak")).unwrap();
        let backup_products: Vec<Product> = serde_json::from_str(&backup_content).unwrap();
        assert_eq!(backup_products.len(), 1, "backup-ul trebuie sa reflecte starea DINAINTE de a doua salvare");
        assert_eq!(backup_products[0].produs, "Primul");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn corrupted_data_file_recovers_from_backup() {
        let root = temp_dir("recover_backup");
        let data_file = root.join("products.json");

        // Simuleaza o stare buna cunoscuta in backup...
        let good_products = vec![Product {
            id: 5,
            cutie: "C".into(),
            produs: "Salvat-anterior".into(),
            tag_uri: vec![],
            cale_imagine: None,
            ..Default::default()
        }];
        fs::write(
            root.join("products.json.bak"),
            serde_json::to_string_pretty(&good_products).unwrap(),
        )
        .unwrap();

        // ...si un products.json corupt (scriere intrerupta, ex: cadere de curent).
        fs::write(&data_file, "{ acest json nu e valid").unwrap();

        let manager = ProductManager::new(data_file.clone());
        assert_eq!(manager.products().len(), 1);
        assert_eq!(manager.products()[0].produs, "Salvat-anterior");

        // products.json trebuie restaurat automat cu date valide.
        let restored = fs::read_to_string(&data_file).unwrap();
        let restored_products: Vec<Product> = serde_json::from_str(&restored).unwrap();
        assert_eq!(restored_products.len(), 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn old_files_still_load_and_new_fields_have_defaults() {
        let root = temp_dir("compat");
        let data_file = root.join("products.json");
        fs::write(&data_file, r#"[{"id": 7, "cutie": "Cutia 02", "produs": "HDD 1TB", "tag_uri": ["hdd"], "cale_imagine": null}]"#).unwrap();
        let manager = ProductManager::new(data_file);
        let p = &manager.products()[0];
        assert_eq!((p.id, p.cantitate, p.categorie.as_str(), p.stare.as_str()), (7, 1, "", ""));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn search_ignores_diacritics_and_needs_every_word() {
        let root = temp_dir("search_fold");
        let mut manager = ProductManager::new(root.join("products.json"));
        manager.add(Product { produs: "Sertăraș cu șuruburi".into(), cutie: "Cutia 2".into(), categorie: "Unelte".into(), cantitate: 1, ..Default::default() });
        manager.add(Product { produs: "SSD NVMe 512GB".into(), cutie: "Cutia 2".into(), categorie: "Componente".into(), cantitate: 1, ..Default::default() });
        assert_eq!(manager.search("sertaras").len(), 1);
        assert_eq!(manager.search("SURUB").len(), 1);
        assert_eq!(manager.search("ssd cutia").len(), 1);
        assert_eq!(manager.search("cutia 2").len(), 2);
        assert_eq!(manager.search("ssd unelte").len(), 0);
        let gone = manager.products()[0].clone();
        manager.remove(gone.id);
        manager.restore(gone.clone());
        assert_eq!(manager.find_by_id(gone.id), Some(&gone));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn search_matches_word_starts_whole_numbers_and_number_with_unit() {
        let root = temp_dir("search_tok");
        let mut manager = ProductManager::new(root.join("products.json"));
        let add = |m: &mut ProductManager, produs: &str| m.add(Product { produs: produs.into(), cutie: "Cutia 1".into(), cantitate: 1, ..Default::default() });
        add(&mut manager, "HDD 2.5\" SATA - Seagate 1TB");
        add(&mut manager, "HDD 3,5\" WD Red 2 TB");
        add(&mut manager, "RAM DDR4 Corsair 16GB (2 x 8GB)");
        add(&mut manager, "Kit Programator CH341A");
        add(&mut manager, "Cablu ethernet Cat 8, 40 Gbps");
        add(&mut manager, "Adaptor USB-C la HDMI 4K");
        add(&mut manager, "Sertăraș cu șuruburi");
        let names = |v: Vec<Product>| { let mut n: Vec<String> = v.into_iter().map(|p| p.produs).collect(); n.sort(); n };
        assert_eq!(names(manager.search("2 tb")), ["HDD 3,5\" WD Red 2 TB"]);
        assert_eq!(names(manager.search("2TB")), ["HDD 3,5\" WD Red 2 TB"]);
        assert_eq!(names(manager.search("1tb")), ["HDD 2.5\" SATA - Seagate 1TB"]);
        assert_eq!(names(manager.search("ram")), ["RAM DDR4 Corsair 16GB (2 x 8GB)"]);
        assert_eq!(names(manager.search("8 gb")), ["RAM DDR4 Corsair 16GB (2 x 8GB)"]);
        assert_eq!(names(manager.search("2,5")), ["HDD 2.5\" SATA - Seagate 1TB"]);
        assert_eq!(names(manager.search("3.5")), ["HDD 3,5\" WD Red 2 TB"]);
        assert_eq!(names(manager.search("ddr")), ["RAM DDR4 Corsair 16GB (2 x 8GB)"]);
        assert_eq!(names(manager.search("ddr4")), ["RAM DDR4 Corsair 16GB (2 x 8GB)"]);
        assert_eq!(names(manager.search("usb c")), ["Adaptor USB-C la HDMI 4K"]);
        assert_eq!(names(manager.search("usb-c")), ["Adaptor USB-C la HDMI 4K"]);
        assert_eq!(names(manager.search("prog")), ["Kit Programator CH341A"]);
        assert_eq!(names(manager.search("surub")), ["Sertăraș cu șuruburi"]);
        assert_eq!(names(manager.search("hdd sea")), ["HDD 2.5\" SATA - Seagate 1TB"]);
        assert_eq!(manager.search("hdd").len(), 2);
        assert_eq!(manager.search("").len(), 7);
        add(&mut manager, "Mouse");
        let last = manager.products().last().unwrap().clone();
        manager.update(last.id, Product { cutie: "Cutia 01".into(), ..last });
        assert_eq!(names(manager.search("mouse cutia 1")), ["Mouse"]);
        assert_eq!(names(manager.search("2.50")), ["HDD 2.5\" SATA - Seagate 1TB"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn search_takes_a_whole_location_as_the_location() {
        let root = temp_dir("search_loc");
        let mut manager = ProductManager::new(root.join("products.json"));
        let add = |m: &mut ProductManager, produs: &str, cutie: &str| m.add(Product { produs: produs.into(), cutie: cutie.into(), cantitate: 1, ..Default::default() });
        add(&mut manager, "RAM DDR4 8 GB", "Cutia 2");
        add(&mut manager, "Router", "Cutia 2");
        add(&mut manager, "HDD WD Blue 2 TB", "Cutia 1");
        add(&mut manager, "SSD 250 GB", "Cutia 1");
        add(&mut manager, "Cablu HDMI 2 m", "Cutia 3");
        add(&mut manager, "Mouse", "Cutia 20");
        let names = |v: Vec<Product>| { let mut n: Vec<String> = v.into_iter().map(|p| p.produs).collect(); n.sort(); n };
        // „cutia 2” e o locație întreagă: doar ce e în ea, nu și „2 TB”, „250 GB”, „2 m” sau Cutia 20
        assert_eq!(names(manager.search("cutia 2")), ["RAM DDR4 8 GB", "Router"]);
        assert_eq!(names(manager.search("Cutia 2")), ["RAM DDR4 8 GB", "Router"]);
        assert_eq!(names(manager.search("ram cutia 2")), ["RAM DDR4 8 GB"]);
        assert_eq!(names(manager.search("cutia 2 ram")), ["RAM DDR4 8 GB"]);
        assert_eq!(names(manager.search("cutia 20")), ["Mouse"]);
        // fără o locație întreagă, căutarea rămâne cum era
        assert_eq!(manager.search("cutia").len(), 6);
        assert_eq!(names(manager.search("2 tb")), ["HDD WD Blue 2 TB"]);
        assert_eq!(names(manager.search("hdd cutia")), ["HDD WD Blue 2 TB"]);
        add(&mut manager, "Șurubelniță", "Sertar");
        add(&mut manager, "Sertăraș cu șuruburi", "Cutia 3");
        assert_eq!(names(manager.search("sertar")), ["Sertăraș cu șuruburi", "Șurubelniță"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn add_many_and_replace_all_give_ids_and_keep_the_old_ones_for_undo() {
        let root = temp_dir("import");
        let data_file = root.join("products.json");
        let mut manager = ProductManager::new(data_file.clone());
        manager.add(Product { produs: "Vechi".into(), cutie: "Cutia 1".into(), ..Default::default() });
        let before = manager.products().to_vec();
        manager.add_many(vec![
            Product { produs: "Nou 1".into(), ..Default::default() },
            Product { produs: "Nou 2".into(), ..Default::default() },
        ]);
        assert_eq!(manager.products().iter().map(|p| p.id).collect::<Vec<_>>(), [1, 2, 3]);
        manager.replace_all(vec![Product { produs: "Doar asta".into(), ..Default::default() }]);
        assert_eq!(manager.products().len(), 1);
        assert_eq!(manager.products()[0].id, 1);
        manager.replace_all(before.clone());
        assert_eq!(ProductManager::new(data_file).products(), before.as_slice());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn renaming_a_location_merges_it_into_an_existing_one() {
        let root = temp_dir("redenumire");
        let mut manager = ProductManager::new(root.join("products.json"));
        manager.add(Product { produs: "A".into(), cutie: "Curtia 02".into(), ..Default::default() });
        manager.add(Product { produs: "B".into(), cutie: "curtia 02 ".into(), ..Default::default() });
        manager.add(Product { produs: "C".into(), cutie: "Cutia 02".into(), ..Default::default() });
        assert_eq!(manager.rename_location("Curtia 02", "Cutia 02"), 2);
        assert!(manager.products().iter().all(|p| p.cutie == "Cutia 02"));
        manager.set_category(1, "Componente", "HDD-uri");
        assert_eq!(manager.find_by_id(1).unwrap().subcategorie, "HDD-uri");
        manager.set_category(2, "componente", "SSD-uri, HDD-uri");
        assert_eq!(manager.rename_category("Componente", "Piese"), 2);
        assert_eq!(manager.rename_subcategory("Piese", "hdd-uri", "SSD-uri"), 2);
        assert_eq!(manager.find_by_id(1).unwrap().subcategorie, "SSD-uri");
        assert_eq!(manager.find_by_id(2).unwrap().subcategorie, "SSD-uri");
        manager.add(Product { produs: "D".into(), categorie: "Cutia 02".into(), ..Default::default() });
        let d = manager.products().last().unwrap().id;
        manager.category_to_location(d);
        let d = manager.find_by_id(d).unwrap();
        assert_eq!((d.cutie.as_str(), d.categorie.as_str()), ("Cutia 02", ""));
        fs::remove_dir_all(&root).unwrap();
    }
}
