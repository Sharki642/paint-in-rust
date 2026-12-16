//! Systemschriften: Liste der Familien und Laden einer Schrift (mit Cache).
//! Die Datenbank wird beim ersten Zugriff einmalig aufgebaut.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use ab_glyph::FontVec;
use fontdb::{Database, Family, Query, Stretch, Style, Weight};

fn db() -> &'static Database {
    static DB: OnceLock<Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut d = Database::new();
        d.load_system_fonts();
        d
    })
}

/// Alle Schriftfamilien, alphabetisch.
pub fn families() -> &'static [String] {
    static FAM: OnceLock<Vec<String>> = OnceLock::new();
    FAM.get_or_init(|| {
        let mut v: Vec<String> = db().faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
        v.sort_by_key(|s| s.to_lowercase());
        v.dedup();
        v
    })
}

/// Bevorzugte Standardschrift (wie im Original Calibri, sonst eine verbreitete Sans).
pub fn default_family() -> String {
    const PREFERRED: [&str; 8] =
        ["Calibri", "Segoe UI", "Arial", "Liberation Sans", "DejaVu Sans", "Noto Sans", "Ubuntu", "Cantarell"];
    let fams = families();
    PREFERRED
        .iter()
        .find(|p| fams.iter().any(|f| f == *p))
        .map(|s| s.to_string())
        .or_else(|| fams.first().cloned())
        .unwrap_or_default()
}

type Key = (String, bool, bool);

/// Lädt eine Schrift. Fehlt Fett/Kursiv, wird der nächstbeste Schnitt genommen.
pub fn load(family: &str, bold: bool, italic: bool) -> Option<Arc<FontVec>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Option<Arc<FontVec>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = (family.to_string(), bold, italic);
    if let Some(f) = cache.lock().ok()?.get(&key) {
        return f.clone();
    }
    let fams = [Family::Name(family), Family::SansSerif];
    let q = Query {
        families: &fams,
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        stretch: Stretch::Normal,
        style: if italic { Style::Italic } else { Style::Normal },
    };
    let font = db()
        .query(&q)
        .and_then(|id| db().with_face_data(id, |data, idx| FontVec::try_from_vec_and_index(data.to_vec(), idx).ok()))
        .flatten()
        .map(Arc::new);
    cache.lock().ok()?.insert(key, font.clone());
    font
}
