//! Einstellungen und Sitzung als JSON im Benutzerordner.
use crate::editor::EdOpts;
use crate::theme::ThemeId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Wann geänderte Dateien ohne Nachfrage gespeichert werden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoSave {
    #[default]
    Off,
    AfterPause,
    OnFocusLoss,
}

fn autosave_or_off<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AutoSave, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Lenient {
        Known(AutoSave),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Lenient::deserialize(d)? {
        Lenient::Known(a) => a,
        Lenient::Other(_) => AutoSave::Off,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ed: EdOpts,
    pub font: String,
    pub font_size: f32,
    pub theme: ThemeId,
    /// Sprache der Oberfläche; None = Sprache des Systems (sonst Englisch).
    pub language: Option<crate::i18n::Lang>,
    /// Nur zum Einlesen älterer Einstellungen, aus denen das Design übernommen wird.
    #[serde(skip_serializing)]
    pub dark: bool,
    pub remember_session: bool,
    pub recent: Vec<String>,
    pub default_eol: String,
    pub default_enc: String,
    pub window: Option<[f32; 2]>,
    pub find_history: Vec<String>,
    pub workspace: Option<String>,
    pub large_file_enabled: bool,
    pub large_file_mb: u64,
    pub suppress_2gb_warning: bool,
    pub auto_reload: bool,
    /// Ein unbekannter Wert (etwa aus einer neueren Version) wird zu „Aus“, statt alle
    /// Einstellungen zu verwerfen.
    #[serde(deserialize_with = "autosave_or_off")]
    pub autosave: AutoSave,
    /// Beim Start höchstens einmal am Tag bei GitHub nach einer neueren Version fragen.
    pub update_check: bool,
    /// Zeitpunkt der letzten Suche als Unix-Sekunden.
    pub last_update_check: i64,
    /// Einstellungen für das Drucken.
    pub print: PrintSettings,
    /// Geänderte Tastenkürzel: Kennung (Standardkombination) → Kombination, "" = keins.
    /// Nur Abweichungen vom Standard, siehe `keymap`.
    pub keys: BTreeMap<String, String>,
}

/// Druckeinstellungen: Schrift, Ränder, Kopf- und Fußzeile, Drucker und Papier.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PrintSettings {
    pub font_size_pt: f32,
    pub margin_mm: f32,
    pub line_numbers: bool,
    pub header_footer: bool,
    pub color: bool,
    /// None = Standarddrucker.
    pub printer: Option<String>,
    /// None = vom Drucker (nur Linux).
    pub paper: Option<String>,
    pub duplex: bool,
}

impl Default for PrintSettings {
    fn default() -> Self {
        PrintSettings {
            font_size_pt: 10.0,
            margin_mm: 15.0,
            line_numbers: true,
            header_footer: true,
            color: true,
            printer: None,
            paper: None,
            duplex: false,
        }
    }
}

impl PrintSettings {
    /// Kopie mit Schriftgröße auf 6 bis 24 pt und Rand auf 5 bis 40 mm begrenzt.
    pub fn clamped(&self) -> PrintSettings {
        PrintSettings {
            font_size_pt: self.font_size_pt.clamp(6.0, 24.0),
            margin_mm: self.margin_mm.clamp(5.0, 40.0),
            ..self.clone()
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ed: EdOpts::default(),
            font: "Courier New".into(),
            font_size: 16.0,
            // Neue Installationen starten in Glas; gespeicherte Einstellungen bleiben.
            theme: ThemeId::GlassLight,
            language: None,
            dark: false,
            remember_session: true,
            recent: Vec::new(),
            default_eol: if cfg!(windows) { "crlf" } else { "lf" }.into(),
            default_enc: "utf8".into(),
            window: None,
            find_history: Vec::new(),
            workspace: None,
            large_file_enabled: true,
            large_file_mb: 256,
            suppress_2gb_warning: false,
            auto_reload: false,
            autosave: AutoSave::Off,
            update_check: true,
            last_update_check: 0,
            print: PrintSettings::default(),
            keys: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SessionTab {
    pub doc_id: u64,
    pub path: Option<String>,
    pub title: String,
    pub backup: Option<String>,
    pub enc: String,
    pub eol: String,
    pub language: Option<String>,
    pub language_manual: bool,
    pub anchor: usize,
    pub head: usize,
    pub top_row: f64,
    pub bookmarks: Vec<usize>,
    pub read_only: bool,
    pub spell: Option<bool>,
    pub spell_lang: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Session {
    pub panes: [Vec<SessionTab>; 2],
    pub active: [usize; 2],
    pub active_pane: usize,
}

/// Wo das Programm seine Daten ablegt. In Tests und beim Bildschirmfoto: nirgends.
#[derive(Clone, Debug)]
pub struct Storage {
    pub dir: PathBuf,
}

impl Storage {
    pub fn default_location() -> Option<Storage> {
        dirs::config_dir().map(|d| Storage { dir: d.join("Quillpad") })
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.dir.join("backup")
    }

    fn read<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn write<T: Serialize>(path: &Path, value: &T) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(b) = serde_json::to_vec_pretty(value) {
            let _ = crate::fileio::write_atomic(path, &b);
        }
    }

    pub fn load_settings(&self) -> Settings {
        let mut s: Settings = Self::read(&self.dir.join("settings.json"));
        // Sehr alte Einstellungen kannten nur „dunkel“: das wird das klassische Dunkel.
        if std::mem::take(&mut s.dark) && matches!(s.theme, ThemeId::Light | ThemeId::GlassLight) {
            s.theme = ThemeId::Dark;
        }
        s
    }
    pub fn save_settings(&self, s: &Settings) {
        Self::write(&self.dir.join("settings.json"), s);
    }
    pub fn load_session(&self) -> Session {
        Self::read(&self.dir.join("session.json"))
    }
    pub fn save_session(&self, s: &Session) {
        Self::write(&self.dir.join("session.json"), s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_roundtrip_and_tolerate_missing_fields() {
        let dir = std::env::temp_dir().join(format!("quillpad-set-{}", std::process::id()));
        let st = Storage { dir: dir.clone() };
        let mut s = Settings::default();
        s.font_size = 20.0;
        st.save_settings(&s);
        let back = st.load_settings();
        assert_eq!(back.font_size, 20.0);
        std::fs::write(dir.join("settings.json"), b"{\"dark\":true}").unwrap();
        let partial = st.load_settings();
        assert_eq!(partial.theme, ThemeId::Dark, "altes dark wird übernommen");
        assert_eq!(partial.font, "Courier New");
        std::fs::write(dir.join("settings.json"), b"kaputt").unwrap();
        assert_eq!(st.load_settings().theme, ThemeId::GlassLight, "neue Installationen starten in Glas");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn autosave_defaults_to_off_and_parses() {
        assert_eq!(Settings::default().autosave, AutoSave::Off);
        let s: Settings = serde_json::from_str(r#"{"autosave":"after_pause"}"#).unwrap();
        assert_eq!(s.autosave, AutoSave::AfterPause);
        let old: Settings = serde_json::from_str(r#"{"font_size":14}"#).unwrap();
        assert_eq!(old.autosave, AutoSave::Off);
    }

    #[test]
    fn unknown_autosave_value_falls_back_to_off_and_keeps_the_rest() {
        // Einstellungen einer neueren Version mit einer Art, die es hier nicht gibt.
        for json in [r#"{"autosave":"every_minute","font_size":20}"#, r#"{"autosave":5,"font_size":20}"#, r#"{"autosave":null,"font_size":20}"#] {
            let s: Settings = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"));
            assert_eq!((s.autosave, s.font_size), (AutoSave::Off, 20.0), "{json}");
        }
    }

    #[test]
    fn shortcut_changes_survive_a_roundtrip_and_old_settings_have_none() {
        let mut s = Settings::default();
        s.keys.insert("Ctrl+N".into(), "Ctrl+Alt+K".into());
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.keys.get("Ctrl+N").map(String::as_str), Some("Ctrl+Alt+K"));
        let old: Settings = serde_json::from_str(r#"{"font_size":14}"#).unwrap();
        assert!(old.keys.is_empty());
    }

    #[test]
    fn print_settings_have_defaults_and_are_clamped() {
        let d = Settings::default().print;
        assert_eq!(d.font_size_pt, 10.0);
        assert_eq!(d.margin_mm, 15.0);
        assert!(d.color && d.line_numbers && d.header_footer);
        assert!(!d.duplex);

        let loaded: Settings =
            serde_json::from_str(r#"{"print":{"font_size_pt":99,"margin_mm":1}}"#).unwrap();
        let c = loaded.print.clamped();
        assert_eq!(c.font_size_pt, 24.0);
        assert_eq!(c.margin_mm, 5.0);

        let old: Settings = serde_json::from_str(r#"{"font":"Courier New"}"#).unwrap();
        assert_eq!(old.print, PrintSettings::default());
    }
}
