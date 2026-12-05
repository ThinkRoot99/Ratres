//! Limba: română dacă sistemul e în română, altfel engleză.

use std::sync::OnceLock;

pub fn ro() -> bool {
    static RO: OnceLock<bool> = OnceLock::new();
    *RO.get_or_init(|| {
        for var in ["RATRES_LIMBA", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(var)
                && !v.is_empty()
            {
                return v.starts_with("ro");
            }
        }
        false
    })
}

/// Textul în limba aleasă.
pub fn t(ro_text: &'static str, en_text: &'static str) -> &'static str {
    if ro() { ro_text } else { en_text }
}

/// Un text între ghilimele, după limbă: „așa” în română, "like this" în engleză.
pub fn quote(text: &str) -> String {
    if ro() { format!("„{text}”") } else { format!("\"{text}\"") }
}
