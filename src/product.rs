use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Product {
    // 0 = neatribuit încă; ProductManager::load atribuie id-uri unice reale (>0)
    // la prima încărcare. Existența id-ului evită confuzia index-in-lista-filtrată
    // vs. index-in-lista-completă întâlnită în versiunea Java la editare/ștergere
    // după o căutare.
    #[serde(default)]
    pub id: u64,
    pub cutie: String,
    pub produs: String,
    pub tag_uri: Vec<String>,
    pub cale_imagine: Option<String>,
}
