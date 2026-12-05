use crate::product::{fold, Product};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct ProductManager {
    products: Vec<Product>,
    data_file: PathBuf,
}

impl ProductManager {
    pub fn new(data_file: PathBuf) -> Self {
        let mut manager = ProductManager {
            products: Vec::new(),
            data_file,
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

    /// Adaugă lucrurile importate, fiecare cu un id nou, și salvează o singură dată.
    pub fn add_many(&mut self, products: Vec<Product>) {
        let mut next = self.next_id();
        for mut p in products {
            p.id = next;
            next += 1;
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
    /// Numele întreg al unei locații („cutia 2”) înseamnă chiar locația aceea: altfel „2” s-ar potrivi și cu „2 TB”.
    pub fn search(&self, query: &str) -> Vec<Product> {
        let mut words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
        let location = self.whole_location_in(&mut words);
        self.products
            .iter()
            .filter(|p| location.as_ref().is_none_or(|l| fold(p.cutie.trim()).split_whitespace().eq(l.iter().map(String::as_str))))
            .filter(|p| {
                let all = fold(&format!("{} {} {} {} {} {}", p.produs, p.cutie, p.categorie, p.subcategorie, p.tag_uri.join(" "), p.note));
                words.iter().all(|w| all.contains(w.as_str()))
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
            let loc: Vec<String> = fold(p.cutie.trim()).split_whitespace().map(str::to_string).collect();
            if loc.len() < 2 || loc.len() > words.len() || best.as_ref().is_some_and(|(_, b)| b.len() >= loc.len()) {
                continue;
            }
            if let Some(start) = words.windows(loc.len()).position(|w| w == loc.as_slice()) {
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
        for p in products.iter_mut() {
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
        if let Some(parent) = self.data_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let json = match serde_json::to_string_pretty(&self.products) {
            Ok(j) => j,
            Err(_) => return,
        };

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
        if fs::write(&tmp_path, &json).is_ok() {
            let _ = fs::rename(&tmp_path, &self.data_file);
        }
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

    if let Some(parent) = source_file.parent() {
        if parent.canonicalize().ok() == images_dir.canonicalize().ok() {
            let name = source_file.file_name().unwrap().to_string_lossy().to_string();
            return Ok(format!("images/{}", name));
        }
    }

    let name = source_file.file_name().unwrap().to_string_lossy().to_string();
    let (base_name, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => (name[..dot].to_string(), name[dot..].to_string()),
        _ => (name.clone(), String::new()),
    };

    let mut dest_file = images_dir.join(&name);
    let mut counter = 1;
    while dest_file.exists() {
        dest_file = images_dir.join(format!("{}_{}{}", base_name, counter, extension));
        counter += 1;
    }

    fs::copy(source_file, &dest_file)?;
    Ok(format!("images/{}", dest_file.file_name().unwrap().to_string_lossy()))
}

/// Șterge fișierul vechi din images/ atunci când imaginea unui produs a fost
/// înlocuită sau eliminată la editare, dacă nu mai e folosit de alt produs.
/// Port 1:1 al ProductApp.deleteOrphanedImage din versiunea Java.
pub fn delete_orphaned_image(
    products: &[Product],
    old_image_path: &Option<String>,
    new_image_path: &Option<String>,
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
        .any(|p| p.cale_imagine.as_deref() == Some(old_path.as_str()));
    if !still_used {
        let _ = fs::remove_file(base_dir.join(old_path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            &Some("images/old.jpg".to_string()),
            &Some("images/new.jpg".to_string()),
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
            &Some("images/shared.jpg".to_string()),
            &None,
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
    fn save_leaves_no_leftover_tmp_file_and_creates_backup() {
        let root = temp_dir("atomic_save");
        let data_file = root.join("products.json");
        let mut manager = ProductManager::new(data_file.clone());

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
        let manager = ProductManager::new(data_file.clone());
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
