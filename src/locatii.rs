//! Descrierile locațiilor, scrise de mână („Cutia 01: piese de laptop vechi”). Stau în locations.json, lângă
//! products.json, ca lista să rămână în forma ei de până acum. Numele se potrivesc fără diacritice și litere mari.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::product::fold;

pub const FILE: &str = "locations.json";

pub struct Descriptions {
    path: PathBuf,
    map: BTreeMap<String, String>,
    /// Ultima salvare care n-a reușit, până o arată fereastra.
    save_error: std::cell::Cell<Option<std::io::Error>>,
}

impl Descriptions {
    pub fn load(path: PathBuf) -> Self {
        let map = fs::read(&path).ok().map(|b| parse(&b)).unwrap_or_default();
        Self { path, map, save_error: std::cell::Cell::new(None) }
    }

    fn save(&self) {
        let tmp = self.path.with_extension("json.tmp");
        let saved = if self.map.is_empty() {
            match fs::remove_file(&self.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            fs::File::create(&tmp)
                .and_then(|mut f| {
                    std::io::Write::write_all(&mut f, &to_json(&self.map))?;
                    f.sync_all()
                })
                .and_then(|()| fs::rename(&tmp, &self.path))
        };
        if let Err(e) = saved {
            let _ = fs::remove_file(&tmp);
            self.save_error.set(Some(e));
        }
    }

    /// Eroarea ultimei salvări nereușite, o singură dată (apoi se uită).
    pub fn take_save_error(&self) -> Option<std::io::Error> {
        self.save_error.take()
    }

    fn key(&self, location: &str) -> Option<String> {
        let f = fold(location.trim());
        self.map.keys().find(|k| fold(k) == f).cloned()
    }

    pub fn get(&self, location: &str) -> Option<&str> {
        self.key(location).and_then(|k| self.map.get(&k)).map(String::as_str)
    }

    /// Pune descrierea unei locații; un text gol o șterge.
    pub fn set(&mut self, location: &str, text: &str) {
        if let Some(k) = self.key(location) {
            self.map.remove(&k);
        }
        let text = text.trim();
        if !text.is_empty() && !location.trim().is_empty() {
            self.map.insert(location.trim().to_string(), text.to_string());
        }
        self.save();
    }

    /// La redenumire (sau unire), descrierea merge cu locația. Dacă noua locație are deja una, rămâne a ei.
    pub fn rename(&mut self, old: &str, new: &str) {
        let Some(k) = self.key(old) else { return };
        let text = self.map.remove(&k).unwrap_or_default();
        if self.get(new).is_none() {
            self.map.insert(new.trim().to_string(), text);
        }
        self.save();
    }

    pub fn all(&self) -> BTreeMap<String, String> {
        self.map.clone()
    }

    pub fn replace_all(&mut self, map: BTreeMap<String, String>) {
        self.map = map;
        self.save();
    }

    /// Adaugă descrierile venite dintr-un import, doar la locațiile care n-au încă una.
    pub fn add_missing(&mut self, incoming: BTreeMap<String, String>) {
        let mut changed = false;
        for (l, d) in incoming {
            if self.get(&l).is_none() && !d.trim().is_empty() {
                self.map.insert(l.trim().to_string(), d.trim().to_string());
                changed = true;
            }
        }
        if changed {
            self.save();
        }
    }
}

pub fn parse(bytes: &[u8]) -> BTreeMap<String, String> {
    serde_json::from_slice(bytes).unwrap_or_default()
}

pub fn to_json(map: &BTreeMap<String, String>) -> Vec<u8> {
    serde_json::to_vec_pretty(map).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ratres-locatii-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d.join(FILE)
    }

    #[test]
    fn descriptions_follow_the_location_and_survive_a_reload() {
        let p = temp("rename");
        let mut d = Descriptions::load(p.clone());
        d.set("Cutia 01", "piese de laptop vechi");
        assert_eq!(d.get("cutia 01 "), Some("piese de laptop vechi"));
        d.set("Cutia 02", "memorii");
        d.rename("Cutia 01", "Raftul de sus");
        d.rename("Cutia 02", "Raftul de sus"); // are deja: rămâne a ei
        let d = Descriptions::load(p.clone());
        assert_eq!(d.get("Raftul de sus"), Some("piese de laptop vechi"));
        assert_eq!(d.get("Cutia 01"), None);
        assert_eq!(d.get("Cutia 02"), None);
        let mut d = d;
        d.set("Raftul de sus", " ");
        assert!(!p.exists());
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn imported_descriptions_do_not_overwrite() {
        let p = temp("import");
        let mut d = Descriptions::load(p.clone());
        d.set("Cutia 1", "a mea");
        d.add_missing(BTreeMap::from([("cutia 1".into(), "din fișier".into()), ("Pod".into(), "iarna".into())]));
        assert_eq!((d.get("Cutia 1"), d.get("pod")), (Some("a mea"), Some("iarna")));
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
