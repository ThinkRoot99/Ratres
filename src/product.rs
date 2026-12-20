use serde::{Deserialize, Serialize};

/// Un lucru din evidență. Numele câmpurilor din products.json rămân cele vechi (produs, cutie, tag_uri,
/// cale_imagine), ca fișierele de dinainte să se citească fără nicio schimbare; „cutie” e Locația.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Product {
    // 0 = neatribuit încă; ProductManager::load atribuie id-uri unice reale (>0) la prima încărcare.
    #[serde(default)]
    pub id: u64,
    /// Numele lucrului.
    pub produs: String,
    /// Locația: cutia, sertarul, raftul în care stă.
    #[serde(default)]
    pub cutie: String,
    #[serde(default)]
    pub tag_uri: Vec<String>,
    #[serde(default)]
    pub cale_imagine: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub categorie: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subcategorie: String,
    #[serde(default = "unu", skip_serializing_if = "este_unu")]
    pub cantitate: u32,
    /// Starea: "" (nespusă), "nou", "folosit", "defect", "de-reparat", "de-vandut".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stare: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

const fn unu() -> u32 {
    1
}

// serde cere semnătura `fn(&T) -> bool` la skip_serializing_if
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn este_unu(n: &u32) -> bool {
    *n == 1
}

/// Stările posibile, în ordinea din meniu: (cheia din fișier, română, engleză).
pub const STARI: [(&str, &str, &str); 6] = [
    ("", "Nespusă", "Not set"),
    ("nou", "Nou", "New"),
    ("folosit", "Folosit", "Used"),
    ("defect", "Defect", "Broken"),
    ("de-reparat", "De reparat", "To repair"),
    ("de-vandut", "De vândut", "To sell"),
];

impl Product {
    pub fn new_in(categorie: &str, subcategorie: &str) -> Self {
        Self { categorie: categorie.into(), subcategorie: subcategorie.into(), cantitate: 1, ..Default::default() }
    }
}

/// Textul fără diacritice și cu litere mici, pentru căutare („sertar” găsește „Sertăraș”).
/// Subcategoriile unui lucru: în câmp pot fi mai multe, despărțite prin virgulă („SSD-uri, NVMe”).
/// Fără spații în plus, fără goluri și fără repetări (nici cu altă scriere).
pub fn subcategories(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in s.split(',').map(str::trim).filter(|x| !x.is_empty()) {
        if !out.iter().any(|o| fold(o) == fold(part)) {
            out.push(part.to_string());
        }
    }
    out
}

pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'ă' | 'â' | 'á' | 'à' | 'ä' => 'a',
            'î' | 'í' | 'ï' => 'i',
            'ș' | 'ş' => 's',
            'ț' | 'ţ' => 't',
            'é' | 'è' | 'ë' => 'e',
            'ó' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}
