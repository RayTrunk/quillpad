//! Tastenkürzel: Schreibweise lesen und anzeigen, Abweichungen vom Standard, Zustand des Kürzelfensters.
//!
//! Ein Eintrag der Kürzeltabelle heißt wie seine Standardkombination („Ctrl+N“), Tabellenkürzel
//! mit dem Vorsatz „table:“. Gespeichert werden nur Abweichungen: Kennung → Kombination, „“ = keins.
use egui::{Key, Modifiers};
use std::cell::RefCell;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

/// Zustand des Kürzelfensters: welche Zeile gerade aufnimmt, eine offene Konfliktfrage, ein Hinweis.
#[derive(Default)]
pub struct KeysUi {
    pub recording: Option<String>,
    pub conflict: Option<Conflict>,
    pub note: Option<String>,
}

/// `keys` soll für `id` gelten, gehört aber schon zum Eintrag `other` (Kennung).
pub struct Conflict {
    pub id: String,
    pub keys: String,
    pub other: String,
}

#[derive(Debug)]
pub enum AssignError {
    /// Kürzel der Zwischenablage, nicht änderbar.
    Fixed,
    /// Die Kombination meldet das System als Ausschneiden, Kopieren oder Einfügen.
    Reserved,
    /// Ohne Strg oder Alt nur bei F-Tasten.
    NeedModifier,
    /// Kennung des Eintrags, dem die Kombination schon gehört.
    Conflict(String),
}

/// Liest die englische Schreibweise der Tabelle („Ctrl+Shift+Up“). Unbekanntes ergibt None.
pub fn parse(s: &str) -> Option<Combo> {
    let mut parts: Vec<&str> = s.split('+').collect();
    let name = parts.pop()?;
    let mut c = Combo { ctrl: false, shift: false, alt: false, key: key_from_name(name)? };
    for m in parts {
        let flag = match m {
            "Ctrl" => &mut c.ctrl,
            "Shift" => &mut c.shift,
            "Alt" => &mut c.alt,
            _ => return None,
        };
        if std::mem::replace(flag, true) {
            return None;
        }
    }
    Some(c)
}

fn key_from_name(name: &str) -> Option<Key> {
    match name {
        "Del" => Some(Key::Delete),
        "Ins" => Some(Key::Insert),
        "PgUp" => Some(Key::PageUp),
        "PgDn" => Some(Key::PageDown),
        "Esc" => Some(Key::Escape),
        "=" => Some(Key::Equals),
        "" => None,
        n => Key::from_name(n),
    }
}

/// Schreibweise der Tabelle; Reihenfolge Ctrl, Alt, Shift.
pub fn text(c: Combo) -> String {
    let mut s = String::new();
    for (on, m) in [(c.ctrl, "Ctrl+"), (c.alt, "Alt+"), (c.shift, "Shift+")] {
        if on {
            s.push_str(m);
        }
    }
    s.push_str(match c.key {
        Key::Delete => "Del",
        Key::Insert => "Ins",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDn",
        Key::Escape => "Esc",
        Key::Equals => "=",
        k => k.name(),
    });
    s
}

fn is_fkey(k: Key) -> bool {
    use Key::*;
    matches!(k, F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 | F13 | F14 | F15 | F16 | F17 | F18 | F19 | F20)
}

/// Ohne Strg/Alt nur F-Tasten, sonst ginge das Tippen kaputt.
fn modifier_ok(c: Combo) -> bool {
    c.ctrl || c.alt || is_fkey(c.key)
}

/// Kombination aus einem Tastendruck für die Aufnahme. Esc bricht ab und ergibt nie eine Kombination.
pub fn from_event(key: Key, m: Modifiers) -> Option<Combo> {
    let c = Combo { ctrl: m.ctrl || m.command, shift: m.shift, alt: m.alt, key };
    (key != Key::Escape && modifier_ok(c)).then_some(c)
}

/// Kombinationen, die egui als Ausschneiden, Kopieren oder Einfügen meldet, ohne Tastenereignis
/// (auch mit weiteren Umschalttasten). Strg+Umschalt+Entf ist ausgenommen: Das erkennt die
/// Kürzeltabelle am Tastaturzustand.
pub fn reserved(c: Combo) -> bool {
    match c.key {
        Key::C | Key::X | Key::V => c.ctrl,
        Key::Insert => c.ctrl || c.shift,
        Key::Delete => c.shift && !(c.ctrl && !c.alt),
        _ => false,
    }
}

/// Kennung eines Eintrags: seine Standardkombination, Tabellenkürzel mit „table:“ davor.
pub fn id(default_keys: &str, table_only: bool) -> String {
    if table_only {
        format!("table:{default_keys}")
    } else {
        default_keys.to_string()
    }
}

/// Prüft eine neue Kombination für einen änderbaren Eintrag (ohne Konflikte).
pub fn check(keys: &str) -> Result<Combo, AssignError> {
    // Unlesbares kann nur aus dem Code kommen; es gilt wie eine Taste ohne Strg/Alt.
    let c = parse(keys).ok_or(AssignError::NeedModifier)?;
    if reserved(c) {
        return Err(AssignError::Reserved);
    }
    if !modifier_ok(c) || c.key == Key::Escape {
        return Err(AssignError::NeedModifier);
    }
    Ok(c)
}

thread_local! {
    static CHANGES: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}

/// Übernimmt die gespeicherten Abweichungen; gilt für Menüs, Werkzeugleiste und Tastatur.
pub fn install(map: &BTreeMap<String, String>) {
    CHANGES.with(|c| *c.borrow_mut() = map.clone());
}

fn lookup(id: &str, default_keys: &str) -> String {
    CHANGES.with(|c| c.borrow().get(id).cloned()).unwrap_or_else(|| default_keys.to_string())
}

/// Wirksames allgemeines Kürzel zum Standard `default_keys`; „“ = keins. Texte ohne Eintrag bleiben.
pub fn effective(default_keys: &str) -> String {
    lookup(default_keys, default_keys)
}

/// Wirksames Tabellenkürzel zum Standard `default_keys`.
pub fn effective_table(default_keys: &str) -> String {
    lookup(&id(default_keys, true), default_keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_text_roundtrip_for_every_default() {
        for s in crate::ui_chrome::shortcuts() {
            assert_eq!(parse(s.default_keys).map(text).as_deref(), Some(s.default_keys), "{}", s.default_keys);
        }
        assert_eq!(parse("Ctrl+Alt+K"), Some(Combo { ctrl: true, shift: false, alt: true, key: egui::Key::K }));
        assert_eq!(parse("Strg+K"), None);
    }

    #[test]
    fn ids_are_unique() {
        let ids: Vec<String> = crate::ui_chrome::shortcuts().iter().map(|s| s.id()).collect();
        let set: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(set.len(), ids.len());
    }

    #[test]
    fn from_event_rules() {
        use egui::{Key, Modifiers};
        assert_eq!(from_event(Key::A, Modifiers::NONE), None);
        assert_eq!(from_event(Key::Escape, Modifiers::CTRL), None);
        assert!(from_event(Key::F8, Modifiers::NONE).is_some());
        assert!(reserved(parse("Ctrl+Shift+V").unwrap()));
        assert!(!reserved(parse("Ctrl+Shift+D").unwrap()));
    }

    #[test]
    fn clipboard_combinations_with_extra_modifiers_are_reserved() {
        for s in ["Ctrl+X", "Ctrl+Alt+C", "Ctrl+Shift+Ins", "Ctrl+Ins", "Shift+Ins", "Alt+Shift+Ins", "Shift+Del", "Alt+Shift+Del", "Ctrl+Alt+Shift+Del"] {
            assert!(reserved(parse(s).unwrap()), "{s}");
        }
        for s in ["Ctrl+Shift+Del", "Ctrl+Del", "Alt+C", "Alt+Ins"] {
            assert!(!reserved(parse(s).unwrap()), "{s}");
        }
    }

    #[test]
    fn default_shortcuts_never_compete() {
        let all = crate::ui_chrome::shortcuts();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let clash = !a.fixed && !b.fixed && a.competes_with(b) && parse(a.default_keys) == parse(b.default_keys);
                assert!(!clash, "{} / {}", a.id(), b.id());
            }
        }
    }

    #[test]
    fn names_follow_the_table_spelling() {
        for s in ["Ctrl+Shift+Up", "Ctrl+=", "Ctrl+Plus", "Ctrl+Minus", "Del", "Space", "F8", "Shift+F8", "Ctrl+Ins", "Alt+PgUp", "Ctrl+PgDn", "Esc", "Alt+Shift+0", "Ctrl+Enter"] {
            assert_eq!(parse(s).map(text).as_deref(), Some(s), "{s}");
        }
        assert_eq!(parse(""), None);
        assert_eq!(parse("Ctrl+"), None);
        assert_eq!(parse("Ctrl+Ctrl+K"), None);
        assert_eq!(from_event(egui::Key::K, egui::Modifiers::ALT).map(text).as_deref(), Some("Alt+K"));
        assert_eq!(from_event(egui::Key::K, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT).map(text).as_deref(), Some("Ctrl+Shift+K"));
    }

    #[test]
    fn effective_follows_the_installed_changes() {
        let mut m = std::collections::BTreeMap::new();
        m.insert("Ctrl+N".to_string(), "Ctrl+Alt+K".to_string());
        m.insert("table:Ctrl+D".to_string(), String::new());
        install(&m);
        assert_eq!(effective("Ctrl+N"), "Ctrl+Alt+K");
        assert_eq!(effective("Ctrl+D"), "Ctrl+D", "allgemeines Strg+D bleibt");
        assert_eq!(effective_table("Ctrl+D"), "");
        assert_eq!(effective("Alt+F4"), "Alt+F4", "Texte ohne Eintrag bleiben");
        assert_eq!(id("Ctrl+D", true), "table:Ctrl+D");
        install(&Default::default());
        assert_eq!(effective("Ctrl+N"), "Ctrl+N");
    }
}
