//! Fensteraufbau: Schriften, Farben, Menüs, Werkzeugleiste, Tabs, Statuszeile und Tastenkürzel.
use crate::app::{Action, App, HashKind};
use crate::commands::Cmd;
use crate::diff::{self, HunkKind};
use crate::editor;
use crate::fileio::{self, Enc, Eol};
use crate::highlight;
use crate::icons::{self, Icon};
use crate::keymap::{self, Combo};
use crate::theme::{self, ThemeId};
use crate::textops::CaseKind;
use crate::ui_find::FindTab;
use crate::ui_table::TableCmd;
use egui::{pos2, vec2, Align2, Button, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Key, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Schriftauswahl: je Eintrag die Dateien in Wunschreihenfolge. Zuerst der Windows-Name,
/// danach gleich breite Schriften, die es unter Linux gibt.
pub const FONT_CHOICES: [(&str, &[&str], &[&str]); 4] = [
    (
        "Courier New",
        &["cour.ttf", "Courier_New.ttf", "LiberationMono-Regular.ttf", "FreeMono.ttf", "DejaVuSansMono.ttf"],
        &["courbd.ttf", "Courier_New_Bold.ttf", "LiberationMono-Bold.ttf", "FreeMonoBold.ttf", "DejaVuSansMono-Bold.ttf"],
    ),
    (
        "Consolas",
        &["consola.ttf", "Inconsolata-Regular.ttf", "DejaVuSansMono.ttf", "LiberationMono-Regular.ttf"],
        &["consolab.ttf", "Inconsolata-Bold.ttf", "DejaVuSansMono-Bold.ttf", "LiberationMono-Bold.ttf"],
    ),
    (
        "Lucida Console",
        &["lucon.ttf", "DejaVuSansMono.ttf", "LiberationMono-Regular.ttf"],
        &["lucon.ttf", "DejaVuSansMono-Bold.ttf", "LiberationMono-Bold.ttf"],
    ),
    (
        "Cascadia Mono",
        &["CascadiaMono.ttf", "CascadiaMono-Regular.ttf", "DejaVuSansMono.ttf"],
        &["CascadiaMono.ttf", "CascadiaMono-Bold.ttf", "DejaVuSansMono-Bold.ttf"],
    ),
];

/// Ersatzschriften für Symbole und Emoji, in Wunschreihenfolge. Auch der Druck nutzt sie.
pub(crate) const SYM_FONTS: &[&str] = &["seguisym.ttf", "DejaVuSans.ttf", "NotoSansSymbols2-Regular.ttf", "Symbola.ttf"];
/// Ersatzschriften für chinesische, japanische und koreanische Zeichen.
pub(crate) const CJK_FONTS: &[&str] = &["msyh.ttc", "NotoSansCJK-Regular.ttc", "wqy-microhei.ttc", "wqy-zenhei.ttc", "DroidSansFallbackFull.ttf"];

/// Die Ordner, in denen das Betriebssystem seine Schriften ablegt.
pub(crate) fn font_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        return vec![win.join("Fonts")];
    }
    let mut dirs_found: Vec<PathBuf> = dirs::font_dir().into_iter().collect();
    if let Some(home) = dirs::home_dir() {
        dirs_found.push(home.join(".fonts"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs_found.extend(data_dirs.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join("fonts")));
    dirs_found
}

/// Alle Schriftdateien des Systems, einmal eingelesen. Linux sortiert sie in Unterordner.
pub(crate) fn font_index() -> &'static HashMap<String, PathBuf> {
    static INDEX: OnceLock<HashMap<String, PathBuf>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::new();
        for dir in font_dirs() {
            for e in walkdir::WalkDir::new(dir).follow_links(true).max_depth(6).into_iter().flatten() {
                if e.file_type().is_file() {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    map.entry(name).or_insert_with(|| e.path().to_path_buf());
                }
            }
        }
        map
    })
}

/// Die erste brauchbare Schrift aus der Liste. Unlesbare Dateien werden übersprungen.
fn system_font(names: &[&str]) -> Option<Vec<u8>> {
    names.iter().find_map(|name| {
        let bytes = std::fs::read(font_index().get(&name.to_lowercase())?).ok()?;
        ab_glyph::FontRef::try_from_slice(&bytes).is_ok().then_some(bytes)
    })
}

/// Lädt Schriften aus dem System; fehlt eine, bleibt die eingebaute Ersatzschrift.
pub fn setup_fonts(ctx: &Context, editor_font: &str, retro: bool) {
    let mut defs = FontDefinitions::default();
    let add = |defs: &mut FontDefinitions, key: &str, files: &[&str]| -> bool {
        match system_font(files) {
            Some(bytes) => {
                defs.font_data.insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
                true
            }
            None => false,
        }
    };
    let mut fallbacks: Vec<String> = Vec::new();
    for (key, files) in [("sym", SYM_FONTS), ("cjk", CJK_FONTS)] {
        if add(&mut defs, key, files) {
            fallbacks.push(key.to_string());
        }
    }
    let mono_default = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut prop = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // Der klassische Look nimmt Microsoft Sans Serif, die TrueType-Fassung von MS Sans Serif.
    let ui_files: &[&str] = if retro {
        &["micross.ttf", "tahoma.ttf", "segoeui.ttf", "LiberationSans-Regular.ttf", "DejaVuSans.ttf"]
    } else {
        &["segoeui.ttf", "NotoSans-Regular.ttf", "LiberationSans-Regular.ttf", "DejaVuSans.ttf"]
    };
    if add(&mut defs, "ui", ui_files) {
        prop.insert(0, "ui".to_string());
    }
    prop.extend(fallbacks.iter().cloned());
    // Symbolschrift: Segoe Fluent Icons (Windows 11), sonst Segoe MDL2 Assets (Windows 10).
    let icon_font = if add(&mut defs, icons::FAMILY, &["SegoeIcons.ttf"]) {
        icons::IconFont::Fluent
    } else if add(&mut defs, icons::FAMILY, &["segmdl2.ttf"]) {
        icons::IconFont::Mdl2
    } else {
        icons::IconFont::None
    };
    if icon_font != icons::IconFont::None {
        let mut fam = vec![icons::FAMILY.to_string()];
        fam.extend(prop.iter().cloned());
        defs.families.insert(FontFamily::Name(icons::FAMILY.into()), fam);
    }
    icons::set_icon_font(icon_font);
    defs.families.insert(FontFamily::Proportional, prop);

    let choice = FONT_CHOICES.iter().find(|c| c.0 == editor_font).unwrap_or(&FONT_CHOICES[0]);
    let mut regular = Vec::new();
    let mut bold = Vec::new();
    if add(&mut defs, "ed", choice.1) {
        regular.push("ed".to_string());
        if add(&mut defs, "edb", choice.2) {
            bold.push("edb".to_string());
        } else {
            bold.push("ed".to_string());
        }
    }
    regular.extend(mono_default.iter().cloned());
    bold.extend(mono_default.iter().cloned());
    regular.extend(fallbacks.iter().cloned());
    bold.extend(fallbacks.iter().cloned());
    defs.families.insert(FontFamily::Name(editor::EDITOR_FAMILY.into()), regular);
    defs.families.insert(FontFamily::Name(editor::EDITOR_BOLD_FAMILY.into()), bold);
    ctx.set_fonts(defs);
}

#[derive(Clone, Copy)]
pub struct Chrome {
    pub window: Color32,
    pub menu: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub tab_inactive: Color32,
    pub tab_active: Color32,
    pub tab_text: Color32,
    pub accent: Color32,
    pub line: Color32,
    pub hover: Color32,
    pub hover_line: Color32,
    /// Schrift auf hervorgehobenen Einträgen.
    pub hover_text: Color32,
    /// Füllung der Leisten und Seitenleisten; in Glas durchsichtig über dem Verlauf.
    pub panel: Color32,
}

pub fn chrome(t: ThemeId) -> Chrome {
    crate::theme::chrome(t)
}

/// Ein Eintrag der Tastenkürzel-Tabelle. `default_keys` steht englisch ("Ctrl+Shift+S") und ist
/// zugleich die Kennung; `keys` ist die wirksame Kombination nach den Änderungen des Nutzers
/// ("" = keins). `label` ist ein Übersetzungsschlüssel.
pub struct Shortcut {
    pub default_keys: &'static str,
    pub keys: String,
    pub label: &'static str,
    combo: Option<Combo>,
    editor_only: bool,
    /// Nur in der Tabellenansicht.
    pub table_only: bool,
    /// Kürzel der Zwischenablage: nur zur Anzeige, nicht änderbar, feuert nie.
    pub fixed: bool,
    action: fn() -> Action,
}

impl Shortcut {
    fn new(default_keys: &'static str, label: &'static str, editor_only: bool, table_only: bool, fixed: bool, action: fn() -> Action) -> Shortcut {
        let keys = if fixed {
            default_keys.to_string()
        } else if table_only {
            keymap::effective_table(default_keys)
        } else {
            keymap::effective(default_keys)
        };
        let combo = keymap::parse(&keys);
        Shortcut { default_keys, keys, label, combo, editor_only, table_only, fixed, action }
    }

    /// Könnten beide Einträge mit derselben Kombination an derselben Stelle ankommen? Zwei
    /// allgemeine oder zwei Tabellenkürzel immer; ein Tabellenkürzel und ein allgemeines nur, wenn
    /// das allgemeine nicht aufs Schreibfeld beschränkt ist (dann gälte es auch in der Tabelle).
    pub fn competes_with(&self, other: &Shortcut) -> bool {
        if self.table_only == other.table_only {
            return true;
        }
        let general = if self.table_only { other } else { self };
        !general.editor_only
    }

    /// Kennung für Einstellungen und Konflikte, siehe `keymap::id`.
    pub fn id(&self) -> String {
        keymap::id(self.default_keys, self.table_only)
    }

    /// Wirksames Tastenkürzel in der Schreibweise der eingestellten Sprache.
    pub fn keys_text(&self) -> String {
        crate::i18n::keys(&self.keys)
    }

    /// Beschreibung in der eingestellten Sprache.
    pub fn label_text(&self) -> String {
        crate::i18n::tr(self.label)
    }
}

/// Allgemeines Kürzel: Standardkombination, Beschreibung, nur im Schreibfeld?, Befehl.
macro_rules! sc {
    ($keys:expr, $label:expr, $ed:expr, $act:expr) => {
        Shortcut::new($keys, $label, $ed, false, false, || $act)
    };
}

/// Kürzel, die nur in der Tabellenansicht gelten.
macro_rules! sct {
    ($keys:expr, $label:expr, $cmd:ident) => {
        Shortcut::new($keys, $label, false, true, false, || Action::Table(TableCmd::$cmd))
    };
}

/// Feste Anzeigezeile für Kürzel der Zwischenablage; egui meldet sie als Ereignis, nicht als Taste.
/// Der Befehl ist nur ein Platzhalter: Feste Einträge feuern nie.
macro_rules! scf {
    ($keys:expr, $label:expr) => {
        Shortcut::new($keys, $label, false, false, true, || Action::Cmd(Cmd::Copy))
    };
}

#[cfg(test)]
thread_local! {
    /// Im Test: „Entf ist gedrückt“, wie es sonst der Tastaturzustand des Systems meldet.
    pub static DELETE_HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Ist Entf gerade gedrückt? egui meldet Umschalt+Entf unter Windows nur als „Ausschneiden“
/// ohne Tastenereignis; darum fragt das den Tastaturzustand des Systems. Anderswo kommt
/// Strg+Umschalt+Entf als normale Taste an und läuft über die Kürzeltabelle.
#[cfg(all(windows, not(test)))]
fn delete_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_DELETE};
    // Höchstes Bit gesetzt: Taste unten (Stand der zuletzt gelesenen Tastaturnachricht).
    unsafe { GetKeyState(i32::from(VK_DELETE.0)) < 0 }
}

#[cfg(all(not(windows), not(test)))]
fn delete_held() -> bool {
    false
}

#[cfg(test)]
fn delete_held() -> bool {
    cfg!(windows) && DELETE_HELD.with(|h| h.get())
}

/// Höhe der Leiste mit dem Umschalter Text | Tabelle.
pub const VIEW_STRIP_H: f32 = 26.0;

pub fn shortcuts() -> Vec<Shortcut> {
    use Action as A;
    vec![
        sc!("Ctrl+N", "menu.new", false, A::New),
        sc!("Ctrl+O", "tool.open", false, A::Open),
        sc!("Ctrl+S", "menu.save", false, A::Save),
        sc!("Ctrl+Alt+S", "shortcut.save_as", false, A::SaveAs),
        sc!("Ctrl+Shift+S", "menu.save_all", false, A::SaveAll),
        sc!("Ctrl+W", "menu.close", false, A::Close),
        sc!("Ctrl+Shift+T", "reopen.menu", false, A::ReopenClosed),
        sc!("Ctrl+Shift+W", "menu.close_all", false, A::CloseAll),
        sc!("Ctrl+P", "tool.print", false, A::Print),
        sc!("Ctrl+Tab", "menu.next_tab", false, A::NextTab),
        sc!("Ctrl+Shift+Tab", "menu.prev_tab", false, A::PrevTab),
        sc!("Ctrl+Z", "menu.undo", true, A::Cmd(Cmd::Undo)),
        sc!("Ctrl+Y", "menu.redo", true, A::Cmd(Cmd::Redo)),
        sc!("Ctrl+Shift+Z", "menu.redo", true, A::Cmd(Cmd::Redo)),
        sc!("Ctrl+A", "menu.select_all", true, A::Cmd(Cmd::SelectAll)),
        sc!("Ctrl+D", "menu.dup_line", true, A::Cmd(Cmd::DuplicateLines)),
        sc!("Ctrl+L", "menu.del_line", true, A::Cmd(Cmd::DeleteLines)),
        sc!("Ctrl+J", "menu.join_lines", true, A::Cmd(Cmd::JoinLines)),
        sc!("Ctrl+Shift+Up", "menu.line_up", true, A::Cmd(Cmd::MoveLinesUp)),
        sc!("Ctrl+Shift+Down", "menu.line_down", true, A::Cmd(Cmd::MoveLinesDown)),
        sc!("Ctrl+U", "menu.lower", true, A::Cmd(Cmd::Case(CaseKind::Lower))),
        sc!("Ctrl+Shift+U", "menu.upper", true, A::Cmd(Cmd::Case(CaseKind::Upper))),
        sc!("Ctrl+Q", "menu.toggle_comment", true, A::Cmd(Cmd::Comment(None))),
        sc!("Ctrl+K", "menu.comment_line", true, A::Cmd(Cmd::Comment(Some(true)))),
        sc!("Ctrl+Shift+K", "menu.uncomment", true, A::Cmd(Cmd::Comment(Some(false)))),
        sc!("Ctrl+Shift+Q", "menu.block_comment", true, A::Cmd(Cmd::BlockComment)),
        sc!("Ctrl+Space", "menu.autocomplete", true, A::Autocomplete),
        sc!("Alt+C", "shortcut.column_editor", true, A::ColumnEditor),
        sc!("Ctrl+F", "tool.find", false, A::ShowFind(FindTab::Find)),
        sc!("Ctrl+H", "tool.replace", false, A::ShowFind(FindTab::Replace)),
        sc!("Ctrl+Shift+F", "shortcut.find_in_files", false, A::ShowFind(FindTab::Files)),
        sc!("Ctrl+M", "shortcut.mark", false, A::ShowFind(FindTab::Mark)),
        sc!("F3", "menu.find_next", false, A::FindNext),
        sc!("Shift+F3", "menu.find_prev", false, A::FindPrev),
        sc!("Ctrl+F3", "menu.find_selected", false, A::FindSelectedNext),
        sc!("Ctrl+G", "shortcut.goto", false, A::GoToDialog),
        sc!("Ctrl+B", "menu.match_brace", true, A::MatchBrace),
        sc!("Ctrl+F2", "shortcut.bm_toggle", false, A::BookmarkToggle),
        sc!("F2", "shortcut.bm_next", false, A::BookmarkNext),
        sc!("Shift+F2", "shortcut.bm_prev", false, A::BookmarkPrev),
        sc!("Ctrl+Shift+M", "md.menu", false, A::ToggleMarkdownPreview),
        sc!("Ctrl+Shift+D", "diff.menu", false, A::CompareDialog),
        sc!("F8", "diff.next", false, A::DiffNext),
        sc!("Shift+F8", "diff.prev", false, A::DiffPrev),
        sc!("F11", "menu.fullscreen", false, A::ToggleFullscreen),
        sc!("Alt+0", "menu.fold_all", false, A::FoldAll),
        sc!("Alt+Shift+0", "menu.unfold_all", false, A::UnfoldAll),
        sc!("Ctrl+Alt+F", "shortcut.fold_current", false, A::FoldCurrent),
        sc!("Ctrl+Plus", "menu.zoom_in", false, A::ZoomIn),
        sc!("Ctrl+=", "menu.zoom_in", false, A::ZoomIn),
        sc!("Ctrl+Minus", "menu.zoom_out", false, A::ZoomOut),
        sc!("Ctrl+0", "menu.zoom_reset", false, A::ZoomReset),
        sct!("Ctrl+Enter", "table.row_below", RowBelow),
        sct!("Ctrl+Shift+Del", "table.delete_rows", DeleteRows),
        sct!("Ctrl+Shift+L", "table.show_filter", ShowFilter),
        sct!("Ctrl+D", "table.fill_down", FillDown),
        // Kommt als „Kopieren“ an und wird in der Tabelle behandelt; hier nur für die Kürzelliste.
        Shortcut::new("Ctrl+Shift+C", "table.copy_with_header", false, true, true, || Action::Table(TableCmd::CopyWithHeader)),
        scf!("Ctrl+X", "menu.cut"),
        scf!("Ctrl+C", "menu.copy"),
        scf!("Ctrl+V", "menu.paste"),
        scf!("Shift+Del", "menu.cut"),
        scf!("Ctrl+Ins", "menu.copy"),
        scf!("Shift+Ins", "menu.paste"),
    ]
}

/// Knöpfe ohne Hintergrund und Rahmen, solange die Maus nicht darüber ist.
fn flat(ui: &mut Ui) {
    let w = &mut ui.style_mut().visuals.widgets;
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_stroke = Stroke::NONE;
}

/// Zwischenablage-Eintrag aus dem Kontextmenü der Tabelle als Befehl wie im Menü „Bearbeiten“.
pub(crate) fn clip_action(c: crate::ui_table::ClipCmd) -> Action {
    use crate::ui_table::ClipCmd as C;
    match c {
        C::Cut => Action::Cmd(Cmd::Cut),
        C::Copy => Action::Cmd(Cmd::Copy),
        C::Paste => Action::Paste,
        C::Delete => Action::Cmd(Cmd::DeleteSelection),
        C::SelectAll => Action::Cmd(Cmd::SelectAll),
    }
}

fn mi(ui: &mut Ui, pending: &mut Vec<Action>, label: &str, keys: &str, action: Action) {
    mi_en(ui, pending, label, keys, true, action);
}

/// `keys` ist die Standardkombination; angezeigt wird die wirksame (`keymap::effective`).
fn mi_en(ui: &mut Ui, pending: &mut Vec<Action>, label: &str, keys: &str, enabled: bool, action: Action) {
    let mut b = Button::new(label);
    let keys = keymap::effective(keys);
    if !keys.is_empty() {
        b = b.shortcut_text(crate::i18n::keys(&keys));
    }
    if ui.add_enabled(enabled, b).clicked() {
        pending.push(action);
        ui.close_menu();
    }
}

/// Rechtschreibteil des Kontextmenüs: Vorschläge (oder Hinweis), Trenner, Aufnehmen und
/// Ignorieren, Trenner.
fn spell_entries(ui: &mut Ui, pending: &mut Vec<Action>, m: &crate::app::SpellMenu) {
    if m.searching() {
        ui.add_enabled(false, Button::new(crate::t!("spell.searching")));
    } else if m.suggestions.is_empty() {
        ui.add_enabled(false, Button::new(crate::t!("spell.no_suggestions")));
    }
    for s in &m.suggestions {
        let with = s.clone();
        mi(ui, pending, s, "", Action::SpellReplace { pane: m.pane, doc: m.doc, start: m.start, end: m.end, word: m.word.clone(), with });
    }
    ui.separator();
    mi(ui, pending, &crate::t!("spell.add"), "", Action::SpellAdd(m.word.clone()));
    mi(ui, pending, &crate::t!("spell.ignore"), "", Action::SpellIgnore(m.word.clone()));
    ui.separator();
}

fn check(ui: &mut Ui, pending: &mut Vec<Action>, label: &str, on: bool, keys: &str, action: Action) {
    // Eingeschaltetes ist farbig hinterlegt, so bleiben alle Einträge bündig.
    let mut b = Button::new(label).selected(on);
    let keys = keymap::effective(keys);
    if !keys.is_empty() {
        b = b.shortcut_text(crate::i18n::keys(&keys));
    }
    if ui.add(b).clicked() {
        pending.push(action);
        ui.close_menu();
    }
}

impl App {
    pub fn apply_style(&self, ctx: &Context) {
        let theme = self.settings.theme;
        let c = chrome(theme);
        let pal = self.palette();
        let retro = theme.retro();
        let mut v = if theme.is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = c.window;
        v.window_fill = c.window;
        v.menu_corner_radius = 0.into();
        v.window_corner_radius = 2.into();
        v.widgets.noninteractive.fg_stroke.color = c.text;
        v.widgets.inactive.fg_stroke.color = c.text;
        v.widgets.inactive.corner_radius = 2.into();
        v.widgets.hovered.corner_radius = 2.into();
        v.widgets.active.corner_radius = 2.into();
        v.widgets.open.corner_radius = 2.into();
        v.widgets.hovered.weak_bg_fill = c.hover;
        v.widgets.hovered.bg_fill = c.hover;
        v.widgets.hovered.fg_stroke.color = c.hover_text;
        v.widgets.active.fg_stroke.color = c.text;
        v.widgets.open.fg_stroke.color = c.text;
        v.extreme_bg_color = pal.bg;
        v.faint_bg_color = c.tab_inactive;
        if !theme.is_dark() {
            // Kästchen und Eingabefelder klar erkennbar auf dem Fensterhintergrund.
            v.widgets.inactive.bg_fill = pal.bg;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c.line.gamma_multiply(0.85));
            v.widgets.inactive.weak_bg_fill = c.tab_inactive.lerp_to_gamma(c.window, 0.6);
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c.hover_line);
        }
        v.selection.bg_fill = c.hover_line;
        v.selection.stroke.color = c.hover_text;
        if retro {
            // Klassisch: eckig, graue Knopfflächen mit schwarzem Rand, Auswahl dunkelblau.
            let zero = egui::CornerRadius::ZERO;
            v.menu_corner_radius = zero;
            v.window_corner_radius = zero;
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = zero;
            }
            v.widgets.inactive.weak_bg_fill = c.window;
            v.widgets.inactive.bg_fill = Color32::WHITE;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, crate::theme::W98_DARK);
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, crate::theme::W98_DARK);
            v.widgets.active.weak_bg_fill = crate::theme::W98_LIGHT;
            v.widgets.active.bg_fill = crate::theme::W98_LIGHT;
            v.widgets.active.bg_stroke = Stroke::new(1.0_f32, crate::theme::W98_DARK);
            v.widgets.open.weak_bg_fill = c.hover;
            v.widgets.open.fg_stroke.color = c.hover_text;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, crate::theme::W98_SHADOW);
            v.window_stroke = Stroke::new(1.0_f32, crate::theme::W98_DARK);
            v.window_shadow = egui::Shadow::NONE;
            v.popup_shadow = egui::Shadow::NONE;
            v.extreme_bg_color = Color32::WHITE;
        }
        if theme.glass() {
            // Glas: weiche Ecken, schwebende Menüs und Dialoge mit weichem Schatten. Menüs und
            // Dialoge bleiben deckend, weil darunter lesbarer Text liegen kann.
            let dark = theme.is_dark();
            v.panel_fill = Color32::TRANSPARENT;
            v.window_fill = c.menu;
            v.menu_corner_radius = 10.into();
            v.window_corner_radius = 14.into();
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = 6.into();
            }
            let a = |x: u8| Color32::from_black_alpha(x);
            v.window_shadow = egui::Shadow { offset: [0, 10], blur: 32, spread: 0, color: a(if dark { 120 } else { 45 }) };
            v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: a(if dark { 100 } else { 35 }) };
            v.window_stroke = Stroke::new(1.0_f32, if dark { Color32::from_white_alpha(28) } else { a(22) });
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.line);
            v.widgets.active.weak_bg_fill = c.hover_line;
            v.widgets.open.weak_bg_fill = c.hover;
        }
        ctx.set_visuals(v);
        let size = if retro { 13.0 } else { 14.0 };
        ctx.style_mut(|s| {
            s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(size));
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(size));
            s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(size - 2.0));
            s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(size + 1.0));
            s.spacing.button_padding = vec2(8.0, 3.0);
            s.spacing.menu_margin = 4.0.into();
            s.interaction.selectable_labels = false;
        });
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
    }

    pub fn handle_shortcuts(&mut self, ctx: &Context) {
        // Das Kürzelfenster nimmt gerade eine Kombination auf: Die Tasten gehören ihm allein.
        if matches!(&self.dialog, Some(crate::app::Dialog::Shortcuts(k)) if k.recording.is_some()) {
            self.record_shortcut(ctx);
            return;
        }
        // Nur der Rest der Tasten bleibt für das Schreibfeld übrig.
        let editor_focus = self.editor_focused;
        let table_focus = self.table_focused;
        // Tabellenkürzel nur, wenn die Tastatur bei der Tabelle ist (nicht in Such- oder Filterfeld).
        let table_keys = self.cur_view().table.is_some() && (table_focus || !ctx.wants_keyboard_input());
        let table_editing = self.cur_view().table.as_ref().is_some_and(|t| t.editing.is_some());
        let table: Vec<Shortcut> = shortcuts().into_iter().filter(|s| !s.fixed && s.combo.is_some()).collect();
        let applies = |s: &Shortcut| (!s.editor_only || editor_focus) && (!s.table_only || table_keys);
        ctx.input_mut(|i| {
            let mut fired = Vec::new();
            let mods = i.modifiers;
            i.events.retain(|e| {
                // Unter Windows kommt Strg+Umschalt+Entf als „Ausschneiden“ an (Umschalt+Entf),
                // genau wie Strg+Umschalt+X; nur der Tastaturzustand verrät, dass es Entf war.
                // In der Zellbearbeitung gehört Ausschneiden dem Eingabefeld.
                if matches!(e, egui::Event::Cut) && mods.ctrl && mods.shift && !mods.alt && delete_held() {
                    let ctrl_shift_del = Combo { ctrl: true, shift: true, alt: false, key: Key::Delete };
                    let hit = table.iter().find(|s| s.combo == Some(ctrl_shift_del) && applies(s) && !(s.table_only && table_editing));
                    if let Some(s) = hit {
                        fired.push((s.action)());
                        return false;
                    }
                }
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                    let pressed = Combo { ctrl: modifiers.ctrl || modifiers.command, shift: modifiers.shift, alt: modifiers.alt, key: *key };
                    for s in &table {
                        if s.combo == Some(pressed) && applies(s) && !(table_focus && crate::ui_table::claims_key(*key, *modifiers)) {
                            fired.push((s.action)());
                            return false;
                        }
                    }
                }
                true
            });
            self.pending.extend(fired);
        });
    }

    /// Aufnahme im Kürzelfenster: nimmt alle Tastatureingaben dieses Bildes an sich, damit weder
    /// Schreibfeld noch Tabelle darauf reagieren, und legt die erste brauchbare Kombination fest.
    fn record_shortcut(&mut self, ctx: &Context) {
        use crate::keymap::AssignError;
        use egui::Event;
        let (events, mods) = ctx.input_mut(|i| {
            let all = std::mem::take(&mut i.events);
            let (mine, rest) = all.into_iter().partition(|e| matches!(e, Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_)));
            i.events = rest;
            (mine, i.modifiers)
        });
        let ctrl = mods.ctrl || mods.command;
        let events: Vec<Event> = events;
        for e in events {
            let Some(crate::app::Dialog::Shortcuts(k)) = &self.dialog else { return };
            let Some(id) = k.recording.clone() else { return };
            let reserved = |keys: &str| crate::t!("keys.reserved", keys = crate::i18n::keys(keys));
            // Strg+Umschalt+Entf kommt unter Windows als „Ausschneiden“ an, siehe handle_shortcuts.
            let combo = match e {
                Event::Cut if ctrl && mods.shift && !mods.alt && delete_held() => Some(Combo { ctrl: true, shift: true, alt: false, key: Key::Delete }),
                Event::Key { key: Key::Escape, pressed: true, .. } => {
                    self.keys_ui(|k| {
                        k.recording = None;
                        k.note = None;
                    });
                    return;
                }
                Event::Key { key, pressed: true, modifiers, .. } => match keymap::from_event(key, modifiers) {
                    Some(c) => Some(c),
                    None => {
                        self.keys_ui(|k| k.note = Some(crate::t!("keys.need_modifier")));
                        continue;
                    }
                },
                // egui meldet diese Kombinationen ohne Taste; die Taste wird aus den gehaltenen
                // Umschalttasten erschlossen. Strg(+…)+C und Strg(+…)+Einfg kommen beide als „Kopieren“.
                Event::Cut | Event::Copy | Event::Paste(_) => {
                    // Kopieren kommt nur mit Strg (oder von einer eigenen Kopiertaste).
                    let ctrl = ctrl || matches!(e, Event::Copy);
                    let pre = |key: &str| keymap::text(Combo { ctrl, shift: mods.shift, alt: mods.alt, key: Key::from_name(key).unwrap_or(Key::C) });
                    let keys = match (&e, ctrl) {
                        (Event::Cut, true) => reserved(&pre("X")),
                        (Event::Cut, false) => reserved(&pre("Delete")),
                        (Event::Copy, _) => crate::t!("keys.reserved", keys = format!("{} / {}", crate::i18n::keys(&pre("C")), crate::i18n::keys(&pre("Insert")))),
                        (_, true) => reserved(&pre("V")),
                        (_, false) => reserved(&pre("Insert")),
                    };
                    self.keys_ui(|k| k.note = Some(keys));
                    continue;
                }
                _ => None,
            };
            let Some(c) = combo else { continue };
            let keys = keymap::text(c);
            match self.assign_shortcut(&id, &keys) {
                Ok(()) | Err(AssignError::Fixed) => self.keys_ui(|k| {
                    k.recording = None;
                    k.note = None;
                }),
                Err(AssignError::Reserved) => self.keys_ui(|k| k.note = Some(reserved(&keys))),
                Err(AssignError::NeedModifier) => self.keys_ui(|k| k.note = Some(crate::t!("keys.need_modifier"))),
                Err(AssignError::Conflict(other)) => self.keys_ui(|k| {
                    k.recording = None;
                    k.note = None;
                    k.conflict = Some(keymap::Conflict { id: id.clone(), keys: keys.clone(), other });
                }),
            }
        }
    }

    /// Zustand des offenen Kürzelfensters ändern.
    fn keys_ui(&mut self, f: impl FnOnce(&mut keymap::KeysUi)) {
        if let Some(crate::app::Dialog::Shortcuts(k)) = &mut self.dialog {
            f(k);
        }
    }

    pub fn draw_main(&mut self, ctx: &Context) {
        let c = chrome(self.settings.theme);
        let glass = self.settings.theme.glass();
        let dark = self.settings.theme.is_dark();
        if glass {
            // Fensterhintergrund: Verlauf unter allen Leisten.
            theme::glass_background(&ctx.layer_painter(egui::LayerId::background()), ctx.screen_rect(), dark);
        }
        let menu_fill = if glass { Color32::TRANSPARENT } else { c.menu };
        egui::TopBottomPanel::top("menu")
            .frame(egui::Frame::NONE.fill(menu_fill).inner_margin(egui::Margin { left: 3, right: 3, top: 2, bottom: 2 }))
            .show_separator_line(!glass)
            .show(ctx, |ui| self.menu_bar(ui));
        egui::TopBottomPanel::top("tools")
            .exact_height(if glass { 36.0 } else { 32.0 })
            .frame(egui::Frame::NONE.fill(c.panel).inner_margin(egui::Margin { left: 6, right: 4, top: 3, bottom: 3 }))
            .show_separator_line(false)
            .show(ctx, |ui| {
                // Glas: schwebende Kapsel genau um die Knöpfe; erst danach bekannt, also nachträglich darunter.
                let slot = ui.painter().add(egui::Shape::Noop);
                if glass {
                    ui.add_space(6.0);
                }
                self.toolbar(ui);
                if glass {
                    let used = ui.min_rect();
                    let r = Rect::from_min_max(pos2(used.left() - 4.0, ui.max_rect().top() + 1.0), pos2(used.right() + 6.0, ui.max_rect().bottom() - 1.0));
                    ui.painter().set(slot, egui::Shape::Vec(theme::glass_shapes(r, r.height() * 0.5, dark)));
                }
            });
        egui::TopBottomPanel::bottom("status")
            .exact_height(26.0)
            .frame(egui::Frame::NONE.fill(c.panel))
            .show_separator_line(false)
            .show(ctx, |ui| self.status_bar(ui));
        // Suchleiste und Dateisuche liegen als Leisten am Rand, darum vor dem Schreibfeld.
        self.draw_find(ctx);
        self.results_panel(ctx);
        self.side_panels(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(c.panel).inner_margin(egui::Margin { left: 5, right: 2, top: 0, bottom: 0 }))
            .show(ctx, |ui| self.draw_panes(ui));
    }

    fn draw_panes(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let split = self.is_split();
        let preview = self.md_preview.is_some();
        if preview {
            self.active_pane = 0;
        }
        if split || preview {
            let sep = 6.0;
            let x = full.left() + full.width() * self.split_frac;
            let left = Rect::from_min_max(full.min, pos2(x - sep * 0.5, full.bottom()));
            let right = Rect::from_min_max(pos2(x + sep * 0.5, full.top()), full.max);
            let handle = Rect::from_min_max(pos2(x - sep * 0.5, full.top()), pos2(x + sep * 0.5, full.bottom()));
            let r = ui.interact(handle, ui.id().with("split"), Sense::drag());
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if r.dragged() {
                self.split_frac = (self.split_frac + r.drag_delta().x / full.width()).clamp(0.15, 0.85);
            }
            self.draw_pane(ui, 0, left);
            if preview {
                crate::ui_preview::draw_preview(self, ui, right);
            } else {
                self.draw_pane(ui, 1, right);
            }
        } else {
            self.draw_pane(ui, 0, full);
        }
    }

    fn draw_pane(&mut self, ui: &mut Ui, pane: usize, rect: Rect) {
        let tab_h = 30.0;
        let tab_rect = Rect::from_min_size(rect.min, vec2(rect.width(), tab_h));
        let mut edit_outer = Rect::from_min_max(pos2(rect.left(), rect.top() + tab_h), rect.max);
        self.tab_bar(ui, pane, tab_rect);
        if self.panes[pane].tabs.is_empty() {
            return;
        }
        // Umschalter Text | Tabelle für Dokumente mit CSV-Dialekt
        let (has_csv, is_table) = {
            let p = &self.panes[pane];
            let v = &p.tabs[p.active.min(p.tabs.len() - 1)];
            let d = self.docs.get(&v.doc);
            (d.is_some_and(|d| d.csv.is_some() && !d.large), v.table.is_some())
        };
        if has_csv {
            let strip = Rect::from_min_size(edit_outer.min, vec2(edit_outer.width(), VIEW_STRIP_H));
            edit_outer.min.y += VIEW_STRIP_H;
            if let Some(table) = self.view_switch(ui, pane, strip, is_table) {
                if table != is_table {
                    // Sofort und für genau diesen Bereich, nicht für den, der gerade den Fokus hat.
                    self.active_pane = pane;
                    self.toggle_table();
                }
            }
        }
        let theme_id = self.settings.theme;
        let c = chrome(theme_id);
        let edit_rect = if theme_id.retro() {
            // Vertiefte Doppelkante wie bei einem klassischen Eingabefeld.
            theme::bevel(ui.painter(), edit_outer, false);
            edit_outer.shrink(2.0)
        } else {
            ui.painter().rect_stroke(edit_outer, 0.0, Stroke::new(1.0_f32, c.line), StrokeKind::Inside);
            edit_outer.shrink(1.0)
        };
        let pal = self.palette();
        let mut decor = self.diff_decor(pane, &pal);
        let p = &mut self.panes[pane];
        let i = p.active.min(p.tabs.len() - 1);
        let view = &mut p.tabs[i];
        let Some(doc) = self.docs.get_mut(&view.doc) else { return };
        let Some(metrics) = self.metrics.as_mut() else { return };
        doc.hl.set_theme(theme_id);
        // Einzige Stelle, an der die Färbung dem CSV-Dialekt folgt (billig, jedes Bild).
        doc.hl.set_csv(crate::csv::hl_delim(doc));
        let mut child = ui.new_child(UiBuilder::new().max_rect(edit_rect).id_salt(("pane", pane)));
        if view.table.is_some() && (doc.csv.is_none() || doc.large) {
            view.table = None;
        }
        if view.table.is_some() {
            let out = crate::ui_table::show(&mut child, doc, view, &pal, metrics, theme_id.retro());
            if out.focused {
                self.active_pane = pane;
            }
            if pane == self.active_pane {
                self.editor_focused = false;
                self.table_focused = out.focused;
            }
            if let Some(clip) = out.clipboard {
                ui.ctx().copy_text(clip);
            }
            if let Some(s) = out.status {
                self.table_status = Some((s, std::time::Instant::now()));
            }
            if !out.cmds.is_empty() {
                self.active_pane = pane;
                self.pending.extend(out.cmds.into_iter().map(Action::Table));
            }
            if let Some(c) = out.clip {
                self.active_pane = pane;
                self.pending.push(clip_action(c));
            }
            return;
        }
        let doc_id = doc.id;
        let spell_on = crate::spell::spell_enabled(doc);
        let (checked, rev) = (view.last_lines.clone(), doc.rev);
        if spell_on {
            let code = crate::spell::doc_code(doc);
            if !self.speller.check_visible(doc, &code, checked.clone(), std::time::Duration::from_millis(4)) {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            }
            decor.0.squiggles = self.speller.marks(doc.id);
        }
        let (out, resp) = editor::show(&mut child, doc, view, &self.settings.ed, metrics, &pal, &decor.0);
        view.last_lines = out.lines.clone();
        // Die Wellenlinien galten Zeilen und Text vor diesem Bild; hat sich beides geändert, gleich nachprüfen.
        if spell_on && (out.lines != checked || doc.rev != rev) {
            ui.ctx().request_repaint();
        }
        // Die Markierungen galten den vorher geschätzten Zeilen; weicht das Bild ab, gleich nachzeichnen.
        // Leeres Bild (keine Höhe): nichts nachzuzeichnen, sonst liefe das jedes Bild weiter.
        let off = |l: &std::ops::Range<usize>| !(l.start <= out.lines.start && out.lines.end <= l.end);
        if !out.lines.is_empty() && decor.1.as_ref().is_some_and(off) {
            ui.ctx().request_repaint();
        }
        // Im Vergleich folgt die andere Seite über die Zuordnung der Abschnitte.
        let top_line = out.scrolled.map(|(top, _)| editor::row_to_line_f(doc, view, top));
        let mapped = top_line.and_then(|l| Some(diff::map_line(&self.compare_shown()?.hunks, pane == 0, l)));
        if out.focused {
            self.active_pane = pane;
        }
        if pane == self.active_pane {
            self.editor_focused = out.focused;
            self.table_focused = false;
        }
        if let Some(clip) = out.clipboard {
            ui.ctx().copy_text(clip);
        }
        if out.zoom > 1.001 {
            self.pending.push(Action::ZoomIn);
        } else if out.zoom < 0.999 {
            self.pending.push(Action::ZoomOut);
        }
        if let Some((top, x)) = out.scrolled {
            if self.is_split() && (self.sync_v || self.sync_h) {
                let other = &mut self.panes[1 - pane];
                let a = other.active;
                if let Some(o) = other.tabs.get_mut(a) {
                    if self.sync_v {
                        o.top_row = match (mapped, self.docs.get(&o.doc)) {
                            (Some(line), Some(od)) => editor::line_to_row_f(od, o, line),
                            _ => top,
                        };
                    }
                    if self.sync_h {
                        o.scroll_x = x;
                    }
                }
            }
        }
        if let Some(pos) = out.context_menu {
            self.active_pane = pane;
            self.open_spell_menu_at(pos);
        }
        let pending = &mut self.pending;
        let spell_menu = self.spell_menu.as_ref().filter(|m| m.doc == doc_id);
        resp.context_menu(|ui| {
            ui.set_min_width(190.0);
            if let Some(m) = spell_menu {
                spell_entries(ui, pending, m);
            }
            mi(ui, pending, &crate::t!("menu.cut"), "Ctrl+X", Action::Cmd(Cmd::Cut));
            mi(ui, pending, &crate::t!("menu.copy"), "Ctrl+C", Action::Cmd(Cmd::Copy));
            mi(ui, pending, &crate::t!("menu.paste"), "Ctrl+V", Action::Paste);
            mi(ui, pending, &crate::t!("menu.delete"), "Del", Action::Cmd(Cmd::DeleteSelection));
            ui.separator();
            mi(ui, pending, &crate::t!("menu.select_all"), "Ctrl+A", Action::Cmd(Cmd::SelectAll));
            ui.separator();
            mi(ui, pending, &crate::t!("menu.upper"), "Ctrl+Shift+U", Action::Cmd(Cmd::Case(CaseKind::Upper)));
            mi(ui, pending, &crate::t!("menu.lower"), "Ctrl+U", Action::Cmd(Cmd::Case(CaseKind::Lower)));
            mi(ui, pending, &crate::t!("menu.toggle_comment"), "Ctrl+Q", Action::Cmd(Cmd::Comment(None)));
        });
    }

    /// Umschalter „Text | Tabelle“ über der Ansicht. Liefert die angeklickte Wahl (true = Tabelle).
    fn view_switch(&mut self, ui: &mut Ui, pane: usize, rect: Rect, is_table: bool) -> Option<bool> {
        let c = chrome(self.settings.theme);
        let retro = self.settings.theme.retro();
        let font = FontId::proportional(if retro { 13.0 } else { 13.5 });
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, c.panel);
        let labels = [crate::t!("table.view_text"), crate::t!("table.view_table")];
        let widths: Vec<f32> = labels
            .iter()
            .map(|l| ui.fonts(|f| f.layout_no_wrap(l.clone(), font.clone(), c.text).size().x) + 22.0)
            .collect();
        let h = rect.height() - 6.0;
        let mut x = rect.left() + 2.0;
        let y = rect.top() + 2.0;
        let mut picked = None;
        let whole = Rect::from_min_size(pos2(x, y), vec2(widths.iter().sum(), h));
        if !retro {
            painter.rect_filled(whole, 3.0, c.tab_inactive);
        }
        for (i, label) in labels.iter().enumerate() {
            let on = (i == 1) == is_table;
            let r = Rect::from_min_size(pos2(x, y), vec2(widths[i], h));
            let resp = ui
                .interact(r, ui.id().with(("view_switch", pane, i)), Sense::click())
                .on_hover_text(crate::t!("table.switch_tip"));
            if resp.clicked() {
                picked = Some(i == 1);
            }
            if retro {
                // Klassisch: zwei Knöpfe, der gewählte eingedrückt.
                if on {
                    painter.rect_filled(r, 0.0, theme::W98_LIGHT);
                }
                theme::bevel_thin(&painter, r, !on);
            } else if on {
                painter.rect_filled(r.shrink(2.0), 2.0, c.tab_active);
                painter.rect_stroke(r.shrink(2.0), 2.0, Stroke::new(1.0_f32, c.line), StrokeKind::Inside);
            } else if resp.hovered() {
                painter.rect_filled(r.shrink(2.0), 2.0, c.hover);
            }
            let tc = if on || retro { c.text } else { c.text_dim };
            painter.text(r.center(), Align2::CENTER_CENTER, label, font.clone(), tc);
            x += widths[i];
        }
        picked
    }

    fn tab_bar(&mut self, ui: &mut Ui, pane: usize, rect: Rect) {
        let c = chrome(self.settings.theme);
        let retro = self.settings.theme.retro();
        let glass = self.settings.theme.glass();
        let dark = self.settings.theme.is_dark();
        let font = FontId::proportional(if self.settings.theme.retro() { 13.0 } else { 14.0 });
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, c.panel);
        let ctx = ui.ctx().clone();
        let scroll_w = 46.0;
        let names: Vec<(String, bool, bool, u64)> = self.panes[pane]
            .tabs
            .iter()
            .map(|v| {
                let d = &self.docs[&v.doc];
                (d.name(), d.is_modified(), d.read_only, v.uid)
            })
            .collect();
        let widths: Vec<f32> = names
            .iter()
            .map(|(n, modified, read_only, _)| {
                let w = ctx.fonts(|f| f.layout_no_wrap(n.clone(), font.clone(), Color32::WHITE).size().x);
                let marks = if *read_only { 16.0 } else { 0.0 } + if *modified { 13.0 } else { 0.0 };
                (w + marks + 40.0).max(96.0)
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + widths.len() as f32 * 2.0;
        let overflow = total > rect.width();
        let bar = if overflow {
            Rect::from_min_max(rect.min, pos2(rect.right() - scroll_w, rect.bottom()))
        } else {
            rect
        };
        let max_scroll = (total - bar.width()).max(0.0);
        let bar_resp = ui.interact(bar, ui.id().with(("tabs", pane)), Sense::hover());
        if bar_resp.hovered() {
            let d = ui.input(|i| i.smooth_scroll_delta);
            self.panes[pane].scroll -= d.y + d.x;
        }
        self.panes[pane].scroll = self.panes[pane].scroll.clamp(0.0, max_scroll);
        let scroll = self.panes[pane].scroll;
        let active = self.panes[pane].active;
        let tp = painter.with_clip_rect(bar);
        let mut x = rect.left() - scroll;
        let pointer = ui.input(|i| i.pointer.hover_pos());
        for (i, (name, modified, read_only, uid)) in names.iter().enumerate() {
            let w = widths[i];
            let is_active = i == active;
            let tr = Rect::from_min_max(pos2(x, rect.top() + if is_active { 0.0 } else { 2.0 }), pos2(x + w, rect.bottom()));
            x += w + 2.0;
            if tr.right() < bar.left() || tr.left() > bar.right() {
                continue;
            }
            let id = ui.id().with(("tab", *uid));
            let resp = ui.interact(tr.intersect(bar), id, Sense::click_and_drag());
            let hover_tab = pointer.is_some_and(|p| tr.contains(p));
            if glass {
                // Glas: aktiver Tab als schwebende Pille, die anderen nur beim Überfahren getönt.
                let pill = Rect::from_min_max(pos2(tr.left() + 1.0, rect.top() + 3.0), pos2(tr.right() - 1.0, rect.bottom() - 3.0));
                if is_active {
                    tp.extend(theme::glass_shapes(pill, 8.0, dark));
                } else if hover_tab {
                    tp.rect_filled(pill, 8.0, c.hover.gamma_multiply(0.6));
                }
            } else {
                let fill = if is_active {
                    c.tab_active
                } else if hover_tab {
                    c.tab_inactive.gamma_multiply(1.1)
                } else {
                    c.tab_inactive
                };
                tp.rect_filled(tr, 0.0, fill);
            }
            if retro {
                // Karteireiter: links und oben hell, rechts Schatten, unten offen.
                let (l, t, r, b) = (tr.left() + 0.5, tr.top() + 0.5, tr.right() - 0.5, tr.bottom());
                tp.line_segment([pos2(l, b), pos2(l, t)], Stroke::new(1.0_f32, theme::W98_WHITE));
                tp.line_segment([pos2(l, t), pos2(r, t)], Stroke::new(1.0_f32, theme::W98_WHITE));
                tp.line_segment([pos2(r, t), pos2(r, b)], Stroke::new(1.0_f32, theme::W98_DARK));
                tp.line_segment([pos2(r - 1.0, t + 1.0), pos2(r - 1.0, b)], Stroke::new(1.0_f32, theme::W98_SHADOW));
            } else if is_active && !glass {
                // Akzent unten in der Farbe des Designs.
                tp.rect_filled(Rect::from_min_max(pos2(tr.left(), tr.bottom() - 2.0), tr.max), 0.0, c.accent);
            }
            let text_col = if is_active { c.text } else { c.tab_text };
            let mut tx = tr.left() + 10.0;
            if *read_only {
                let lock = Rect::from_min_size(pos2(tx - 2.0, tr.center().y - 8.0), vec2(16.0, 16.0));
                icons::paint_lock(&tp, lock, c.text_dim);
                tx += 16.0;
            }
            if *modified {
                tp.circle_filled(pos2(tx + 3.5, tr.center().y + 0.5), 3.5, if retro { text_col } else { c.accent });
                tx += 13.0;
            }
            tp.text(
                pos2(tx, tr.center().y),
                Align2::LEFT_CENTER,
                name,
                font.clone(),
                text_col,
            );
            let close = Rect::from_center_size(pos2(tr.right() - 12.0, tr.center().y), vec2(16.0, 16.0));
            let over_close = pointer.is_some_and(|p| close.contains(p));
            if hover_tab {
                if over_close {
                    tp.rect_filled(close, 2.0, Color32::from_rgb(0xD8, 0x50, 0x40));
                }
                let col = if over_close { Color32::WHITE } else { c.text_dim };
                if !icons::paint_glyph(&tp, close, icons::GLYPH_CLOSE, 9.0, col) {
                    let k = close.center();
                    let st = Stroke::new(1.3_f32, col);
                    tp.line_segment([k + vec2(-3.5, -3.5), k + vec2(3.5, 3.5)], st);
                    tp.line_segment([k + vec2(3.5, -3.5), k + vec2(-3.5, 3.5)], st);
                }
            }
            if resp.clicked() {
                self.pending.push(if over_close { Action::CloseTab(pane, i) } else { Action::ActivateTab(pane, i) });
            }
            if resp.middle_clicked() {
                self.pending.push(Action::CloseTab(pane, i));
            }
            if resp.secondary_clicked() {
                self.pending.push(Action::ActivateTab(pane, i));
            }
            if resp.drag_started() {
                self.tab_drag = Some((pane, i));
            }
            if resp.dragged() {
                if let (Some((dp, di)), Some(p)) = (self.tab_drag, ui.input(|inp| inp.pointer.hover_pos())) {
                    if dp == pane {
                        // Mit dem Nachbarn tauschen, sobald die Maus über ihm steht.
                        let mut cx = rect.left() - scroll;
                        for (j, wj) in widths.iter().enumerate() {
                            let mid = cx + wj * 0.5;
                            if (j > di && p.x > mid && j == di + 1) || (j < di && p.x < mid && j + 1 == di) {
                                self.panes[pane].tabs.swap(di, j);
                                if self.panes[pane].active == di {
                                    self.panes[pane].active = j;
                                } else if self.panes[pane].active == j {
                                    self.panes[pane].active = di;
                                }
                                self.tab_drag = Some((pane, j));
                                break;
                            }
                            cx += wj + 2.0;
                        }
                    }
                }
            }
            if resp.drag_stopped() {
                self.tab_drag = None;
            }
            let pending = &mut self.pending;
            resp.context_menu(|ui| {
                ui.set_min_width(210.0);
                mi(ui, pending, &crate::t!("menu.close"), "Ctrl+W", Action::CloseTab(pane, i));
                mi(ui, pending, &crate::t!("menu.close_others"), "", Action::CloseOthersOf(pane, i));
                ui.separator();
                mi(ui, pending, &crate::t!("menu.save"), "Ctrl+S", Action::Save);
                mi(ui, pending, &crate::t!("menu.save_as"), "", Action::SaveAs);
                mi(ui, pending, &crate::t!("menu.rename"), "", Action::Rename);
                mi(ui, pending, &crate::t!("menu.reload"), "", Action::Reload);
                ui.separator();
                mi(ui, pending, &crate::t!("tab.copy_full_path"), "", Action::CopyFullPath);
                mi(ui, pending, &crate::t!("tab.copy_file_name"), "", Action::CopyFileName);
                mi(ui, pending, &crate::t!("tab.copy_dir_path"), "", Action::CopyDirPath);
                ui.separator();
                mi(ui, pending, &crate::t!("tab.move_other"), "", Action::MoveToOther);
                mi(ui, pending, &crate::t!("tab.clone_other"), "", Action::CloneToOther);
            });
        }
        let free = Rect::from_min_max(pos2(x.max(bar.left()), rect.top()), bar.max);
        if free.width() > 4.0 && ui.interact(free, ui.id().with(("tabs_free", pane)), Sense::click()).double_clicked() {
            self.pending.push(Action::New);
        }
        if overflow {
            let bw = 22.0;
            let right = rect.right();
            for (k, label) in [(1.0_f32, "◀"), (0.0, "▶")] {
                let br = Rect::from_min_size(pos2(right - bw * (k + 1.0) - 1.0, rect.top() + 4.0), vec2(bw, rect.height() - 8.0));
                let r = ui.interact(br, ui.id().with(("tabscroll", pane, label)), Sense::click());
                painter.rect_filled(br, 0.0, if r.hovered() { c.hover } else { c.menu });
                painter.rect_stroke(br, 0.0, Stroke::new(1.0_f32, c.line), StrokeKind::Inside);
                painter.text(br.center(), Align2::CENTER_CENTER, label, FontId::proportional(9.0), c.text);
                if r.clicked() {
                    self.panes[pane].scroll += if k > 0.5 { -120.0 } else { 120.0 };
                }
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let narrow = self.menu_width + 70.0 > width;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let bar = egui::menu::bar(ui, |ui| {
                ui.spacing_mut().button_padding = vec2(9.0, 4.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                self.menus(ui);
                if !narrow {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.window_buttons(ui));
                }
            });
            if !narrow {
                self.menu_width = self.measure_menus(ui.ctx());
            }
            let _ = bar;
            if narrow {
                self.menu_width = self.measure_menus(ui.ctx());
                ui.allocate_ui_with_layout(vec2(width, 20.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    flat(ui);
                    self.window_buttons(ui);
                });
            }
        });
    }

    fn measure_menus(&self, ctx: &Context) -> f32 {
        let mut names = vec![
            crate::t!("menu.file"),
            crate::t!("menu.edit"),
            crate::t!("menu.view"),
            crate::t!("menu.search"),
            crate::t!("menu.document"),
            crate::t!("menu.tools"),
            crate::t!("menu.help"),
        ];
        if self.cur_view().table.is_some() {
            names.push(crate::t!("table.menu"));
        }
        let font = FontId::proportional(if self.settings.theme.retro() { 13.0 } else { 14.0 });
        names
            .iter()
            .map(|n| ctx.fonts(|f| f.layout_no_wrap(n.clone(), font.clone(), Color32::WHITE).size().x) + 18.0)
            .sum()
    }

    /// Dokumentliste und Tab-schließen ganz rechts.
    fn window_buttons(&mut self, ui: &mut Ui) {
        let c = chrome(self.settings.theme);
        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, c.hover);
        }
        let x_col = Color32::from_rgb(0x50, 0x70, 0xA0);
        if !icons::paint_glyph(ui.painter(), r, icons::GLYPH_CLOSE, 12.0, x_col) {
            let k = r.center();
            let st = Stroke::new(1.3_f32, x_col);
            ui.painter().line_segment([k + vec2(-4.5, -4.5), k + vec2(4.5, 4.5)], st);
            ui.painter().line_segment([k + vec2(4.5, -4.5), k + vec2(-4.5, 4.5)], st);
        }
        if resp.on_hover_text(crate::t!("tab.close_current")).clicked() {
            self.pending.push(Action::Close);
        }
        let names: Vec<(usize, usize, String)> = (0..2)
            .flat_map(|p| {
                self.panes[p]
                    .tabs
                    .iter()
                    .enumerate()
                    .map(move |(i, v)| (p, i, v.doc))
                    .collect::<Vec<_>>()
            })
            .map(|(p, i, id)| (p, i, self.docs[&id].name()))
            .collect();
        let pending = &mut self.pending;
        ui.menu_button(icons::rich(icons::GLYPH_CHEVRON_DOWN, "▼", 12.0), |ui| {
            ui.set_min_width(180.0);
            for (p, i, name) in &names {
                mi(ui, pending, name, "", Action::ActivateTab(*p, *i));
            }
        });
    }

    fn menus(&mut self, ui: &mut Ui) {
        let (o, doc_has_path, undo_ok, redo_ok, read_only, monitoring) = {
            let d = self.cur_doc();
            (
                self.settings.ed.clone(),
                d.path.is_some(),
                !d.undo.is_empty(),
                !d.redo.is_empty(),
                d.read_only,
                d.monitor,
            )
        };
        let in_table = self.cur_view().table.is_some();
        let recent = self.settings.recent.clone();
        let closed_empty = self.closed.is_empty();
        let (cur_enc, cur_eol, cur_lang) = {
            let d = self.cur_doc();
            (d.enc, d.eol, d.hl.language.clone())
        };
        let doc_names: Vec<(usize, usize, String)> = (0..2)
            .flat_map(|p| self.panes[p].tabs.iter().enumerate().map(move |(i, v)| (p, i, v.doc)).collect::<Vec<_>>())
            .map(|(p, i, id)| (p, i, self.docs[&id].name()))
            .collect();
        let (show_map, show_funcs, show_folder, sync_v, sync_h, on_top, fullscreen, cur_theme) =
            (self.show_map, self.show_funcs, self.show_folder, self.sync_v, self.sync_h, self.on_top, self.fullscreen, self.settings.theme);
        let md_on = self.md_preview.is_some();
        let can_md = md_on || crate::ui_preview::pane0_is_markdown(self);
        let (cur_table, can_table) = (self.cur_view().table.is_some(), !self.cur_doc().large);
        let table_cmds = self.table_cmd_state();
        let cmp_on = self.compare.is_some();
        let (spell_on, can_spell, spell_code) = {
            let d = self.cur_doc();
            let code = crate::spell::doc_code(d);
            (crate::spell::spell_enabled(d), !cur_table && !d.large, code)
        };
        let spell_langs = self.speller.languages();
        let p = &mut self.pending;

        ui.menu_button(crate::t!("menu.file"), |ui| {
            ui.set_min_width(250.0);
            mi(ui, p, &crate::t!("menu.new"), "Ctrl+N", Action::New);
            mi(ui, p, &crate::t!("menu.open"), "Ctrl+O", Action::Open);
            ui.menu_button(crate::t!("menu.recent"), |ui| {
                ui.set_min_width(300.0);
                if recent.is_empty() {
                    ui.add_enabled(false, Button::new(crate::t!("menu.recent_none")));
                }
                for r in &recent {
                    mi(ui, p, r, "", Action::OpenPath(r.into()));
                }
            });
            mi_en(ui, p, &crate::t!("reopen.menu"), "Ctrl+Shift+T", !closed_empty, Action::ReopenClosed);
            mi_en(ui, p, &crate::t!("menu.reload"), "", doc_has_path, Action::Reload);
            ui.separator();
            mi(ui, p, &crate::t!("menu.save"), "Ctrl+S", Action::Save);
            mi(ui, p, &crate::t!("menu.save_as"), "Ctrl+Alt+S", Action::SaveAs);
            mi(ui, p, &crate::t!("menu.save_copy"), "", Action::SaveCopy);
            mi(ui, p, &crate::t!("menu.save_all"), "Ctrl+Shift+S", Action::SaveAll);
            mi(ui, p, &crate::t!("menu.rename"), "", Action::Rename);
            ui.separator();
            mi(ui, p, &crate::t!("menu.close"), "Ctrl+W", Action::Close);
            mi(ui, p, &crate::t!("menu.close_all"), "Ctrl+Shift+W", Action::CloseAll);
            mi(ui, p, &crate::t!("menu.close_others"), "", Action::CloseOthers);
            ui.separator();
            let (files, shell) = if cfg!(windows) {
                (crate::t!("menu.show_explorer"), crate::t!("menu.open_cmd"))
            } else {
                (crate::t!("menu.show_file_manager"), crate::t!("menu.open_terminal"))
            };
            mi_en(ui, p, &files, "", doc_has_path, Action::OpenExplorer);
            mi_en(ui, p, &shell, "", doc_has_path, Action::OpenTerminal);
            mi(ui, p, &crate::t!("menu.pick_workspace"), "", Action::PickWorkspace);
            mi(ui, p, &crate::t!("menu.print"), "Ctrl+P", Action::Print);
            ui.separator();
            mi(ui, p, &crate::t!("menu.preferences"), "", Action::Preferences);
            ui.separator();
            mi(ui, p, &crate::t!("menu.exit"), "Alt+F4", Action::Exit);
        });

        ui.menu_button(crate::t!("menu.edit"), |ui| {
            ui.set_min_width(250.0);
            mi_en(ui, p, &crate::t!("menu.undo"), "Ctrl+Z", undo_ok && !read_only, Action::Cmd(Cmd::Undo));
            mi_en(ui, p, &crate::t!("menu.redo"), "Ctrl+Y", redo_ok && !read_only, Action::Cmd(Cmd::Redo));
            ui.separator();
            mi(ui, p, &crate::t!("menu.cut"), "Ctrl+X", Action::Cmd(Cmd::Cut));
            mi(ui, p, &crate::t!("menu.copy"), "Ctrl+C", Action::Cmd(Cmd::Copy));
            mi(ui, p, &crate::t!("menu.paste"), "Ctrl+V", Action::Paste);
            mi(ui, p, &crate::t!("menu.delete"), "Del", Action::Cmd(Cmd::DeleteSelection));
            mi(ui, p, &crate::t!("menu.select_all"), "Ctrl+A", Action::Cmd(Cmd::SelectAll));
            ui.separator();
            // Zeilen- und Textbefehle wirken auf die Schreibmarke im Text: in der Tabelle grau.
            ui.add_enabled_ui(!cur_table, |ui| {
                ui.menu_button(crate::t!("menu.lines"), |ui| {
                    ui.set_min_width(240.0);
                    mi(ui, p, &crate::t!("menu.dup_line"), "Ctrl+D", Action::Cmd(Cmd::DuplicateLines));
                    mi(ui, p, &crate::t!("menu.del_line"), "Ctrl+L", Action::Cmd(Cmd::DeleteLines));
                    mi(ui, p, &crate::t!("menu.line_up"), "Ctrl+Shift+Up", Action::Cmd(Cmd::MoveLinesUp));
                    mi(ui, p, &crate::t!("menu.line_down"), "Ctrl+Shift+Down", Action::Cmd(Cmd::MoveLinesDown));
                    mi(ui, p, &crate::t!("menu.join_lines"), "Ctrl+J", Action::Cmd(Cmd::JoinLines));
                    ui.separator();
                    mi(ui, p, &crate::t!("menu.sort_asc"), "", Action::Cmd(Cmd::SortLines { descending: false, ignore_case: false }));
                    mi(ui, p, &crate::t!("menu.sort_desc"), "", Action::Cmd(Cmd::SortLines { descending: true, ignore_case: false }));
                    mi(ui, p, &crate::t!("menu.sort_asc_nocase"), "", Action::Cmd(Cmd::SortLines { descending: false, ignore_case: true }));
                    ui.separator();
                    mi(ui, p, &crate::t!("menu.dedup"), "", Action::Cmd(Cmd::DedupLines));
                    mi(ui, p, &crate::t!("menu.remove_empty"), "", Action::Cmd(Cmd::RemoveEmptyLines { blank_too: false }));
                    mi(ui, p, &crate::t!("menu.remove_blank"), "", Action::Cmd(Cmd::RemoveEmptyLines { blank_too: true }));
                });
                ui.menu_button(crate::t!("menu.case"), |ui| {
                    mi(ui, p, &crate::t!("menu.upper"), "Ctrl+Shift+U", Action::Cmd(Cmd::Case(CaseKind::Upper)));
                    mi(ui, p, &crate::t!("menu.lower"), "Ctrl+U", Action::Cmd(Cmd::Case(CaseKind::Lower)));
                    mi(ui, p, &crate::t!("menu.proper"), "", Action::Cmd(Cmd::Case(CaseKind::Proper)));
                    mi(ui, p, &crate::t!("menu.invert"), "", Action::Cmd(Cmd::Case(CaseKind::Invert)));
                });
                ui.menu_button(crate::t!("menu.indent"), |ui| {
                    mi(ui, p, &crate::t!("menu.indent_more"), "Tab", Action::Cmd(Cmd::Indent));
                    mi(ui, p, &crate::t!("menu.indent_less"), "Shift+Tab", Action::Cmd(Cmd::Outdent));
                });
                ui.menu_button(crate::t!("menu.whitespace"), |ui| {
                    mi(ui, p, &crate::t!("menu.trim_trailing"), "", Action::Cmd(Cmd::TrimTrailing));
                    mi(ui, p, &crate::t!("menu.trim_leading"), "", Action::Cmd(Cmd::TrimLeading));
                    mi(ui, p, &crate::t!("menu.tabs_to_spaces"), "", Action::Cmd(Cmd::TabsToSpaces));
                    mi(ui, p, &crate::t!("menu.spaces_to_tabs"), "", Action::Cmd(Cmd::LeadingSpacesToTabs));
                });
                ui.menu_button(crate::t!("menu.comment"), |ui| {
                    ui.set_min_width(240.0);
                    mi(ui, p, &crate::t!("menu.toggle_line_comment"), "Ctrl+Q", Action::Cmd(Cmd::Comment(None)));
                    mi(ui, p, &crate::t!("menu.comment_line"), "Ctrl+K", Action::Cmd(Cmd::Comment(Some(true))));
                    mi(ui, p, &crate::t!("menu.uncomment"), "Ctrl+Shift+K", Action::Cmd(Cmd::Comment(Some(false))));
                    mi(ui, p, &crate::t!("menu.block_comment"), "Ctrl+Shift+Q", Action::Cmd(Cmd::BlockComment));
                });
            });
            ui.menu_button(crate::t!("menu.clipboard"), |ui| {
                mi(ui, p, &crate::t!("menu.full_path"), "", Action::CopyFullPath);
                mi(ui, p, &crate::t!("menu.file_name"), "", Action::CopyFileName);
                mi(ui, p, &crate::t!("menu.dir_path"), "", Action::CopyDirPath);
            });
            ui.separator();
            mi_en(ui, p, &crate::t!("menu.autocomplete"), "Ctrl+Space", !cur_table, Action::Autocomplete);
            mi_en(ui, p, &crate::t!("menu.column_editor"), "Alt+C", !cur_table, Action::ColumnEditor);
            mi_en(ui, p, &crate::t!("menu.datetime"), "", !cur_table, Action::InsertDateTime);
        });

        ui.menu_button(crate::t!("menu.view"), |ui| {
            ui.set_min_width(250.0);
            ui.menu_button(crate::t!("menu.theme"), |ui| {
                ui.set_min_width(170.0);
                for t in ThemeId::ALL {
                    check(ui, p, &t.label(), cur_theme == t, "", Action::SetTheme(t));
                }
            });
            ui.menu_button(crate::t!("menu.zoom"), |ui| {
                mi(ui, p, &crate::t!("menu.zoom_in"), "Ctrl+Plus", Action::ZoomIn);
                mi(ui, p, &crate::t!("menu.zoom_out"), "Ctrl+Minus", Action::ZoomOut);
                mi(ui, p, &crate::t!("menu.zoom_reset"), "Ctrl+0", Action::ZoomReset);
            });
            check(ui, p, &crate::t!("menu.fullscreen"), fullscreen, "F11", Action::ToggleFullscreen);
            check(ui, p, &crate::t!("menu.on_top"), on_top, "", Action::ToggleOnTop);
            ui.separator();
            let b = Button::new(crate::t!("table.menu_toggle")).selected(cur_table);
            if ui.add_enabled(can_table, b).clicked() {
                p.push(Action::ToggleTable);
                ui.close_menu();
            }
            ui.add_enabled_ui(can_md, |ui| {
                check(ui, p, &crate::t!("md.menu"), md_on, "Ctrl+Shift+M", Action::ToggleMarkdownPreview);
            });
            ui.add_enabled_ui(can_spell, |ui| {
                check(ui, p, &crate::t!("spell.menu_check"), spell_on, "", Action::ToggleSpell);
            });
            ui.separator();
            check(ui, p, &crate::t!("menu.wrap"), o.wrap, "", Action::ToggleWrap);
            check(ui, p, &crate::t!("menu.line_numbers"), o.line_numbers, "", Action::ToggleLineNumbers);
            check(ui, p, &crate::t!("menu.indent_guides"), o.indent_guides, "", Action::ToggleGuides);
            ui.menu_button(crate::t!("menu.invisibles"), |ui| {
                check(ui, p, &crate::t!("menu.show_ws"), o.show_ws, "", Action::ToggleWs);
                check(ui, p, &crate::t!("menu.show_eol"), o.show_eol, "", Action::ToggleEol);
                check(ui, p, &crate::t!("menu.show_all"), o.show_ws && o.show_eol, "", Action::ToggleAllSymbols);
            });
            ui.menu_button(crate::t!("menu.fold"), |ui| {
                ui.set_min_width(240.0);
                mi(ui, p, &crate::t!("menu.fold_toggle"), "Ctrl+Alt+F", Action::FoldCurrent);
                mi(ui, p, &crate::t!("menu.fold_all"), "Alt+0", Action::FoldAll);
                mi(ui, p, &crate::t!("menu.unfold_all"), "Alt+Shift+0", Action::UnfoldAll);
            });
            ui.separator();
            check(ui, p, &crate::t!("menu.map"), show_map, "", Action::ToggleMap);
            check(ui, p, &crate::t!("menu.outline"), show_funcs, "", Action::ToggleFuncs);
            check(ui, p, &crate::t!("menu.project_folder"), show_folder, "", Action::ToggleFolder);
            ui.separator();
            ui.menu_button(crate::t!("menu.split"), |ui| {
                ui.set_min_width(230.0);
                mi(ui, p, &crate::t!("menu.move_other"), "", Action::MoveToOther);
                mi(ui, p, &crate::t!("menu.clone_other"), "", Action::CloneToOther);
                ui.separator();
                check(ui, p, &crate::t!("menu.sync_v"), sync_v, "", Action::ToggleSyncV);
                check(ui, p, &crate::t!("menu.sync_h"), sync_h, "", Action::ToggleSyncH);
            });
            mi(ui, p, &crate::t!("diff.menu"), "Ctrl+Shift+D", Action::CompareDialog);
            mi_en(ui, p, &crate::t!("diff.end"), "", cmp_on, Action::CompareEnd);
            mi_en(ui, p, &crate::t!("diff.next"), "F8", cmp_on, Action::DiffNext);
            mi_en(ui, p, &crate::t!("diff.prev"), "Shift+F8", cmp_on, Action::DiffPrev);
            ui.menu_button(crate::t!("menu.tabs"), |ui| {
                ui.set_min_width(190.0);
                mi(ui, p, &crate::t!("menu.next_tab"), "Ctrl+Tab", Action::NextTab);
                mi(ui, p, &crate::t!("menu.prev_tab"), "Ctrl+Shift+Tab", Action::PrevTab);
                ui.separator();
                for (pane, i, name) in &doc_names {
                    mi(ui, p, name, "", Action::ActivateTab(*pane, *i));
                }
            });
        });

        ui.menu_button(crate::t!("menu.search"), |ui| {
            ui.set_min_width(250.0);
            mi(ui, p, &crate::t!("menu.find"), "Ctrl+F", Action::ShowFind(FindTab::Find));
            mi(ui, p, &crate::t!("menu.replace"), "Ctrl+H", Action::ShowFind(FindTab::Replace));
            mi(ui, p, &crate::t!("menu.find_next"), "F3", Action::FindNext);
            mi(ui, p, &crate::t!("menu.find_prev"), "Shift+F3", Action::FindPrev);
            mi(ui, p, &crate::t!("menu.find_selected"), "Ctrl+F3", Action::FindSelectedNext);
            mi(ui, p, &crate::t!("menu.find_in_files"), "Ctrl+Shift+F", Action::ShowFind(FindTab::Files));
            ui.separator();
            mi(ui, p, &crate::t!("menu.mark"), "Ctrl+M", Action::ShowFind(FindTab::Mark));
            mi(ui, p, &crate::t!("menu.clear_marks"), "", Action::ClearMarks);
            ui.menu_button(crate::t!("menu.bookmarks"), |ui| {
                ui.set_min_width(230.0);
                mi(ui, p, &crate::t!("menu.bm_toggle"), "Ctrl+F2", Action::BookmarkToggle);
                mi(ui, p, &crate::t!("menu.bm_next"), "F2", Action::BookmarkNext);
                mi(ui, p, &crate::t!("menu.bm_prev"), "Shift+F2", Action::BookmarkPrev);
                mi(ui, p, &crate::t!("menu.bm_clear"), "", Action::BookmarksClear);
                mi(ui, p, &crate::t!("menu.bm_invert"), "", Action::BookmarksInvert);
                ui.separator();
                mi(ui, p, &crate::t!("menu.bm_copy"), "", Action::BookmarksCopyLines);
                mi(ui, p, &crate::t!("menu.bm_delete"), "", Action::BookmarksDeleteLines);
            });
            ui.separator();
            mi(ui, p, &crate::t!("menu.goto"), "Ctrl+G", Action::GoToDialog);
            mi(ui, p, &crate::t!("menu.match_brace"), "Ctrl+B", Action::MatchBrace);
        });

        // Nur solange der Tab als Tabelle gezeigt wird.
        if let Some(state) = table_cmds {
            ui.menu_button(crate::t!("table.menu"), |ui| {
                ui.set_min_width(260.0);
                if let Some(c) = crate::ui_table::menu_items(ui, &state) {
                    p.push(Action::Table(c));
                }
            });
        }

        ui.menu_button(crate::t!("menu.document"), |ui| {
            ui.set_min_width(230.0);
            ui.menu_button(crate::t!("menu.language"), |ui| language_menu(ui, p, cur_lang.as_deref()));
            ui.menu_button(crate::t!("menu.encoding"), |ui| encoding_menu(ui, p, cur_enc));
            ui.menu_button(crate::t!("menu.convert"), |ui| {
                ui.set_min_width(200.0);
                for e in [Enc::Utf8, Enc::Utf8Bom, Enc::Utf16Le, Enc::Utf16Be, Enc::Ansi] {
                    mi(ui, p, e.label().as_str(), "", Action::Convert(e));
                }
            });
            ui.menu_button(crate::t!("menu.eol"), |ui| eol_menu(ui, p, cur_eol));
            ui.menu_button(crate::t!("spell.menu_lang"), |ui| {
                ui.set_min_width(200.0);
                for code in &spell_langs {
                    let label = match code.as_str() {
                        "de-DE" => crate::t!("spell.lang_de"),
                        "en-US" => crate::t!("spell.lang_en"),
                        "fr-FR" => crate::t!("spell.lang_fr"),
                        _ => code.clone(),
                    };
                    check(ui, p, &label, *code == spell_code, "", Action::SetSpellLang(code.clone()));
                }
                ui.separator();
                mi(ui, p, &crate::t!("spell.import"), "", Action::ImportDictionary);
            });
            ui.separator();
            check(ui, p, &crate::t!("menu.read_only"), read_only, "", Action::ToggleReadOnly);
            check(ui, p, &crate::t!("menu.monitor"), monitoring, "", Action::ToggleMonitor);
            ui.separator();
            mi(ui, p, &crate::t!("menu.summary"), "", Action::Summary);
        });

        ui.menu_button(crate::t!("menu.tools"), |ui| {
            ui.set_min_width(180.0);
            ui.add_enabled_ui(!in_table, |ui| {
                ui.menu_button(crate::t!("codec.menu"), |ui| {
                    use crate::codec::Codec;
                    ui.set_min_width(200.0);
                    mi(ui, p, &crate::t!("codec.base64_encode"), "", Action::Codec(Codec::Base64Encode));
                    mi(ui, p, &crate::t!("codec.base64_decode"), "", Action::Codec(Codec::Base64Decode));
                    ui.separator();
                    mi(ui, p, &crate::t!("codec.url_encode"), "", Action::Codec(Codec::UrlEncode));
                    mi(ui, p, &crate::t!("codec.url_decode"), "", Action::Codec(Codec::UrlDecode));
                    ui.separator();
                    mi(ui, p, &crate::t!("codec.html_encode"), "", Action::Codec(Codec::HtmlEncode));
                    mi(ui, p, &crate::t!("codec.html_decode"), "", Action::Codec(Codec::HtmlDecode));
                });
            });
            ui.add_enabled_ui(!in_table, |ui| {
                ui.menu_button(crate::t!("format.menu"), |ui| {
                    use crate::format::FormatKind;
                    ui.set_min_width(200.0);
                    mi(ui, p, &crate::t!("format.json_pretty"), "", Action::Format(FormatKind::JsonPretty));
                    mi(ui, p, &crate::t!("format.json_compact"), "", Action::Format(FormatKind::JsonCompact));
                    ui.separator();
                    mi(ui, p, &crate::t!("format.xml_pretty"), "", Action::Format(FormatKind::XmlPretty));
                    mi(ui, p, &crate::t!("format.xml_compact"), "", Action::Format(FormatKind::XmlCompact));
                });
            });
            ui.menu_button(crate::t!("menu.checksum"), |ui| {
                ui.set_min_width(160.0);
                ui.label(RichText::new(crate::t!("menu.checksum_of")).small().weak());
                mi(ui, p, "MD5", "", Action::Hash(HashKind::Md5));
                mi(ui, p, "SHA-1", "", Action::Hash(HashKind::Sha1));
                mi(ui, p, "SHA-256", "", Action::Hash(HashKind::Sha256));
                mi(ui, p, "SHA-512", "", Action::Hash(HashKind::Sha512));
            });
        });

        ui.menu_button(crate::t!("menu.help"), |ui| {
            ui.set_min_width(170.0);
            mi(ui, p, &crate::t!("menu.shortcuts"), "", Action::Shortcuts);
            mi(ui, p, &crate::t!("menu.check_updates"), "", Action::CheckUpdates);
            ui.separator();
            mi(ui, p, &crate::t!("menu.about"), "", Action::About);
        });
    }
}

/// Auswahl der Sprache, nach Anfangsbuchstaben gruppiert. Für Menü und Statuszeile.
fn language_menu(ui: &mut Ui, p: &mut Vec<Action>, cur: Option<&str>) {
    ui.set_min_width(170.0);
    check(ui, p, &crate::t!("common.plain_text"), cur.is_none(), "", Action::SetLanguage(None));
    ui.separator();
    let names = &highlight::engine().names;
    let mut letters: Vec<char> = names.iter().filter_map(|n| n.chars().next()).map(|c| c.to_ascii_uppercase()).collect();
    letters.dedup();
    for l in letters {
        ui.menu_button(l.to_string(), |ui| {
            ui.set_min_width(170.0);
            for n in names.iter().filter(|n| n.chars().next().map(|c| c.to_ascii_uppercase()) == Some(l)) {
                check(ui, p, n, cur == Some(n.as_str()), "", Action::SetLanguage(Some(n.clone())));
            }
        });
    }
}

/// Kodierung, mit der die Datei gelesen wird. Für Menü und Statuszeile.
fn encoding_menu(ui: &mut Ui, p: &mut Vec<Action>, cur: Enc) {
    ui.set_min_width(200.0);
    ui.label(RichText::new(crate::t!("menu.reread_as")).small().weak());
    for e in [Enc::Utf8, Enc::Utf8Bom, Enc::Utf16Le, Enc::Utf16Be, Enc::Ansi] {
        check(ui, p, e.label().as_str(), cur == e, "", Action::Encode(e));
    }
    ui.menu_button(crate::t!("menu.more_charsets"), |ui| {
        let list = fileio::legacy_list();
        let mut groups: Vec<&str> = list.iter().map(|x| x.0).collect();
        groups.dedup();
        for g in groups {
            ui.menu_button(g, |ui| {
                for (_, name, enc) in list.iter().filter(|x| x.0 == g) {
                    let e = Enc::Legacy(enc);
                    check(ui, p, name, cur == e, "", Action::Encode(e));
                }
            });
        }
    });
}

/// Zeilenende des Dokuments. Für Menü und Statuszeile.
fn eol_menu(ui: &mut Ui, p: &mut Vec<Action>, cur: Eol) {
    ui.set_min_width(170.0);
    for e in [Eol::Crlf, Eol::Lf, Eol::Cr] {
        check(ui, p, &e.label(), cur == e, "", Action::SetEol(e));
    }
}

impl App {
    fn toolbar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let (modified, undo_ok, redo_ok, has_sel, any_modified, read_only, monitor) = {
            let d = self.cur_doc();
            (
                d.is_modified(),
                !d.undo.is_empty(),
                !d.redo.is_empty(),
                // In der Tabelle ist immer mindestens die aktive Zelle ausgewählt.
                self.cur_view().table.is_some() || self.cur_view().sels.sels.iter().any(|s| !s.is_empty()),
                self.docs.values().any(|x| x.is_modified()),
                d.read_only,
                d.monitor,
            )
        };
        let o = self.settings.ed.clone();
        let theme_id = self.settings.theme;
        let c = chrome(theme_id);
        let (dark, retro) = (theme_id.is_dark(), theme_id.retro());
        let split = self.is_split();
        let (sync_v, sync_h, show_map, show_funcs, show_folder) =
            (self.sync_v, self.sync_h, self.show_map, self.show_funcs, self.show_folder);
        let p = &mut self.pending;
        let sep = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 22.0), Sense::hover());
            let x = r.center().x.round() - 0.5;
            ui.painter().line_segment([pos2(x, r.top() + 2.0), pos2(x, r.bottom() - 2.0)], Stroke::new(1.0_f32, c.line));
            if retro {
                // Eingeprägte Trennlinie: Schatten und Licht nebeneinander.
                ui.painter().line_segment([pos2(x + 1.0, r.top() + 2.0), pos2(x + 1.0, r.bottom() - 2.0)], Stroke::new(1.0_f32, theme::W98_WHITE));
            }
        };
        let tool = |ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, toggled: bool, action: Action, p: &mut Vec<Action>| {
            let (r, resp) = ui.allocate_exact_size(vec2(27.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
            let pressed = resp.is_pointer_button_down_on() && enabled;
            let mut icon_r = Rect::from_center_size(r.center(), vec2(18.0, 18.0));
            if retro {
                // Flache Knöpfe: erhaben beim Überfahren, vertieft wenn gedrückt oder eingeschaltet.
                if toggled || pressed {
                    ui.painter().rect_filled(r.shrink(1.0), 0.0, theme::W98_LIGHT);
                    theme::bevel_thin(ui.painter(), r.shrink(1.0), false);
                    icon_r = icon_r.translate(vec2(1.0, 1.0));
                } else if resp.hovered() && enabled {
                    theme::bevel_thin(ui.painter(), r.shrink(1.0), true);
                }
            } else if toggled {
                ui.painter().rect(r.shrink(1.0), 0.0, c.hover, Stroke::new(1.0_f32, c.hover_line), StrokeKind::Inside);
            } else if resp.hovered() && enabled {
                ui.painter().rect(r.shrink(1.0), 0.0, c.hover, Stroke::new(1.0_f32, c.hover_line), StrokeKind::Inside);
            }
            icons::paint(ui.painter(), icon_r, icon, enabled, dark, retro);
            if resp.on_hover_text(tip).clicked() {
                p.push(action);
            }
        };
        // Kurzinfo mit Tastenkürzel, z. B. "Neu (Strg+N)".
        // Gezeigt wird das wirksame Kürzel; ohne Kürzel nur die Beschreibung.
        let with_keys = |key: &str, keys: &str| match keymap::effective(keys) {
            k if k.is_empty() => crate::i18n::tr(key),
            k => crate::t!("tool.with_keys", label = crate::i18n::tr(key), keys = crate::i18n::keys(&k)),
        };
        ui.horizontal_centered(|ui| {
            tool(ui, Icon::New, &with_keys("menu.new", "Ctrl+N"), true, false, Action::New, p);
            tool(ui, Icon::Open, &with_keys("tool.open", "Ctrl+O"), true, false, Action::Open, p);
            tool(ui, Icon::Save, &with_keys("menu.save", "Ctrl+S"), modified, false, Action::Save, p);
            tool(ui, Icon::SaveAll, &crate::t!("menu.save_all"), any_modified, false, Action::SaveAll, p);
            tool(ui, Icon::Close, &with_keys("menu.close", "Ctrl+W"), true, false, Action::Close, p);
            tool(ui, Icon::CloseAll, &crate::t!("menu.close_all"), true, false, Action::CloseAll, p);
            tool(ui, Icon::Print, &with_keys("tool.print", "Ctrl+P"), true, false, Action::Print, p);
            sep(ui);
            tool(ui, Icon::Cut, &crate::t!("menu.cut"), has_sel && !read_only, false, Action::Cmd(Cmd::Cut), p);
            tool(ui, Icon::Copy, &crate::t!("menu.copy"), has_sel, false, Action::Cmd(Cmd::Copy), p);
            tool(ui, Icon::Paste, &crate::t!("menu.paste"), !read_only, false, Action::Paste, p);
            sep(ui);
            tool(ui, Icon::Undo, &with_keys("menu.undo", "Ctrl+Z"), undo_ok && !read_only, false, Action::Cmd(Cmd::Undo), p);
            tool(ui, Icon::Redo, &with_keys("menu.redo", "Ctrl+Y"), redo_ok && !read_only, false, Action::Cmd(Cmd::Redo), p);
            sep(ui);
            tool(ui, Icon::Find, &with_keys("tool.find", "Ctrl+F"), true, false, Action::ShowFind(FindTab::Find), p);
            tool(ui, Icon::Replace, &with_keys("tool.replace", "Ctrl+H"), true, false, Action::ShowFind(FindTab::Replace), p);
            sep(ui);
            tool(ui, Icon::ZoomIn, &crate::t!("menu.zoom_in"), true, false, Action::ZoomIn, p);
            tool(ui, Icon::ZoomOut, &crate::t!("menu.zoom_out"), true, false, Action::ZoomOut, p);
            sep(ui);
            tool(ui, Icon::SyncV, &crate::t!("menu.sync_v"), split, sync_v, Action::ToggleSyncV, p);
            tool(ui, Icon::SyncH, &crate::t!("menu.sync_h"), split, sync_h, Action::ToggleSyncH, p);
            sep(ui);
            tool(ui, Icon::Wrap, &crate::t!("menu.wrap"), true, o.wrap, Action::ToggleWrap, p);
            tool(ui, Icon::ShowAll, &crate::t!("tool.show_all"), true, o.show_ws && o.show_eol, Action::ToggleAllSymbols, p);
            ui.spacing_mut().button_padding = vec2(2.0, 2.0);
            flat(ui);
            ui.menu_button(icons::rich(icons::GLYPH_CHEVRON_DOWN, "▾", 9.0), |ui| {
                ui.set_min_width(180.0);
                check(ui, p, &crate::t!("menu.show_ws"), o.show_ws, "", Action::ToggleWs);
                check(ui, p, &crate::t!("menu.show_eol"), o.show_eol, "", Action::ToggleEol);
                check(ui, p, &crate::t!("tool.all_chars"), o.show_ws && o.show_eol, "", Action::ToggleAllSymbols);
            });
            tool(ui, Icon::Guides, &crate::t!("menu.indent_guides"), true, o.indent_guides, Action::ToggleGuides, p);
            sep(ui);
            tool(ui, Icon::Split, &crate::t!("menu.clone_other"), true, split, Action::CloneToOther, p);
            tool(ui, Icon::Map, &crate::t!("menu.map"), true, show_map, Action::ToggleMap, p);
            tool(ui, Icon::Funcs, &crate::t!("menu.outline"), true, show_funcs, Action::ToggleFuncs, p);
            tool(ui, Icon::Folder, &crate::t!("menu.project_folder"), true, show_folder, Action::ToggleFolder, p);
            sep(ui);
            tool(ui, Icon::Monitor, &crate::t!("menu.monitor"), true, monitor, Action::ToggleMonitor, p);
        });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let theme_id = self.settings.theme;
        let c = chrome(theme_id);
        let retro = theme_id.retro();
        let rect = ui.max_rect();
        if !retro && !theme_id.glass() {
            ui.painter().line_segment([pos2(rect.left(), rect.top()), pos2(rect.right(), rect.top())], Stroke::new(1.0_f32, c.line));
        }
        let csv = self.csv_status();
        let (d, v) = (self.cur_doc(), self.cur_view());
        let main = v.sels.main();
        let line = d.text.char_to_line(main.head);
        let col = main.head - d.line_start(line) + 1;
        let sel_chars: usize = v.sels.sels.iter().map(|s| s.end() - s.start()).sum();
        let mut pos = crate::t!("status.line_col", line = group(line + 1), col = group(col));
        if sel_chars > 0 {
            pos.push_str("   ");
            pos.push_str(&crate::t!("status.selected", n = group(sel_chars)));
        }
        // CSV: in der Tabelle ersetzt „Zeile n von m · Spalte“ die Textposition,
        // in der Textansicht kommt die Spalte als eigenes Feld dazu.
        let mut col_field = None;
        if let Some(s) = &csv {
            let col_text = s.col.as_ref().map(|(n, name)| match name {
                Some(name) => crate::t!("table.status_col", n = group(n + 1), name = name),
                None => crate::t!("table.status_col_plain", n = group(n + 1)),
            });
            if let Some((row, rows)) = s.row {
                pos = match row {
                    Some(n) => crate::t!("table.status_row", n = group(n), m = group(rows)),
                    // Schreibmarke in der Kopfzeile: sie hat keine Nummer.
                    None => crate::t!("table.header_row"),
                };
                if let Some(ct) = col_text {
                    pos = format!("{pos} · {ct}");
                }
            } else {
                col_field = col_text;
            }
        }
        let hint = csv.as_ref().and_then(|s| s.unclosed).map(|n| crate::t!("table.unclosed", n = group(n))).or_else(|| {
            const SHOW: std::time::Duration = std::time::Duration::from_secs(8);
            let (s, at) = self.table_status.as_ref()?;
            let left = SHOW.checked_sub(at.elapsed())?;
            ui.ctx().request_repaint_after(left);
            Some(s.clone())
        });
        let diff_st = self.diff_status();
        let cur_lang = d.hl.language.clone();
        let lang = cur_lang.clone().unwrap_or_else(|| crate::t!("common.plain_text"));
        let counts = crate::t!("status.counts", chars = group(d.len()), lines = group(d.lines()));
        let (cur_eol, cur_enc) = (d.eol, d.enc);
        let overwrite = v.overwrite;
        let mode = if overwrite { crate::t!("status.ovr") } else { crate::t!("status.ins") };
        let size = if retro { 13.0 } else { 14.0 };
        let txt = |s: &str| RichText::new(s).size(size).color(c.text);

        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(8.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let ui = &mut child;
        flat(ui);
        ui.spacing_mut().item_spacing = vec2(if retro { 8.0 } else { 0.0 }, 0.0);
        ui.spacing_mut().button_padding = vec2(4.0, 1.0);
        // Klassisch steht jedes Feld vertieft für sich, sonst trennt ein Punkt.
        let frame = |ui: &Ui, r: Rect| {
            if retro {
                let f = Rect::from_min_max(pos2(r.left() - 3.0, rect.top() + 3.0), pos2(r.right() + 3.0, rect.bottom() - 2.0));
                theme::bevel_thin(ui.painter(), Rect::from_min_max(f.min.round(), f.max.round()), false);
            }
        };
        let dot = |ui: &mut Ui| {
            if !retro {
                ui.add_space(6.0);
                ui.label(RichText::new("·").size(size).color(c.text_dim));
                ui.add_space(6.0);
            }
        };
        let pending = &mut self.pending;
        // Rechte Seite zuerst: Sie behält immer ihren Platz, die linke bekommt den Rest und wird
        // dort abgeschnitten, statt unter die rechten Felder zu laufen.
        let right_w = {
            let mut rc = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()).layout(egui::Layout::right_to_left(egui::Align::Center)));
            let ui = &mut rc;
            // Reine Textfelder bekommen denselben Innenabstand wie die Knöpfe daneben.
            ui.add_space(4.0);
            let ins = crate::i18n::keys("Ins");
            let tip = if overwrite { crate::t!("status.ovr_tip", key = ins) } else { crate::t!("status.ins_tip", key = ins) };
            let r = ui.label(txt(&mode)).on_hover_text(tip).rect;
            ui.add_space(4.0);
            frame(ui, r);
            dot(ui);
            ui.add_space(4.0);
            let r = ui.label(txt(&counts)).rect;
            ui.add_space(4.0);
            frame(ui, r);
            dot(ui);
            let r = ui
                .menu_button(txt(cur_eol.short()), |ui| eol_menu(ui, pending, cur_eol))
                .response
                .on_hover_text(crate::t!("status.eol_tip", eol = cur_eol.label()))
                .rect;
            frame(ui, r);
            dot(ui);
            let r = ui
                .menu_button(txt(&cur_enc.label()), |ui| {
                    encoding_menu(ui, pending, cur_enc);
                    ui.separator();
                    ui.menu_button(crate::t!("menu.convert"), |ui| {
                        ui.set_min_width(200.0);
                        for e in [Enc::Utf8, Enc::Utf8Bom, Enc::Utf16Le, Enc::Utf16Be, Enc::Ansi] {
                            mi(ui, pending, e.label().as_str(), "", Action::Convert(e));
                        }
                    });
                })
                .response
                .on_hover_text(crate::t!("menu.encoding"))
                .rect;
            frame(ui, r);
            dot(ui);
            let r = ui
                .menu_button(txt(&lang), |ui| language_menu(ui, pending, cur_lang.as_deref()))
                .response
                .on_hover_text(crate::t!("status.lang_tip"))
                .rect;
            frame(ui, r);
            rc.min_rect().width()
        };
        let full = ui.max_rect();
        let left_rect = Rect::from_min_max(full.min, pos2((full.right() - right_w - 16.0).max(full.left()), full.bottom()));
        let mut lc = ui.new_child(UiBuilder::new().max_rect(left_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        lc.set_clip_rect(left_rect.intersect(ui.clip_rect()).expand2(vec2(0.0, 4.0)));
        let ui = &mut lc;
        let r = ui.label(txt(&pos)).rect;
        frame(ui, r);
        if let Some(ds) = &diff_st {
            dot(ui);
            let r = ui.label(txt(ds)).rect;
            frame(ui, r);
        }
        if let Some(s) = &csv {
            if let Some(cf) = &col_field {
                dot(ui);
                let r = ui.label(txt(cf)).rect;
                frame(ui, r);
            }
            dot(ui);
            let dl = s.dialect;
            let r = ui
                .menu_button(txt(&delim_name(dl.delim)), |ui| {
                    ui.set_min_width(170.0);
                    for c in crate::csv::DELIMS {
                        check(ui, pending, &delim_name(c), c == dl.delim, "", Action::CsvDialect(crate::csv::Dialect { delim: c, ..dl }));
                    }
                })
                .response
                .on_hover_text(crate::t!("table.delim_tip"))
                .rect;
            frame(ui, r);
            dot(ui);
            let label = if dl.header { crate::t!("table.header_on") } else { crate::t!("table.header_off") };
            let resp = ui.button(txt(&label)).on_hover_text(crate::t!("table.header_tip"));
            if resp.clicked() {
                pending.push(Action::CsvDialect(crate::csv::Dialect { header: !dl.header, ..dl }));
            }
            frame(ui, resp.rect);
        }
        if let Some(h) = &hint {
            dot(ui);
            let r = ui.add(egui::Label::new(txt(h)).truncate()).rect;
            frame(ui, r);
        }
        if let Some(st) = csv.as_ref().and_then(|s| s.stats.as_ref()) {
            dot(ui);
            let r = ui.add(egui::Label::new(txt(&stats_text(st))).truncate()).rect;
            frame(ui, r);
        }
    }
}

/// CSV-Angaben für die Statusleiste des aktiven Tabs.
struct CsvBar {
    dialect: crate::csv::Dialect,
    /// Nur in der Tabellenansicht: (Datensatz ab 1, None in der Kopfzeile; Anzahl Datensätze).
    row: Option<(Option<usize>, usize)>,
    /// Spalte ab 0 und ihr Name aus der Kopfzeile.
    col: Option<(usize, Option<String>)>,
    /// Textzeile eines nicht geschlossenen Anführungszeichens (nur Tabelle).
    unclosed: Option<usize>,
    /// Anzahl, Summe, Mittelwert der ausgewählten Zellen (nur Tabelle, ab zwei Zellen).
    stats: Option<crate::ui_table::SelStats>,
}

impl App {
    fn csv_status(&mut self) -> Option<CsvBar> {
        let p = &mut self.panes[self.active_pane];
        let v = &p.tabs[p.active.min(p.tabs.len().checked_sub(1)?)];
        let d = self.docs.get_mut(&v.doc)?;
        let dialect = d.csv.as_ref()?.dialect;
        if v.table.is_some() {
            let s = crate::ui_table::status_info(d, v)?;
            Some(CsvBar { dialect, row: Some((s.row, s.rows)), col: Some((s.col, s.name)), unclosed: s.unclosed, stats: s.stats })
        } else {
            let col = crate::ui_table::text_column(d, v.sels.main().head);
            Some(CsvBar { dialect, row: None, col, unclosed: None, stats: None })
        }
    }
}

/// „Anzahl: 4 · Summe: 10 · Mittelwert: 2,5“; Summe und Mittelwert nur, wenn Zahlen dabei sind.
pub(crate) fn stats_text(s: &crate::ui_table::SelStats) -> String {
    let mut t = crate::t!("table.stats_count", n = group(s.count));
    if let Some(mean) = s.mean() {
        t.push_str(" · ");
        t.push_str(&crate::t!("table.stats_sum", v = fmt_num(s.sum)));
        t.push_str(" · ");
        t.push_str(&crate::t!("table.stats_mean", v = fmt_dec(mean, 4)));
    }
    t
}

/// Zahl für die Statusleiste: ganze Zahlen mit Tausendertrennzeichen, sonst höchstens sechs
/// Nachkommastellen ohne Nullen am Ende, mit dem Dezimalzeichen der Sprache.
pub(crate) fn fmt_num(x: f64) -> String {
    fmt_dec(x, 6)
}

/// Wie `fmt_num`, mit höchstens `dec` Nachkommastellen.
pub(crate) fn fmt_dec(x: f64, dec: usize) -> String {
    let x = if x.abs() < 1e15 { (x * 10f64.powi(dec as i32)).round() / 10f64.powi(dec as i32) } else { x };
    if x.fract() == 0.0 && x.abs() < 1e15 {
        let g = group(x.abs() as usize);
        return if x < 0.0 && x != 0.0 { format!("-{g}") } else { g };
    }
    let mut s = format!("{x:.dec$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    s.replace('.', &crate::t!("status.decimal_sep"))
}

/// Anzeigename eines Trennzeichens.
fn delim_name(c: char) -> String {
    match c {
        ',' => crate::t!("table.delim_comma"),
        ';' => crate::t!("table.delim_semicolon"),
        '\t' => crate::t!("table.delim_tab"),
        '|' => crate::t!("table.delim_pipe"),
        other => other.to_string(),
    }
}

/// Zahl mit Tausendertrennzeichen der eingestellten Sprache, z. B. 12.345.
fn group(n: usize) -> String {
    group_with(n, &crate::t!("status.thousands_sep"))
}

fn group_with(n: usize, sep: &str) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(ch);
    }
    out
}

/// So lange darf ein Bild neue Wortunterschiede berechnen; der Rest folgt im nächsten Bild.
const WORD_DIFF_BUDGET: std::time::Duration = std::time::Duration::from_millis(4);

impl App {
    /// Markierungen des Vergleichs für den sichtbaren Teil eines Bereichs, dazu die Zeilen, für
    /// die sie berechnet wurden. Leer, solange die Bereiche nicht die verglichenen Dokumente zeigen.
    pub(crate) fn diff_decor(&self, pane: usize, pal: &editor::Palette) -> (editor::Decor, Option<std::ops::Range<usize>>) {
        let mut decor = editor::Decor::default();
        let Some(c) = self.compare_shown() else { return (decor, None) };
        let view = |p: usize| &self.panes[p].tabs[self.panes[p].active];
        let (Some(dl), Some(dr)) = (self.docs.get(&c.left), self.docs.get(&c.right)) else { return (decor, None) };
        let left = pane == 0;
        let doc = if left { dl } else { dr };
        let vis = editor::visible_lines(doc, view(pane));
        let side = |h: &diff::Hunk| if left { h.left.clone() } else { h.right.clone() };
        let first = c.hunks.partition_point(|h| side(h).end <= vis.start);
        let revs = (dl.rev, dr.rev);
        let budget = std::time::Instant::now() + WORD_DIFF_BUDGET;
        let mut unfinished = false;
        for h in c.hunks[first..].iter().take_while(|h| side(h).start < vis.end) {
            let color = match (h.kind, left) {
                (HunkKind::Removed, true) => pal.diff_del,
                (HunkKind::Added, false) => pal.diff_add,
                (HunkKind::Changed, _) => pal.diff_chg,
                _ => continue,
            };
            let lines = side(h);
            decor.line_bg.push((lines.clone(), color));
            if h.kind != HunkKind::Changed || h.left.len() != h.right.len() {
                continue;
            }
            // Zeilenpaare: gleich viele Zeilen links und rechts, nur die sichtbaren.
            for k in lines.start.max(vis.start)..lines.end.min(vis.end) {
                let off = k - lines.start;
                let (ll, rl) = (h.left.start + off, h.right.start + off);
                // Das Ergebnis kann älter sein als der Text: nur vorhandene Zeilen.
                if ll >= dl.lines() || rl >= dr.lines() {
                    break;
                }
                let Some((wa, wb)) = c.words(revs, (ll, rl), || (dl.line_text(ll), dr.line_text(rl)), budget) else {
                    unfinished = true;
                    continue;
                };
                let base = doc.line_start(k);
                for r in if left { wa } else { wb } {
                    decor.char_bg.push((base + r.start..base + r.end, pal.diff_word));
                }
            }
        }
        if unfinished {
            self.ctx.request_repaint();
        }
        (decor, Some(vis))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_get_thousand_dots() {
        assert_eq!(super::group_with(0, "."), "0");
        assert_eq!(super::group_with(999, "."), "999");
        assert_eq!(super::group_with(1000, "."), "1.000");
        assert_eq!(super::group_with(1234567, "."), "1.234.567");
        assert_eq!(super::group_with(1234567, ","), "1,234,567");
    }
}
