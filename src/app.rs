//! Programmzustand und alle Aktionen, die Menüs, Tasten und Werkzeugleiste auslösen.
use crate::commands::{Cmd, Ed};
use crate::doc::{DocId, Document, Kind, SelSet};
use crate::editor::{self, Metrics, Palette, View};
use crate::fileio::{self, Enc, Eol};
use crate::highlight;
use crate::settings::{Session, SessionTab, Settings, Storage};
use crate::textops;
use crate::ui_find::{FindJob, FindUi};
use crate::ui_panels::Results;
use egui::Context;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const APP_NAME: &str = "Quillpad";
/// Einträge unter „Zuletzt geöffnet“.
pub const RECENT_MAX: usize = 10;
/// So viele geschlossene Tabs merkt sich die Sitzung zum Wiederöffnen.
pub const CLOSED_MAX: usize = 20;

/// Ein geschlossener Tab mit Datei: Pfad, Schreibmarke und Bildlauf.
#[derive(Clone, Debug)]
pub struct ClosedTab {
    pub path: PathBuf,
    pub anchor: usize,
    pub head: usize,
    pub top_row: f64,
}
/// Rechtschreibmenü für das Wort mit Wellenlinie unter dem letzten Rechtsklick. Die Vorschläge
/// rechnet ein Hintergrund-Thread (bei deutschen Komposita bis über eine Sekunde); sie gelten
/// bis zum nächsten Rechtsklick.
pub struct SpellMenu {
    /// Bereich, in dem das Menü geöffnet wurde; das Ersetzen bleibt dort.
    pub pane: usize,
    pub doc: DocId,
    pub start: usize,
    pub end: usize,
    pub word: String,
    pub suggestions: Vec<String>,
    /// Sprache der Vorschläge (Kürzel des Wörterbuchs).
    pub code: String,
    /// Stand des Dokuments beim Öffnen; ändert er sich, verfallen ausstehende Vorschläge.
    rev: u64,
    rx: Option<std::sync::mpsc::Receiver<Vec<String>>>,
}

impl SpellMenu {
    /// Vorschläge werden noch gesucht.
    pub fn searching(&self) -> bool {
        self.rx.is_some()
    }
}

/// Höchstens so viele Vorschläge im Kontextmenü.
const SPELL_SUGGESTIONS: usize = 5;

/// Abstand der automatischen Sicherung.
pub const BACKUP_INTERVAL_MS: u64 = 5000;
/// Tipp-Pause, nach der "nach einer Tipp-Pause" speichert.
pub const AUTOSAVE_PAUSE: Duration = Duration::from_secs(2);

/// Warnung vor riesigen Dateien: ab 2 GiB wird das Öffnen langsam und braucht viel Speicher.
pub fn huge_warning_needed(size: u64) -> bool {
    size >= 2 << 30
}

pub struct Pane {
    pub tabs: Vec<View>,
    pub active: usize,
    pub scroll: f32,
}

impl Pane {
    fn new() -> Pane {
        Pane { tabs: Vec::new(), active: 0, scroll: 0.0 }
    }
}

/// Fehler einer Textumwandlung; `at` ist ein Zeichenindex in der Eingabe.
#[derive(Clone, Debug)]
pub struct TransformError {
    pub message: String,
    pub at: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashKind {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

#[derive(Clone, Debug)]
pub enum Action {
    Cmd(Cmd),
    Paste,
    New,
    Open,
    OpenPath(PathBuf),
    Reload,
    Save,
    SaveAs,
    SaveCopy,
    SaveAll,
    Rename,
    Close,
    ReopenClosed,
    CloseAll,
    CloseOthers,
    CloseTab(usize, usize),
    CloseOthersOf(usize, usize),
    ActivateTab(usize, usize),
    NextTab,
    PrevTab,
    Print,
    Exit,
    OpenExplorer,
    OpenTerminal,
    CopyFullPath,
    CopyFileName,
    CopyDirPath,
    ToggleReadOnly,
    Codec(crate::codec::Codec),
    Format(crate::format::FormatKind),
    ShowFind(crate::ui_find::FindTab),
    FindNext,
    FindPrev,
    FindSelectedNext,
    GoToDialog,
    MatchBrace,
    BookmarkToggle,
    BookmarkNext,
    BookmarkPrev,
    BookmarksClear,
    BookmarksInvert,
    BookmarksCopyLines,
    BookmarksDeleteLines,
    ClearMarks,
    ToggleWrap,
    ToggleWs,
    ToggleEol,
    ToggleAllSymbols,
    ToggleGuides,
    ToggleLineNumbers,
    /// Tab zwischen Text- und Tabellenansicht umschalten.
    ToggleTable,
    /// Markdown-Vorschau in der rechten Hälfte ein- oder ausschalten.
    ToggleMarkdownPreview,
    /// Rechtschreibprüfung im aktiven Dokument ein- oder ausschalten.
    ToggleSpell,
    /// Sprache der Rechtschreibung im aktiven Dokument (Code wie `de-DE`).
    SetSpellLang(String),
    /// Wort `word` in `start..end` von `doc` durch `with` ersetzen (nur, wenn es noch dort steht).
    SpellReplace { pane: usize, doc: DocId, start: usize, end: usize, word: String, with: String },
    SpellAdd(String),
    SpellIgnore(String),
    ImportDictionary,
    /// Auswahl „Vergleichen mit …“ öffnen.
    CompareDialog,
    /// Aktives Dokument (links) mit diesem Dokument (rechts) vergleichen.
    CompareWith(DocId),
    CompareEnd,
    DiffNext,
    DiffPrev,
    /// Befehl der Tabellenansicht (Menü „Tabelle“, Kontextmenü, Kürzel).
    Table(crate::ui_table::TableCmd),
    /// Trennzeichen oder Kopfzeile eines CSV-Dokuments umstellen (Statusleiste); der Text bleibt.
    CsvDialect(crate::csv::Dialect),
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FoldAll,
    UnfoldAll,
    FoldCurrent,
    ToggleOnTop,
    ToggleFullscreen,
    MoveToOther,
    CloneToOther,
    ToggleSyncV,
    ToggleSyncH,
    ToggleMap,
    ToggleFuncs,
    ToggleFolder,
    PickWorkspace,
    ToggleMonitor,
    Summary,
    Encode(Enc),
    Convert(Enc),
    SetEol(Eol),
    SetLanguage(Option<String>),
    Preferences,
    SetTheme(crate::theme::ThemeId),
    CheckUpdates,
    Shortcuts,
    About,
    ColumnEditor,
    InsertDateTime,
    Autocomplete,
    Hash(HashKind),
}

pub enum Dialog {
    Message { title: String, text: String },
    ConfirmClose { doc: DocId },
    GoTo { input: String, by_offset: bool, first: bool },
    About,
    Summary { text: String },
    Prefs,
    Shortcuts(Box<crate::keymap::KeysUi>),
    Column { text: String, numbers: bool, start: String, step: String, repeat: String, leading: u8, format: u8 },
    ConfirmReplaceOpen,
    Hash { title: String, value: String },
    ReloadAsk { doc: DocId },
    DeletedAsk { doc: DocId },
    Rename { name: String, first: bool },
    LossySave { doc: DocId, path: PathBuf },
    ConfirmReplaceFiles { count_hint: String },
    HugeOpen { path: PathBuf },
    /// `plan` wird beim Öffnen einmal berechnet: Ok → „Jetzt aktualisieren“, sonst Hinweis.
    Update {
        release: crate::update::Release,
        auto: bool,
        plan: Result<crate::update::kind::Plan, crate::update::kind::Fallback>,
    },
    Print(Box<crate::ui_print::PrintUi>),
    /// „Vergleichen mit …“; `selected` ist der Index in `App::compare_candidates`.
    ComparePick { selected: usize },
}

pub struct Shot {
    pub path: PathBuf,
    pub frame: u32,
    pub sent: bool,
}

impl Shot {
    pub fn new(path: PathBuf) -> Shot {
        Shot { path, frame: 0, sent: false }
    }
}

pub struct App {
    pub ctx: Context,
    pub storage: Option<Storage>,
    pub settings: Settings,
    pub docs: HashMap<DocId, Document>,
    next_doc: DocId,
    pub panes: [Pane; 2],
    pub active_pane: usize,
    pub split_frac: f32,
    /// Markdown-Vorschau (rechte Hälfte); `None` = aus.
    pub md_preview: Option<crate::ui_preview::Preview>,
    /// Ordner des Dokuments in der Vorschau; nur darin lädt `LocalImageLoader` Bilder.
    pub md_image_root: std::sync::Arc<egui::mutex::Mutex<Option<PathBuf>>>,
    /// Laufender Vergleich zweier Dokumente (links Bereich 0, rechts Bereich 1).
    pub compare: Option<crate::diff::Compare>,
    pub speller: crate::spell::Speller,
    pub spell_menu: Option<SpellMenu>,
    /// Laufender Wörterbuch-Import (prüft das Wörterbuch im Hintergrund).
    pub import_job: Option<std::sync::mpsc::Receiver<Result<String, crate::spell::ImportError>>>,
    pub metrics: Option<Metrics>,
    pub rebuild_metrics: bool,
    pub style_dirty: bool,
    /// Ob die Oberflächenschrift gerade die des klassischen Looks ist.
    fonts_retro: bool,
    pub pending: Vec<Action>,
    pub find: FindUi,
    pub find_job: Option<FindJob>,
    pub results: Results,
    pub dialog: Option<Dialog>,
    pub closing: Vec<DocId>,
    /// Geschlossene Tabs dieser Sitzung, der älteste vorne.
    pub closed: Vec<ClosedTab>,
    pub exit_after_close: bool,
    pub shot: Option<Shot>,
    pub editor_focused: bool,
    /// Eine Tabellenansicht im aktiven Bereich hat den Tastaturfokus.
    pub table_focused: bool,
    /// Letzter Hinweis der Tabelle (z. B. abgeschnittenes Einfügen) für die Statusleiste,
    /// mit dem Zeitpunkt; er verschwindet nach kurzer Zeit.
    pub table_status: Option<(String, Instant)>,
    pub show_map: bool,
    pub show_funcs: bool,
    pub show_folder: bool,
    pub folder_cache: HashMap<PathBuf, Vec<(String, bool, PathBuf)>>,
    pub func_cache: Option<(DocId, u64, Vec<(String, usize)>)>,
    pub sync_v: bool,
    pub sync_h: bool,
    pub fullscreen: bool,
    pub on_top: bool,
    pub tab_drag: Option<(usize, usize)>,
    pub close_confirmed: bool,
    pub menu_width: f32,
    pub inbox: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
    /// Laufende Suche nach Updates; true = vom Menü ausgelöst, dann gibt es immer eine Antwort.
    update_rx: Option<(std::sync::mpsc::Receiver<crate::update::Outcome>, bool)>,
    /// Gefundene neuere Version, die gezeigt wird, sobald kein anderer Dialog offen ist.
    pub(crate) update_found: Option<crate::update::Release>,
    /// Laufender Download der neuen Version (Fortschritt im Update-Fenster).
    pub update_job: Option<crate::update::download::Job>,
    /// Geprüfte neue Version; installiert wird, sobald das Fenster wirklich schließt.
    pub pending_update: Option<crate::update::download::Prepared>,
    /// Startet Setup bzw. neue Version; Tests setzen eine Attrappe ein.
    pub update_spawn: crate::update::install::Spawn,
    /// Laufende Druckaufträge und PDF-Exporte; true = PDF.
    pub print_rx: Vec<(crate::ui_print::OutRx, bool)>,
    /// Fenster-Handle (HWND) für den Treiberdialog unter Windows; 0 = keins (z. B. in Tests).
    #[cfg(windows)]
    pub hwnd: isize,
    pub test_clicks: Vec<egui::Pos2>,
    last_title: String,
    last_backup: Instant,
    last_watch: Instant,
    window_focused: bool,
    session_dirty_probe: u64,
}

impl App {
    pub fn new(ctx: Context, storage: Option<Storage>, settings: Settings, files: Vec<PathBuf>) -> App {
        let retro = settings.theme.retro();
        crate::ui_chrome::setup_fonts(&ctx, &settings.font, retro);
        let mut settings = settings;
        // Eine ungültige Tabbreite fällt auf den Standard zurück.
        if settings.ed.tab_size == 0 {
            settings.ed.tab_size = 4;
        }
        crate::keymap::install(&settings.keys);
        // Nur Dekoder aus egui_extras (ohne Datei- und Netz-Lader); Dateien liest der eigene Lader.
        egui_extras::install_image_loaders(&ctx);
        let md_image_root = std::sync::Arc::new(egui::mutex::Mutex::new(None));
        if !ctx.is_loader_installed(crate::ui_preview::LocalImageLoader::ID) {
            ctx.add_bytes_loader(std::sync::Arc::new(crate::ui_preview::LocalImageLoader::new(md_image_root.clone())));
        }
        let storage_dir = storage.as_ref().map(|s| s.dir.clone());
        let mut app = App {
            ctx,
            storage,
            find: FindUi::new(&settings),
            settings,
            docs: HashMap::new(),
            next_doc: 1,
            panes: [Pane::new(), Pane::new()],
            active_pane: 0,
            split_frac: 0.5,
            md_preview: None,
            md_image_root,
            compare: None,
            speller: crate::spell::Speller::new(storage_dir),
            spell_menu: None,
            import_job: None,
            metrics: None,
            rebuild_metrics: false,
            style_dirty: true,
            fonts_retro: retro,
            pending: Vec::new(),
            find_job: None,
            results: Results::default(),
            dialog: None,
            closing: Vec::new(),
            closed: Vec::new(),
            exit_after_close: false,
            shot: None,
            editor_focused: true,
            table_focused: false,
            table_status: None,
            show_map: false,
            show_funcs: false,
            show_folder: false,
            folder_cache: HashMap::new(),
            func_cache: None,
            sync_v: false,
            sync_h: false,
            fullscreen: false,
            on_top: false,
            tab_drag: None,
            close_confirmed: false,
            menu_width: 0.0,
            inbox: None,
            test_clicks: Vec::new(),
            last_title: String::new(),
            last_backup: Instant::now(),
            last_watch: Instant::now(),
            window_focused: true,
            session_dirty_probe: 0,
            update_rx: None,
            update_found: None,
            update_job: None,
            pending_update: None,
            update_spawn: crate::update::install::spawn_detached,
            print_rx: Vec::new(),
            #[cfg(windows)]
            hwnd: 0,
        };
        app.restore_session();
        for f in files {
            app.open_path(&f);
        }
        if app.panes[0].tabs.is_empty() {
            app.new_doc();
        }
        app.show_folder = app.settings.workspace.is_some();
        // Nur im echten Betrieb (mit Einstellungsordner), nicht in Tests und Bildschirmfotos.
        let due = crate::update::now_secs() - app.settings.last_update_check >= crate::update::AUTO_INTERVAL_SECS;
        if app.storage.is_some() && app.settings.update_check && due {
            app.start_update_check(false);
        }
        app
    }

    /// Zustände für automatische Bilder; im normalen Betrieb ungenutzt.
    pub fn apply_test_state(&mut self, state: &str) {
        for part in state.split(',') {
            match part {
                "dark" => self.settings.theme = crate::theme::ThemeId::Dark,
                t if t.starts_with("lang=") => {
                    if let Some(l) = crate::i18n::Lang::from_locale(&t[5..]) {
                        self.settings.language = Some(l);
                        crate::i18n::set_lang(l);
                    }
                }
                t if t.starts_with("theme=") => {
                    if let Some(id) = crate::theme::ThemeId::from_key(&t[6..]) {
                        self.settings.theme = id;
                    }
                }
                "wrap" => self.settings.ed.wrap = true,
                "symbols" => {
                    self.settings.ed.show_ws = true;
                    self.settings.ed.show_eol = true;
                }
                "find" => self.pending.push(Action::ShowFind(crate::ui_find::FindTab::Find)),
                "replace" => self.pending.push(Action::ShowFind(crate::ui_find::FindTab::Replace)),
                "files" => self.pending.push(Action::ShowFind(crate::ui_find::FindTab::Files)),
                "map" => self.show_map = true,
                "funcs" => self.show_funcs = true,
                "folder" => {
                    self.show_folder = true;
                    if self.settings.workspace.is_none() {
                        self.settings.workspace = std::env::current_dir().ok().map(|p| p.display().to_string());
                    }
                }
                "split" => self.pending.push(Action::CloneToOther),
                "table" => self.open_sample_table(),
                "update" => {
                    let (release, plan) = sample_update();
                    self.dialog = Some(Dialog::Update { release, auto: true, plan });
                }
                // Dieselbe Datei in der Textansicht: farbige Spalten, „Spalte n: Name“.
                "tabletext" => {
                    self.open_sample_table();
                    self.cur_view_mut().table = None;
                }
                // Spalte mit Zahlen ausgewählt: Anzahl, Summe und Mittelwert in der Statusleiste.
                "tablestats" => {
                    let text = "Artikel;Menge;Preis
Schrauben;120;4,90
Dübel;80;3,25
Winkel;12;7,10
Leim;3;
";
                    self.drop_blank_tab(0);
                    let id = self.alloc_doc("preise.csv".into(), text, Enc::Utf8, Eol::Lf);
                    let d = self.docs.get_mut(&id).expect("eben angelegt");
                    d.csv = Some(crate::csv::DocCsv::new(crate::csv::detect(text, Some("csv"))));
                    let rev = d.rev;
                    self.add_view(0, id);
                    let v = self.cur_view_mut();
                    let mut t = crate::ui_table::TableState::new(rev);
                    t.anchor = Some((1, 2));
                    v.table = Some(Box::new(t));
                    v.sels = SelSet::single(text.find("7,10").map_or(0, |b| text[..b].chars().count()));
                }
                "tableedit" => {
                    self.open_sample_table();
                    if let Some(t) = self.cur_view_mut().table.as_mut() {
                        t.editing = Some("+43 664 98765\nevenings only".into());
                    }
                }
                "tablefilter" => {
                    // Gefiltert und sortiert: Leiste mit „n von m Zeilen“ und „nur Ansicht“.
                    self.open_sample_table();
                    if let Some(t) = self.cur_view_mut().table.as_mut() {
                        t.filter_open = true;
                        t.rows.filter = "+49".into();
                        t.rows.sort = Some((2, crate::csv::SortDir::Asc));
                    }
                }
                "results" => {
                    self.find.what = "map".into();
                    self.find_all_docs(false);
                }
                other if other.starts_with("click=") => {
                    let mut it = other[6..].split('x').filter_map(|n| n.parse::<f32>().ok());
                    if let (Some(x), Some(y)) = (it.next(), it.next()) {
                        self.test_clicks.push(egui::pos2(x, y));
                    }
                }
                // Zwei Beispieltexte mit Unterschieden; das Ergebnis wird sofort berechnet.
                "compare" => self.open_sample_compare(),
                "mdpreview" => self.open_sample_markdown(),
                // Klartext mit zwei Tippfehlern; wartet auf das Wörterbuch der Sprache.
                "spell" => self.open_sample_spell(),
                // Kürzelfenster, eine Zeile nimmt gerade eine Kombination auf.
                "keys" => {
                    let ui = crate::keymap::KeysUi { recording: Some("Ctrl+N".into()), ..Default::default() };
                    self.dialog = Some(Dialog::Shortcuts(Box::new(ui)));
                }
                // JSON mit Fehler, formatiert: die Meldung steht offen.
                "format" => {
                    self.drop_blank_tab(0);
                    let id = self.alloc_doc("daten.json".into(), "{\"name\": \"Quillpad\", \"tags\": [\"a\", \"b\",], \"open\": true}\n", Enc::Utf8, Eol::Lf);
                    self.docs.get_mut(&id).expect("eben angelegt").hl.set_language(Some("JSON".into()));
                    self.add_view(0, id);
                    self.format_selection(crate::format::FormatKind::JsonPretty);
                }
                "prefs" => self.dialog = Some(Dialog::Prefs),
                "about" => self.dialog = Some(Dialog::About),
                "shortcuts" => self.dialog = Some(Dialog::Shortcuts(Box::default())),
                "goto" => self.pending.push(Action::GoToDialog),
                "column" => self.pending.push(Action::ColumnEditor),
                "print" => self.pending.push(Action::Print),
                "selectall" => self.pending.push(Action::Cmd(crate::commands::Cmd::SelectAll)),
                _ => {}
            }
        }
        self.style_dirty = true;
    }

    /// Beispieltexte in der Oberflächensprache: (Titel, Text) links und rechts.
    fn sample_texts() -> [(&'static str, &'static str); 2] {
        match crate::i18n::lang() {
            crate::i18n::Lang::De => [
                ("einkauf-alt.txt", "Einkaufsliste\nÄpfel\nBrot\nMilch\nKäse\nTee\nHonig\nNüsse\n"),
                ("einkauf-neu.txt", "Einkaufsliste\nÄpfel\nVollkornbrot\nMilch\nKäse\nTee\nHonig\nNüsse\nButter\n"),
            ],
            crate::i18n::Lang::Fr => [
                ("courses-avant.txt", "Liste de courses\nPommes\nPain\nLait\nFromage\nThé\nMiel\nNoix\n"),
                ("courses-apres.txt", "Liste de courses\nPommes\nPain complet\nLait\nFromage\nThé\nMiel\nNoix\nBeurre\n"),
            ],
            crate::i18n::Lang::En => [
                ("shopping-old.txt", "Shopping list\nApples\nBread\nMilk\nCheese\nTea\nHoney\nNuts\n"),
                ("shopping-new.txt", "Shopping list\nApples\nWholegrain bread\nMilk\nCheese\nTea\nHoney\nNuts\nButter\n"),
            ],
        }
    }

    fn open_sample_compare(&mut self) {
        let [(ln, lt), (rn, rt)] = Self::sample_texts();
        self.drop_blank_tab(0);
        let left = self.alloc_doc(ln.into(), lt, Enc::Utf8, Eol::Lf);
        let right = self.alloc_doc(rn.into(), rt, Enc::Utf8, Eol::Lf);
        self.add_view(0, left);
        self.compare_with(right);
        let revs = (self.docs[&left].rev, self.docs[&right].rev);
        if let Some(c) = self.compare.as_mut() {
            c.compute_now(lt, rt, revs);
        }
    }

    fn open_sample_markdown(&mut self) {
        let text = match crate::i18n::lang() {
            crate::i18n::Lang::De => "# Notizen\n\nEine **kurze** Übersicht:\n\n- Entwurf schreiben\n- Vorschau prüfen\n- `Strg+S` speichern\n\n```rust\nfn main() {\n    println!(\"Hallo\");\n}\n```\n\nMehr unter [Quillpad](https://github.com/RayTrunk/quillpad).\n",
            crate::i18n::Lang::Fr => "# Notes\n\nUn bref **aperçu**\u{a0}:\n\n- Écrire le brouillon\n- Vérifier l’aperçu\n- `Ctrl+S` pour enregistrer\n\n```rust\nfn main() {\n    println!(\"Bonjour\");\n}\n```\n\nPlus d’infos sur [Quillpad](https://github.com/RayTrunk/quillpad).\n",
            crate::i18n::Lang::En => "# Notes\n\nA **short** overview:\n\n- Write the draft\n- Check the preview\n- Press `Ctrl+S` to save\n\n```rust\nfn main() {\n    println!(\"Hello\");\n}\n```\n\nMore at [Quillpad](https://github.com/RayTrunk/quillpad).\n",
        };
        self.drop_blank_tab(0);
        let id = self.alloc_doc("notes.md".into(), text, Enc::Utf8, Eol::Lf);
        self.docs.get_mut(&id).expect("eben angelegt").hl.set_language(Some("Markdown".into()));
        self.add_view(0, id);
        self.active_pane = 0;
        self.md_preview = Some(Default::default());
    }

    fn open_sample_spell(&mut self) {
        let text = match crate::i18n::lang() {
            crate::i18n::Lang::De => "Heute treffen wir uns um drei Uhr im Gaarten.\nBitte bringt Kuchen und eine Deke mit,\ndamit wir gemütlich sitzen können.\n",
            crate::i18n::Lang::Fr => "Nous nous retrouvons à trois heures dans le jardain.\nApportez un gâteau et une couvertue,\npour que nous soyons bien installés.\n",
            crate::i18n::Lang::En => "We meet at three o'clock in the garden.\nPlease bring a cake and a blankit,\nso that we can sit comfortabley.\n",
        };
        self.drop_blank_tab(0);
        let id = self.alloc_doc("note.txt".into(), text, Enc::Utf8, Eol::Lf);
        self.add_view(0, id);
        let code = crate::spell::doc_code(&self.docs[&id]);
        self.speller.wait_ready(&code, std::time::Duration::from_secs(30));
    }

    pub fn alloc_doc(&mut self, title: String, text: &str, enc: Enc, eol: Eol) -> DocId {
        let id = self.next_doc;
        self.next_doc += 1;
        self.docs.insert(id, Document::new(id, title, text, enc, eol));
        id
    }

    pub fn new_doc(&mut self) -> DocId {
        let used: HashSet<String> = self.docs.values().filter(|d| d.path.is_none()).map(|d| d.title.clone()).collect();
        let mut n = 1;
        while used.contains(&crate::t!("common.untitled", n = n)) {
            n += 1;
        }
        let enc = Enc::from_name(&self.settings.default_enc);
        let eol = Eol::from_name(&self.settings.default_eol);
        let id = self.alloc_doc(crate::t!("common.untitled", n = n), "", enc, eol);
        let p = self.active_pane;
        self.add_view(p, id);
        id
    }

    /// Tabellendateien starten in der Tabelle (außer große Dateien und Text ab 50 MB).
    fn auto_table_view(&mut self) {
        let d = self.cur_doc();
        if crate::ui_table::auto_table(d) {
            let rev = d.rev;
            self.cur_view_mut().table = Some(Box::new(crate::ui_table::TableState::new(rev)));
        }
    }

    /// Offene Zellbearbeitungen aller Tabellen in den Text übernehmen; `refocus` siehe
    /// `ui_table::commit_edit`.
    pub fn commit_table_edits(&mut self, refocus: bool) {
        for p in self.panes.iter_mut() {
            for v in p.tabs.iter_mut().filter(|v| v.table.as_ref().is_some_and(|t| t.editing.is_some())) {
                if let Some(d) = self.docs.get_mut(&v.doc) {
                    crate::ui_table::commit_edit(d, v, refocus);
                }
            }
        }
    }

    /// Was das Menü „Tabelle“ gerade anbietet; `None` ohne Tabellenansicht.
    pub fn table_cmd_state(&mut self) -> Option<crate::ui_table::CmdState> {
        let p = &mut self.panes[self.active_pane];
        let i = p.active.min(p.tabs.len().checked_sub(1)?);
        let v = &mut p.tabs[i];
        let d = self.docs.get_mut(&v.doc)?;
        crate::ui_table::cmd_state(d, v)
    }

    fn table_cmd(&mut self, c: crate::ui_table::TableCmd) {
        let p = &mut self.panes[self.active_pane];
        let Some(i) = p.tabs.len().checked_sub(1).map(|n| p.active.min(n)) else { return };
        let v = &mut p.tabs[i];
        let Some(d) = self.docs.get_mut(&v.doc) else { return };
        let out = crate::ui_table::run_cmd(d, v, c);
        if let Some(clip) = out.clipboard {
            self.ctx.copy_text(clip);
        }
        if let Some(s) = out.status {
            self.table_status = Some((s, Instant::now()));
        }
    }

    /// Text- oder Tabellenansicht des aktuellen Tabs; große Dateien bleiben Text.
    pub fn toggle_table(&mut self) {
        self.commit_table_edits(false);
        let id = self.cur_id();
        let on = self.cur_view().table.is_some();
        let Some(d) = self.docs.get_mut(&id) else { return };
        if d.large {
            return;
        }
        if !on && d.csv.is_none() {
            d.csv = Some(crate::csv::DocCsv::new(crate::csv::detect_doc(d)));
        }
        let rev = d.rev;
        let v = self.cur_view_mut();
        v.table = if on { None } else { Some(Box::new(crate::ui_table::TableState::new(rev))) };
        v.want_focus = true;
    }

    /// Eingebautes Beispiel für Bildschirmfotos: ein kleines Telefonbuch als Tabelle.
    fn open_sample_table(&mut self) {
        let text = concat!(
            "\"FirstName\",\"LastName\",\"Company\",\"Mobile\",\"Business\",\"Email\",\"Notes\"\n",
            "\"Anna\",\"Berger\",\"Holzbau Berger\",\"+49 170 1234567\",\"+49 89 4410\",\"anna@holzbau.example\",\"\"\n",
            "\"Max\",\"Huber\",\"Huber & Söhne\",\"+43 664 98765\",\"\",\"max@huber.example\",\"Call back\nafter 2 pm\"\n",
            "\"Müller, A.\",\"\",\"Praxis am Ring\",\"\",\"+49 30 5550\",\"\",\"\"\n",
            "\"Lena\",\"Vogt\",\"Vogt Elektro GmbH\",\"+49 151 2223334\",\"+49 711 90\",\"lena.vogt@vogt-elektro.example\",\"Contact for all maintenance contracts in the Stuttgart area\"\n",
            "\"Jonas\",\"Keller\"\n",
            "\"Sophie\",\"Lang\",\"Café Lang\",\"+41 79 1112233\",\"\",\"sophie@cafe-lang.example\",\"\"\n",
            "\"Tobias\",\"Roth\",\"Roth IT\",\"+49 160 7654321\",\"+49 40 1200\",\"t.roth@roth-it.example\",\"VIP\"\n",
        );
        self.drop_blank_tab(0);
        let id = self.alloc_doc("contacts.csv".into(), text, Enc::Utf8Bom, Eol::Crlf);
        let d = self.docs.get_mut(&id).expect("eben angelegt");
        d.csv = Some(crate::csv::DocCsv::new(crate::csv::detect(text, Some("csv"))));
        let rev = d.rev;
        self.add_view(0, id);
        let v = self.cur_view_mut();
        v.table = Some(Box::new(crate::ui_table::TableState::new(rev)));
        // Schreibmarke in „Mobile“ von Max: zeigt die aktive Zelle.
        v.sels = SelSet::single(text.find("+43").map_or(0, |b| text[..b].chars().count()));
    }

    fn add_view(&mut self, pane: usize, doc: DocId) {
        let rev = self.docs[&doc].rev;
        let p = &mut self.panes[pane];
        let at = if p.tabs.is_empty() { 0 } else { (p.active + 1).min(p.tabs.len()) };
        p.tabs.insert(at, View::new(doc, rev));
        p.active = at;
        self.activate_pane(pane);
    }

    /// Bereich aktivieren. Bereich 1 ist während der Vorschau unsichtbar: Die Vorschau geht dann aus.
    pub fn activate_pane(&mut self, pane: usize) {
        if pane == 1 {
            self.md_preview = None;
        }
        self.active_pane = pane;
    }

    pub fn is_split(&self) -> bool {
        !self.panes[1].tabs.is_empty()
    }

    /// Auswahlen aller Ansichten an den aktuellen Text anpassen.
    pub fn sync_views(&mut self) {
        for p in self.panes.iter_mut() {
            for v in p.tabs.iter_mut() {
                if let Some(d) = self.docs.get(&v.doc) {
                    v.sync(d);
                }
            }
        }
    }

    pub fn cur_view(&self) -> &View {
        let p = &self.panes[self.active_pane];
        &p.tabs[p.active.min(p.tabs.len() - 1)]
    }

    pub fn cur_view_mut(&mut self) -> &mut View {
        let p = &mut self.panes[self.active_pane];
        let i = p.active.min(p.tabs.len() - 1);
        &mut p.tabs[i]
    }

    pub fn cur_id(&self) -> DocId {
        self.cur_view().doc
    }

    pub fn cur_doc(&self) -> &Document {
        &self.docs[&self.cur_id()]
    }

    pub fn cur_doc_mut(&mut self) -> &mut Document {
        let id = self.cur_id();
        self.docs.get_mut(&id).expect("Dokument offen")
    }

    /// Arbeitszugriff auf aktives Dokument und aktive Ansicht.
    pub fn ed(&mut self) -> Option<Ed<'_>> {
        let p = &mut self.panes[self.active_pane];
        let i = p.active.min(p.tabs.len().checked_sub(1)?);
        let v = &mut p.tabs[i];
        let doc = self.docs.get_mut(&v.doc)?;
        v.sync(doc);
        Some(Ed { doc, v, o: &self.settings.ed, m: self.metrics.as_mut()? })
    }

    pub fn palette(&self) -> Palette {
        crate::theme::palette(self.settings.theme)
    }

    pub fn apply_cmd(&mut self, cmd: Cmd) {
        let ctx = self.ctx.clone();
        if self.cur_view().table.is_some() {
            // Tabelle: Zwischenablage, Löschen, Alles und Rückgängig wirken auf Zellen; die
            // Zeilen- und Textbefehle der Textansicht haben hier keine Bedeutung (im Menü grau).
            use crate::ui_table::EditOp;
            let op = match cmd {
                Cmd::Copy => EditOp::Copy,
                Cmd::Cut => EditOp::Cut,
                Cmd::Paste(t) => EditOp::Paste(t),
                Cmd::Delete | Cmd::DeleteSelection => EditOp::Delete,
                Cmd::SelectAll => EditOp::SelectAll,
                Cmd::Undo => EditOp::Undo,
                Cmd::Redo => EditOp::Redo,
                _ => return,
            };
            let p = &mut self.panes[self.active_pane];
            let Some(i) = p.tabs.len().checked_sub(1).map(|n| p.active.min(n)) else { return };
            let v = &mut p.tabs[i];
            let Some(d) = self.docs.get_mut(&v.doc) else { return };
            let out = crate::ui_table::edit_op(d, v, op);
            if let Some(clip) = out.clipboard {
                ctx.copy_text(clip);
            }
            if let Some(s) = out.status {
                self.table_status = Some((s, Instant::now()));
            }
            return;
        }
        if let Some(mut ed) = self.ed() {
            if let Some(clip) = ed.apply(cmd) {
                ctx.copy_text(clip);
            }
        }
    }

    pub fn message(&mut self, title: &str, text: impl Into<String>) {
        self.dialog = Some(Dialog::Message { title: title.into(), text: text.into() });
    }

    /// Startet die Suche nach einer neueren Version im Hintergrund.
    pub fn start_update_check(&mut self, manual: bool) {
        if self.update_rx.is_some() {
            return;
        }
        self.settings.last_update_check = crate::update::now_secs();
        self.update_rx = Some((crate::update::check_in_background(self.ctx.clone()), manual));
    }

    fn poll_update(&mut self) {
        use crate::update::Outcome;
        use std::sync::mpsc::TryRecvError;
        self.poll_update_job();
        if let Some((rx, manual)) = &self.update_rx {
            let manual = *manual;
            match rx.try_recv() {
                Ok(outcome) => {
                    self.update_rx = None;
                    match outcome {
                        Outcome::Newer(r) => self.update_found = Some(r),
                        Outcome::UpToDate if manual => {
                            self.message(&crate::t!("app.check_updates"), crate::t!("update_msg.up_to_date", version = crate::update::VERSION));
                        }
                        Outcome::Failed(e) if manual => {
                            self.message(&crate::t!("app.check_updates"), crate::t!("update_msg.failed", error = e));
                        }
                        // Automatische Suche: ohne Neuigkeit kein Dialog.
                        _ => {}
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.update_rx = None,
            }
        }
        if self.dialog.is_none() {
            if let Some(release) = self.update_found.take() {
                let plan = crate::update::kind::plan(&release);
                self.dialog = Some(Dialog::Update { release, auto: self.settings.update_check, plan });
            }
        }
    }

    /// Installiert die bereitgestellte neue Version (höchstens einmal). Schlägt es fehl und liegt die
    /// bisherige Version wieder an ihrem Platz, wird die bereitgestellte Datei gelöscht – die
    /// Programmdatei selbst nie. Ist auch das Zurückholen gescheitert, bleiben beide Dateien liegen.
    pub fn install_pending_update(&mut self) -> Result<(), crate::update::install::InstallError> {
        use crate::update::install::InstallError;
        let Some(p) = self.pending_update.take() else { return Ok(()) };
        let result = crate::update::install::apply(&p, self.update_spawn);
        if let Err(InstallError::Failed(_)) = result {
            let _ = std::fs::remove_file(&p.staged);
        }
        result
    }

    /// Das Schließen geht wirklich durch: jetzt installieren. Klappt das nicht, bleibt Quillpad
    /// offen und meldet den Fehler.
    fn install_on_close(&mut self, ctx: &Context) {
        use crate::update::install::InstallError;
        let Some(target) = self.pending_update.as_ref().map(|p| p.target.clone()) else { return };
        let text = match self.install_pending_update() {
            Ok(()) => return,
            Err(InstallError::Failed(e)) => crate::t!("update_msg.install_failed", error = e),
            Err(InstallError::RollbackFailed { error, restore_error, old, staged }) => crate::t!(
                "update_msg.rollback_failed",
                error = error,
                restore_error = restore_error,
                old = old.display(),
                new = staged.display(),
                target = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            ),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.close_confirmed = false;
        self.message(&crate::t!("update.title"), text);
    }

    /// Schließen abgebrochen: auch das Update entfällt; nur die bereitgestellte Datei wird gelöscht.
    pub(crate) fn drop_pending_update(&mut self) {
        if let Some(p) = self.pending_update.take() {
            let _ = std::fs::remove_file(&p.staged);
        }
    }

    /// Bricht den Download ab (Esc, „Abbrechen“). Liegt schon ein fertiges Ergebnis bereit, wird
    /// dessen Datei gelöscht; endet der Auftrag erst später, räumt er selbst auf.
    pub fn cancel_update_job(&mut self) {
        let Some(job) = self.update_job.take() else { return };
        job.progress.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Ok(Ok(p)) = job.rx.try_recv() {
            let _ = std::fs::remove_file(&p.staged);
        }
    }

    /// Ergebnis des Downloads abholen. Fertig → Fenster schließen, installiert wird beim Schließen.
    fn poll_update_job(&mut self) {
        use crate::update::download::JobError;
        use std::sync::mpsc::TryRecvError;
        // Update-Fenster zu (z. B. durch einen anderen Dialog ersetzt): Auftrag verwerfen.
        if !matches!(self.dialog, Some(Dialog::Update { .. })) {
            self.cancel_update_job();
            return;
        }
        let Some(job) = &self.update_job else { return };
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(JobError::Cancelled),
        };
        self.update_job = None;
        self.dialog = None;
        let title = crate::t!("update.title");
        match result {
            Ok(prepared) => {
                self.pending_update = Some(prepared);
                // Eine späte Suche darf das Update-Fenster nicht neu öffnen (Schließen, zweiter Auftrag).
                self.update_found = None;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(JobError::Cancelled) => {}
            Err(JobError::Checksum) => self.message(&title, crate::t!("update_msg.checksum")),
            Err(JobError::TooLarge) => self.message(&title, crate::t!("update_msg.too_large")),
            Err(JobError::Download(e)) => self.message(&title, crate::t!("update_msg.download_failed", error = e)),
            Err(JobError::Extract(e)) => self.message(&title, crate::t!("update_msg.extract_failed", error = e)),
        }
    }

    pub fn focus_editor(&mut self) {
        self.cur_view_mut().want_focus = true;
    }

    // ---------- Dateien ----------

    pub fn activate_doc(&mut self, id: DocId) -> bool {
        // Tabwechsel außerhalb von `run` (Treffer, schon offene Datei): nichts offen lassen.
        self.commit_table_edits(false);
        for pane in 0..2 {
            if let Some(i) = self.panes[pane].tabs.iter().position(|v| v.doc == id) {
                self.panes[pane].active = i;
                self.activate_pane(pane);
                self.focus_editor();
                return true;
            }
        }
        false
    }

    /// Ab dieser Größe gelten die Einschränkungen für große Dateien.
    pub fn is_large(&self, size: u64) -> bool {
        self.settings.large_file_enabled && size >= self.settings.large_file_mb.clamp(1, 4096) << 20
    }

    /// Öffnet eine Datei. Ein leeres, unverändertes „neu N“ wird dabei ersetzt.
    pub fn open_path(&mut self, path: &Path) -> Option<DocId> {
        self.open_path_checked(path, false)
    }

    pub fn open_path_checked(&mut self, path: &Path, confirmed_huge: bool) -> Option<DocId> {
        let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let full = strip_verbatim(full);
        if let Some(id) = self.docs.values().find(|d| d.path.as_deref() == Some(full.as_path())).map(|d| d.id) {
            self.activate_doc(id);
            return Some(id);
        }
        let size = std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
        if !confirmed_huge && !self.settings.suppress_2gb_warning && huge_warning_needed(size) {
            self.dialog = Some(Dialog::HugeOpen { path: full });
            return None;
        }
        let bytes = match std::fs::read(&full) {
            Ok(b) => b,
            Err(e) => {
                self.message(&crate::t!("app.open_file"), crate::t!("msg.open_failed", path = full.display(), error = e));
                return None;
            }
        };
        let large = self.is_large(size);
        if large {
            // Große Dateien schalten den Zeilenumbruch der Ansicht ab.
            self.settings.ed.wrap = false;
        }
        let l = fileio::decode(&bytes, Eol::from_name(&self.settings.default_eol));
        let name = full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let id = self.alloc_doc(name.clone(), &l.text, l.enc, l.eol);
        // Große Dateien bleiben ohne Farben.
        let lang = if large { None } else { highlight::detect(&name, &l.text) };
        {
            let d = self.docs.get_mut(&id).expect("eben angelegt");
            d.path = Some(full.clone());
            d.disk_mtime = mtime(&full);
            d.large = large;
            d.hl.set_language(lang);
            crate::csv::setup(d);
        }
        let pane = self.active_pane;
        self.drop_blank_tab(pane);
        self.add_view(pane, id);
        self.auto_table_view();
        self.add_recent(&full);
        Some(id)
    }

    /// Ist der einzige Tab des Bereichs ein leeres, unverändertes neues Dokument, weicht er.
    fn drop_blank_tab(&mut self, pane: usize) {
        let replace_blank = {
            let tabs = &self.panes[pane].tabs;
            tabs.len() == 1 && {
                let d = &self.docs[&tabs[0].doc];
                d.path.is_none() && d.len() == 0 && !d.is_modified()
            }
        };
        if replace_blank {
            let old = self.panes[pane].tabs.remove(0).doc;
            self.panes[pane].active = 0;
            if !self.panes.iter().any(|p| p.tabs.iter().any(|v| v.doc == old)) {
                self.docs.remove(&old);
                self.speller.forget(old);
            }
        }
    }

    fn add_recent(&mut self, p: &Path) {
        let s = p.display().to_string();
        self.settings.recent.retain(|x| *x != s);
        self.settings.recent.insert(0, s);
        self.settings.recent.truncate(RECENT_MAX);
    }

    /// Schreibt ein Dokument. false, wenn nicht gespeichert wurde.
    pub fn write_doc(&mut self, id: DocId, path: &Path, as_copy: bool) -> bool {
        let Some(doc) = self.docs.get(&id) else { return false };
        let (bytes, lossy) = fileio::encode(&doc.full_text(), doc.enc, doc.eol);
        if lossy {
            self.dialog = Some(Dialog::LossySave { doc: id, path: path.to_path_buf() });
            return false;
        }
        if let Err(e) = fileio::write_atomic(path, &bytes) {
            self.message(&crate::t!("app.save"), crate::t!("msg.save_failed", path = path.display(), error = e));
            return false;
        }
        if as_copy {
            return true;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let doc = self.docs.get_mut(&id).expect("oben geprüft");
        let path_changed = doc.path.as_deref() != Some(path);
        doc.path = Some(path.to_path_buf());
        doc.disk_mtime = mtime(path);
        doc.mark_saved();
        if path_changed && doc.hl.language.is_none() {
            let head = doc.slice(0, doc.len().min(200));
            doc.hl.set_language(highlight::detect(&name, &head));
        }
        self.add_recent(path);
        true
    }

    /// Speichert geänderte Dateien nach der Einstellung, still und ohne Dialog.
    /// Überschreibt nie etwas, das sich auf der Festplatte geändert hat, und verliert keine Zeichen.
    pub fn autosave_tick(&mut self, now: Instant, focus_lost: bool) {
        use crate::settings::AutoSave;
        let mode = self.settings.autosave;
        if mode == AutoSave::Off || (mode == AutoSave::OnFocusLoss && !focus_lost) {
            return;
        }
        let ids: Vec<DocId> = self.docs.keys().copied().collect();
        for id in ids {
            let d = &self.docs[&id];
            let Some(path) = d.path.clone() else { continue };
            if !d.is_modified() || d.read_only || d.monitor || d.autosave_skip_rev == Some(d.rev) {
                continue;
            }
            if mode == AutoSave::AfterPause && now.saturating_duration_since(d.last_edit) < AUTOSAVE_PAUSE {
                continue;
            }
            if matches!(self.dialog, Some(Dialog::ReloadAsk { doc } | Dialog::DeletedAsk { doc }) if doc == id) {
                // Eine Änderung von außen ist gemeldet und noch nicht beantwortet.
                continue;
            }
            let rev = d.rev;
            let (bytes, lossy) = fileio::encode(&d.full_text(), d.enc, d.eol);
            let disk = mtime(&path);
            let ok = !lossy && disk.is_some() && disk == d.disk_mtime && fileio::write_atomic(&path, &bytes).is_ok();
            let d = self.docs.get_mut(&id).expect("oben geprüft");
            if ok {
                d.disk_mtime = mtime(&path);
                d.mark_saved();
            } else {
                d.autosave_skip_rev = Some(rev);
            }
        }
    }

    pub fn save_doc(&mut self, id: DocId) -> bool {
        match self.docs.get(&id).and_then(|d| d.path.clone()) {
            Some(p) => self.write_doc(id, &p, false),
            None => self.save_as(id),
        }
    }

    fn save_as(&mut self, id: DocId) -> bool {
        let Some(doc) = self.docs.get(&id) else { return false };
        let mut dlg = rfd::FileDialog::new().set_file_name(doc.name());
        if let Some(dir) = doc.path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        match dlg.save_file() {
            Some(p) => self.write_doc(id, &p, false),
            None => false,
        }
    }

    /// Lädt von der Festplatte neu.
    pub fn reload_doc(&mut self, id: DocId) {
        let Some(path) = self.docs.get(&id).and_then(|d| d.path.clone()) else { return };
        match std::fs::read(&path) {
            Ok(bytes) => {
                let l = fileio::decode(&bytes, Eol::from_name(&self.settings.default_eol));
                let d = self.docs.get_mut(&id).expect("oben geprüft");
                d.reset_text(&l.text);
                d.enc = l.enc;
                d.eol = l.eol;
                d.disk_mtime = mtime(&path);
                let prev = d.csv.as_ref().map(|c| (c.dialect, c.manual));
                crate::csv::setup(d);
                // Eine von Hand geöffnete Tabelle (etwa bei einer .txt) behält ihren
                // Dialekt; setup verwirft ihn bei Dateien, die keine Tabellendateien sind.
                let shown = self.panes.iter().any(|p| p.tabs.iter().any(|v| v.doc == id && v.table.is_some()));
                let d = self.docs.get_mut(&id).expect("oben geprüft");
                if d.csv.is_none() && shown && !d.large {
                    let mut c = crate::csv::DocCsv::new(match prev {
                        Some((dialect, true)) => dialect,
                        _ => crate::csv::detect_doc(d),
                    });
                    c.manual = prev.is_some_and(|(_, m)| m);
                    d.csv = Some(c);
                }
                for p in self.panes.iter_mut() {
                    for v in p.tabs.iter_mut().filter(|v| v.doc == id) {
                        v.box_sel = None;
                    }
                }
            }
            Err(e) => self.message(&crate::t!("app.reload"), crate::t!("msg.read_failed", path = path.display(), error = e)),
        }
    }

    pub fn close_view(&mut self, pane: usize, idx: usize) {
        if idx >= self.panes[pane].tabs.len() {
            return;
        }
        let id = self.panes[pane].tabs[idx].doc;
        let v = self.panes[pane].tabs.remove(idx);
        let p = &mut self.panes[pane];
        if p.active >= p.tabs.len() {
            p.active = p.tabs.len().saturating_sub(1);
        } else if idx < p.active {
            p.active -= 1;
        }
        if !self.panes.iter().any(|p| p.tabs.iter().any(|v| v.doc == id)) {
            self.remove_backup(id);
            if let Some(path) = self.docs.get(&id).and_then(|d| d.path.clone()) {
                let m = v.sels.main();
                self.closed.retain(|c| c.path != path);
                self.closed.push(ClosedTab { path, anchor: m.anchor, head: m.head, top_row: v.top_row });
                let extra = self.closed.len().saturating_sub(CLOSED_MAX);
                self.closed.drain(..extra);
            }
            self.docs.remove(&id);
            self.speller.forget(id);
        }
        if self.panes[1].tabs.is_empty() {
            self.active_pane = 0;
        }
        if self.panes[0].tabs.is_empty() {
            if self.panes[1].tabs.is_empty() {
                self.active_pane = 0;
                // Auch beim Beenden: bis das Fenster wirklich zu ist, laufen noch Bilder, und
                // scheitert dann das Update, bleibt Quillpad offen.
                self.new_doc();
            } else {
                self.panes.swap(0, 1);
                self.active_pane = 0;
            }
        }
        if !self.panes[self.active_pane].tabs.is_empty() {
            self.focus_editor();
        }
    }

    /// Öffnet den zuletzt geschlossenen Tab wieder, mit Schreibmarke und Bildlauf.
    pub fn reopen_closed(&mut self) {
        let Some(t) = self.closed.pop() else { return };
        if !t.path.exists() {
            self.message(&crate::t!("reopen.menu"), crate::t!("reopen.missing", path = t.path.display()));
            return;
        }
        // Ist die Datei schon offen, wird sie nur nach vorn geholt.
        let open = self.docs.values().find(|d| d.path.as_deref() == Some(t.path.as_path())).map(|d| d.id);
        if let Some(id) = open {
            self.activate_doc(id);
            return;
        }
        let Some(id) = self.open_path(&t.path) else { return };
        let n = self.docs[&id].len();
        let v = self.cur_view_mut();
        v.sels = SelSet::range(t.anchor.min(n), t.head.min(n));
        v.top_row = t.top_row;
        v.want_reveal = true;
    }

    /// Schließt eine Ansicht; ist es die letzte eines geänderten Dokuments, wird nachgefragt.
    fn request_close_view(&mut self, pane: usize, idx: usize) {
        let Some(id) = self.panes[pane].tabs.get(idx).map(|v| v.doc) else { return };
        let others = self.panes.iter().flat_map(|p| p.tabs.iter()).filter(|v| v.doc == id).count();
        if others <= 1 && self.docs[&id].is_modified() {
            self.closing.push(id);
        } else {
            self.close_view(pane, idx);
        }
    }

    pub fn close_doc_everywhere(&mut self, id: DocId) {
        for pane in 0..2 {
            while let Some(i) = self.panes[pane].tabs.iter().position(|v| v.doc == id) {
                self.close_view(pane, i);
            }
        }
    }

    /// Arbeitet die Warteschlange beim Schließen mehrerer Dokumente ab.
    fn process_closing(&mut self, ctx: &Context) {
        while self.dialog.is_none() {
            let Some(id) = self.closing.first().copied() else { break };
            if !self.docs.contains_key(&id) {
                self.closing.remove(0);
                continue;
            }
            if self.docs[&id].is_modified() {
                self.activate_doc(id);
                self.dialog = Some(Dialog::ConfirmClose { doc: id });
                break;
            }
            self.closing.remove(0);
            self.close_doc_everywhere(id);
        }
        if self.closing.is_empty() && self.dialog.is_none() && self.exit_after_close {
            self.exit_after_close = false;
            self.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub fn confirm_close_answer(&mut self, id: DocId, answer: Option<bool>) {
        self.dialog = None;
        match answer {
            // Abbrechen bricht auch ein wartendes Update ab.
            None => {
                self.closing.clear();
                self.exit_after_close = false;
                self.drop_pending_update();
            }
            Some(true) => {
                if self.save_doc(id) {
                    self.closing.retain(|d| *d != id);
                    self.close_doc_everywhere(id);
                }
                // Abgebrochen oder fehlgeschlagen: nichts schließen.
                else if self.dialog.is_none() {
                    self.closing.clear();
                    self.exit_after_close = false;
                    self.drop_pending_update();
                }
            }
            Some(false) => {
                self.closing.retain(|d| *d != id);
                self.close_doc_everywhere(id);
            }
        }
    }

    // ---------- Sitzung ----------

    fn restore_session(&mut self) {
        let Some(st) = self.storage.clone() else { return };
        if !self.settings.remember_session {
            return;
        }
        let session = st.load_session();
        let mut idmap: HashMap<u64, DocId> = HashMap::new();
        for pane in 0..2 {
            for t in &session.panes[pane] {
                let id = match idmap.get(&t.doc_id) {
                    Some(id) => *id,
                    None => {
                        let Some(id) = self.restore_doc(t, &st) else { continue };
                        idmap.insert(t.doc_id, id);
                        id
                    }
                };
                let rev = self.docs[&id].rev;
                let mut v = View::new(id, rev);
                let n = self.docs[&id].len();
                v.sels = SelSet::range(t.anchor.min(n), t.head.min(n));
                v.top_row = t.top_row;
                if crate::ui_table::auto_table(&self.docs[&id]) {
                    v.table = Some(Box::new(crate::ui_table::TableState::new(rev)));
                }
                self.panes[pane].tabs.push(v);
            }
            self.panes[pane].active = session.active[pane].min(self.panes[pane].tabs.len().saturating_sub(1));
        }
        if self.panes[0].tabs.is_empty() && !self.panes[1].tabs.is_empty() {
            self.panes.swap(0, 1);
        }
        self.active_pane = if self.panes[1].tabs.is_empty() { 0 } else { session.active_pane.min(1) };
    }

    fn restore_doc(&mut self, t: &SessionTab, st: &Storage) -> Option<DocId> {
        let backup = t.backup.as_ref().and_then(|b| std::fs::read(st.backup_dir().join(b)).ok());
        let path = t.path.as_ref().map(PathBuf::from);
        let from_backup = backup.is_some();
        let (text, enc, eol, mt) = match (&backup, &path) {
            (Some(b), _) => (
                fileio::to_lf(String::from_utf8_lossy(b).into_owned()),
                Enc::from_name(&t.enc),
                Eol::from_name(&t.eol),
                path.as_deref().and_then(mtime),
            ),
            (None, Some(p)) => {
                let bytes = std::fs::read(p).ok()?;
                let l = fileio::decode(&bytes, Eol::from_name(&self.settings.default_eol));
                (l.text, l.enc, l.eol, mtime(p))
            }
            (None, None) => (String::new(), Enc::from_name(&t.enc), Eol::from_name(&t.eol), None),
        };
        let id = self.alloc_doc(t.title.clone(), &text, enc, eol);
        let d = self.docs.get_mut(&id).expect("eben angelegt");
        d.path = path;
        d.disk_mtime = mt;
        d.read_only = t.read_only;
        d.extra_dirty = from_backup;
        d.large = self.settings.large_file_enabled && text.len() as u64 >= self.settings.large_file_mb.clamp(1, 4096) << 20;
        d.hl.set_language(if d.large { None } else { t.language.clone() });
        d.hl.manual = t.language_manual;
        d.spell = t.spell;
        d.spell_lang = t.spell_lang.clone();
        crate::csv::setup(d);
        d.bookmarks = t.bookmarks.iter().copied().filter(|l| *l < d.lines()).collect();
        Some(id)
    }

    fn backup_name(id: DocId) -> String {
        format!("{id}.txt")
    }

    fn remove_backup(&mut self, id: DocId) {
        if let Some(st) = &self.storage {
            let _ = std::fs::remove_file(st.backup_dir().join(Self::backup_name(id)));
        }
    }

    /// Sichert ungespeicherte Dokumente und merkt sich die offenen Tabs.
    pub fn save_session(&mut self) {
        let Some(st) = self.storage.clone() else { return };
        self.settings.find_history = self.find.history.clone();
        st.save_settings(&self.settings);
        if !self.settings.remember_session {
            let _ = st.save_session(&Session::default());
            return;
        }
        let dir = st.backup_dir();
        let _ = std::fs::create_dir_all(&dir);
        let mut session = Session { active_pane: self.active_pane, ..Default::default() };
        let mut keep: HashSet<String> = HashSet::new();
        for pane in 0..2 {
            session.active[pane] = self.panes[pane].active;
            for v in &self.panes[pane].tabs {
                let Some(d) = self.docs.get_mut(&v.doc) else { continue };
                let main = v.sels.main();
                let mut backup = None;
                if d.is_modified() || (d.path.is_none() && d.len() > 0) {
                    let name = Self::backup_name(d.id);
                    if d.backup_rev != d.rev || d.rev == 0 || d.backup_file.is_none() || !dir.join(&name).exists() {
                        if std::fs::write(dir.join(&name), d.full_text()).is_ok() {
                            d.backup_rev = d.rev;
                            d.backup_file = Some(name.clone());
                        }
                    }
                    keep.insert(name.clone());
                    backup = Some(name);
                }
                session.panes[pane].push(SessionTab {
                    doc_id: d.id,
                    path: d.path.as_ref().map(|p| p.display().to_string()),
                    title: d.title.clone(),
                    backup,
                    enc: d.enc.name(),
                    eol: d.eol.name().into(),
                    language: d.hl.language.clone(),
                    language_manual: d.hl.manual,
                    anchor: main.anchor,
                    head: main.head,
                    top_row: v.top_row,
                    bookmarks: d.bookmarks.iter().copied().collect(),
                    read_only: d.read_only,
                    spell: d.spell,
                    spell_lang: d.spell_lang.clone(),
                });
            }
        }
        st.save_session(&session);
        // Sicherungen entfernen, die zu keinem Tab mehr gehören (nur eigene Dateien in diesem Ordner).
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if !keep.contains(&n) && n.ends_with(".txt") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }

    fn timers(&mut self) {
        if self.last_backup.elapsed() > Duration::from_millis(BACKUP_INTERVAL_MS) {
            self.last_backup = Instant::now();
            let probe: u64 = self.docs.values().map(|d| d.rev + d.id).sum::<u64>() + self.docs.len() as u64;
            if probe != self.session_dirty_probe {
                self.session_dirty_probe = probe;
                self.save_session();
            }
        }
        if self.last_watch.elapsed() > Duration::from_millis(1200) {
            self.last_watch = Instant::now();
            self.check_disk_changes();
        }
    }

    pub fn check_disk_changes(&mut self) {
        let ids: Vec<DocId> = self.docs.keys().copied().collect();
        for id in ids {
            let d = &self.docs[&id];
            let Some(path) = d.path.clone() else { continue };
            let monitor = d.monitor;
            match (std::fs::metadata(&path).and_then(|m| m.modified()), d.disk_mtime) {
                (Ok(now), Some(known)) if now != known => {
                    if monitor {
                        self.reload_doc(id);
                        for p in self.panes.iter_mut() {
                            for v in p.tabs.iter_mut().filter(|v| v.doc == id) {
                                let n = self.docs[&id].len();
                                v.sels = SelSet::single(n);
                                v.want_reveal = true;
                                v.seen_rev = self.docs[&id].rev;
                            }
                        }
                    } else if self.settings.auto_reload && !self.docs[&id].is_modified() {
                        // Ohne Nachfrage neu laden geht nur, solange nichts verloren gehen kann.
                        self.reload_doc(id);
                    } else if self.dialog.is_none() {
                        self.docs.get_mut(&id).expect("vorhanden").disk_mtime = Some(now);
                        self.dialog = Some(Dialog::ReloadAsk { doc: id });
                        return;
                    }
                }
                (Err(_), Some(_)) if self.dialog.is_none() => {
                    let d = self.docs.get_mut(&id).expect("vorhanden");
                    d.disk_mtime = None;
                    d.extra_dirty = true;
                    self.dialog = Some(Dialog::DeletedAsk { doc: id });
                    return;
                }
                _ => {}
            }
        }
    }

    // ---------- Vergleich ----------

    /// Andere offene Dokumente für „Vergleichen mit …“, in der Reihenfolge der Tabs.
    pub fn compare_candidates(&self) -> Vec<(DocId, String)> {
        let cur = self.cur_id();
        let mut seen = HashSet::from([cur]);
        let mut out = Vec::new();
        for v in self.panes.iter().flat_map(|p| p.tabs.iter()) {
            if seen.insert(v.doc) {
                if let Some(d) = self.docs.get(&v.doc) {
                    out.push((v.doc, d.name()));
                }
            }
        }
        out
    }

    /// Vergleich starten: links das aktive Dokument in Bereich 0, rechts `id` in Bereich 1.
    pub fn compare_with(&mut self, id: DocId) {
        let left = self.cur_id();
        if id == left || !self.docs.contains_key(&id) {
            return;
        }
        self.md_preview = None;
        self.end_compare();
        for (pane, doc) in [(0, left), (1, id)] {
            if !self.panes[pane].tabs.iter().any(|v| v.doc == doc) {
                self.add_view(pane, doc);
            }
        }
        self.show_compared_as_text(left, id);
        self.activate_pane(0);
        self.focus_editor();
        self.compare = Some(crate::diff::Compare::new(left, id, self.sync_v));
        self.sync_v = true;
        self.start_compare_job();
    }

    pub fn end_compare(&mut self) {
        if let Some(c) = self.compare.take() {
            self.sync_v = c.sync_before;
        }
    }

    fn start_compare_job(&mut self) {
        let Some(c) = self.compare.as_mut() else { return };
        let (Some(l), Some(r)) = (self.docs.get(&c.left), self.docs.get(&c.right)) else { return };
        let ctx = self.ctx.clone();
        c.start(l.text.clone(), r.text.clone(), (l.rev, r.rev), move || ctx.request_repaint());
    }

    /// Bild für Bild: Ergebnis abholen, nach Änderungen neu rechnen, bei geschlossenem
    /// Dokument (oder leerem rechten Bereich) beenden.
    fn compare_tick(&mut self) {
        let Some(c) = &self.compare else { return };
        let (Some(l), Some(r)) = (self.docs.get(&c.left), self.docs.get(&c.right)) else {
            self.end_compare();
            return;
        };
        if self.panes[1].tabs.is_empty() {
            self.end_compare();
            return;
        }
        let cur = (l.rev, r.rev);
        let pause = crate::diff::EDIT_PAUSE;
        let waited = l.last_edit.elapsed().min(r.last_edit.elapsed());
        let c = self.compare.as_mut().expect("eben geprüft");
        c.poll(cur);
        if c.needs_job(cur) {
            if waited >= pause {
                self.start_compare_job();
            } else {
                self.ctx.request_repaint_after(pause - waited);
            }
        }
    }

    /// Zeigen beide Bereiche gerade die verglichenen Dokumente?
    pub fn compare_shown(&self) -> Option<&crate::diff::Compare> {
        let c = self.compare.as_ref()?;
        let doc = |pane: usize| {
            let p = &self.panes[pane];
            p.tabs.get(p.active).map(|v| v.doc)
        };
        (doc(0) == Some(c.left) && doc(1) == Some(c.right)).then_some(c)
    }

    /// Zeile der Schreibmarke und Seite (true = links) des aktiven Bereichs.
    fn diff_caret(&self) -> (usize, bool) {
        (self.cur_doc().text.char_to_line(self.cur_view().sels.main().head), self.active_pane == 0)
    }

    /// Die verglichenen Tabs nach vorn holen, offene Zellbearbeitungen übernehmen und beide als
    /// Text zeigen (Markierungen und Sprünge gibt es nur in der Textansicht). false, wenn ein
    /// Bereich das Dokument nicht mehr hat.
    fn show_compared_as_text(&mut self, left: DocId, right: DocId) -> bool {
        self.commit_table_edits(false);
        for (pane, doc) in [(0, left), (1, right)] {
            let Some(i) = self.panes[pane].tabs.iter().position(|v| v.doc == doc) else { return false };
            let p = &mut self.panes[pane];
            p.active = i;
            p.tabs[i].table = None;
        }
        true
    }

    fn diff_jump(&mut self, forward: bool) {
        let Some(c) = &self.compare else { return };
        let (left, right) = (c.left, c.right);
        // Zeigt ein Bereich gerade etwas anderes oder die Tabelle, kommen die verglichenen Tabs
        // als Text nach vorn.
        if !self.show_compared_as_text(left, right) {
            return;
        }
        let (line, from_left) = self.diff_caret();
        let c = self.compare.as_mut().expect("eben geprüft");
        let ch = crate::diff::changes(&c.hunks);
        let m = ch.len();
        if m == 0 {
            return;
        }
        let start = |k: usize| if from_left { c.hunks[k].left.start } else { c.hunks[k].right.start };
        let target = match (c.current, forward) {
            (Some(i), true) => (i + 1) % m,
            (Some(i), false) => (i + m - 1) % m,
            (None, true) => ch.iter().position(|&k| start(k) > line).unwrap_or(0),
            (None, false) => ch.iter().rposition(|&k| start(k) < line).unwrap_or(m - 1),
        };
        c.current = Some(target);
        let h = c.hunks[ch[target]].clone();
        for (pane, start) in [(0, h.left.start), (1, h.right.start)] {
            let p = &mut self.panes[pane];
            let v = &mut p.tabs[p.active];
            let Some(d) = self.docs.get(&v.doc) else { continue };
            let pos = d.line_start(start.min(d.lines().saturating_sub(1)));
            v.sels = SelSet::single(pos);
            v.want_reveal = true;
        }
    }

    /// „Unterschied n von m“ bzw. „Keine Unterschiede“; `None` ohne Vergleich, solange der
    /// erste Auftrag läuft oder solange die Bereiche nicht die verglichenen Dokumente zeigen.
    pub fn diff_status(&self) -> Option<String> {
        let c = self.compare_shown().filter(|c| c.ready())?;
        let ch = crate::diff::changes(&c.hunks);
        let m = ch.len();
        if m == 0 {
            return Some(crate::t!("diff.none"));
        }
        let n = match c.current {
            Some(i) => i + 1,
            None => {
                let (line, from_left) = self.diff_caret();
                let end = |k: usize| if from_left { c.hunks[k].left.end } else { c.hunks[k].right.end };
                ch.iter().position(|&k| end(k) > line).map_or(m, |i| i + 1)
            }
        };
        Some(crate::t!("diff.status", n = n, m = m))
    }

    // ---------- Aktionen ----------

    pub fn run_pending(&mut self, ctx: &Context) {
        for a in std::mem::take(&mut self.pending) {
            self.run(ctx, a);
        }
        self.process_closing(ctx);
    }

    fn toggle_symbol_all(&mut self) {
        let on = !(self.settings.ed.show_ws && self.settings.ed.show_eol);
        self.settings.ed.show_ws = on;
        self.settings.ed.show_eol = on;
    }

    fn cur_lines_for_bookmarks(&self) -> Vec<usize> {
        self.cur_doc().bookmarks.iter().copied().collect()
    }

    fn jump_bookmark(&mut self, forward: bool) {
        let line = {
            let d = self.cur_doc();
            let cur = d.text.char_to_line(self.cur_view().sels.main().head);
            let next = if forward {
                d.bookmarks.range(cur + 1..).next().or_else(|| d.bookmarks.iter().next())
            } else {
                d.bookmarks.range(..cur).next_back().or_else(|| d.bookmarks.iter().next_back())
            };
            next.copied()
        };
        if let Some(l) = line {
            self.goto_line(l);
        }
    }

    pub fn goto_line(&mut self, line: usize) {
        let d = self.cur_doc();
        let pos = d.line_start(line.min(d.lines() - 1));
        let v = self.cur_view_mut();
        v.sels = SelSet::single(pos);
        v.want_reveal = true;
        v.want_focus = true;
    }

    /// Öffnet das Rechtschreibmenü für das markierte Wort an `pos` im aktiven Dokument; ohne
    /// markiertes Wort dort gibt es keins. Die Vorschläge kommen aus einem Hintergrund-Thread.
    pub fn open_spell_menu_at(&mut self, pos: usize) {
        let d = self.cur_doc();
        let (id, rev, code) = (d.id, d.rev, crate::spell::doc_code(d));
        let found = if crate::spell::spell_enabled(d) { self.speller.bad_word_at(id, pos) } else { None };
        let Some((start, end)) = found.filter(|&(_, end)| end <= d.len()) else {
            self.spell_menu = None;
            return;
        };
        // Dasselbe Wort im selben Stand und in derselben Sprache: Menü und laufende Suche bleiben.
        if self.spell_menu.as_ref().is_some_and(|m| (m.doc, m.start, m.end, m.rev, m.code.as_str()) == (id, start, end, rev, code.as_str())) {
            return;
        }
        let word = self.cur_doc().slice(start, end);
        let rx = self.speller.dictionary(&code).map(|dict| {
            let (tx, rx) = std::sync::mpsc::channel();
            let (w, ctx) = (word.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(crate::spell::suggest_words(&dict, &w, SPELL_SUGGESTIONS));
                ctx.request_repaint();
            });
            rx
        });
        self.spell_menu = Some(SpellMenu { pane: self.active_pane, doc: id, start, end, word, suggestions: Vec::new(), code, rev, rx });
    }

    /// Übernimmt fertige Vorschläge; hat sich das Dokument inzwischen geändert, verfallen sie.
    fn poll_spell_menu(&mut self) {
        let Some(m) = self.spell_menu.as_mut() else { return };
        let Some(rx) = &m.rx else { return };
        let got = match rx.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Vec::new(),
        };
        m.rx = None;
        if self.docs.get(&m.doc).is_some_and(|d| d.rev == m.rev) {
            m.suggestions = got;
        }
    }

    /// Ersetzt ein falsch geschriebenes Wort wie `transform_selection`: nicht in der Tabelle,
    /// nicht schreibgeschützt, ein Rückgängig-Schritt. Steht das Wort nicht mehr dort, nichts.
    fn spell_replace(&mut self, pane: usize, doc: DocId, start: usize, end: usize, word: &str, with: String) {
        self.spell_menu = None;
        // Zeigt der Bereich des Menüs das Dokument noch, bleibt er aktiv (auch bei geklonter Ansicht).
        let in_pane = self.panes.get(pane).and_then(|p| p.tabs.get(p.active)).is_some_and(|v| v.doc == doc);
        if in_pane {
            self.commit_table_edits(false);
            self.activate_pane(pane);
            self.focus_editor();
        } else if !self.activate_doc(doc) {
            return;
        }
        if self.cur_view().table.is_some() {
            return;
        }
        let d = self.cur_doc();
        if start > end || end > d.len() || d.slice(start, end) != word {
            return;
        }
        if d.read_only {
            self.message(&crate::t!("spell.menu_check"), crate::t!("find.read_only"));
            return;
        }
        self.apply_cmd(Cmd::ReplaceRange { start, end, text: with });
    }

    /// Wörterbuch importieren: Dateiauswahl, dann `start_import`.
    fn import_dictionary(&mut self) {
        if self.refuse_second_import() {
            return;
        }
        if self.storage.is_none() {
            self.message(&crate::t!("spell.import"), crate::spell::ImportError::NoStorage.message());
            return;
        }
        if let Some(src) = rfd::FileDialog::new().add_filter("Hunspell", &["xpi", "aff", "dic"]).pick_file() {
            self.start_import(src);
        }
    }

    /// Importiert `src` im Hintergrund (das Prüfen des Wörterbuchs dauert); bis dahin steht
    /// „wird geprüft“ da, danach das Ergebnis.
    /// Läuft schon ein Import, gibt es nur die Meldung: ein zweiter würde den ersten überschreiben.
    fn refuse_second_import(&mut self) -> bool {
        if self.import_job.is_some() {
            self.message(&crate::t!("spell.import"), crate::t!("spell.import_running"));
        }
        self.import_job.is_some()
    }

    pub fn start_import(&mut self, src: PathBuf) {
        if self.refuse_second_import() {
            return;
        }
        let title = crate::t!("spell.import");
        let Some(dir) = self.storage.as_ref().map(|s| s.dir.clone()) else {
            self.message(&title, crate::spell::ImportError::NoStorage.message());
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::spell::import(&src, &dir));
            ctx.request_repaint();
        });
        self.import_job = Some(rx);
        self.message(&title, crate::t!("spell.checking"));
    }

    fn poll_import(&mut self) {
        let Some(rx) = &self.import_job else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(crate::spell::ImportError::Io(String::new())),
        };
        self.import_job = None;
        let text = match result {
            Ok(code) => {
                self.speller.refresh_languages();
                crate::t!("spell.imported", code = code)
            }
            Err(e) => crate::t!("spell.import_failed", error = e.message()),
        };
        self.message(&crate::t!("spell.import"), text);
    }

    /// Meldet einmal, wenn sich das Wörterbuch einer gewählten Sprache nicht laden ließ;
    /// sonst sähe „keine Fehler“ genauso aus wie „Wörterbuch kaputt“.
    fn report_spell_load_failure(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        if let Some(code) = self.speller.take_load_failure() {
            self.message(&crate::t!("spell.menu_check"), crate::t!("spell.load_failed", code = code));
        }
    }

    /// Wendet `f` auf die Hauptauswahl (ohne Auswahl: das ganze Dokument) an. Ein Fehler zeigt
    /// eine Meldung und setzt, wenn bekannt, die Schreibmarke an die Fehlerstelle.
    pub fn transform_selection(&mut self, title: &str, f: impl FnOnce(&str) -> Result<String, TransformError>) {
        if self.cur_view().table.is_some() {
            return;
        }
        if self.cur_doc().read_only {
            self.message(title, crate::t!("find.read_only"));
            return;
        }
        let main = self.cur_view().sels.main();
        let (start, end) = if main.is_empty() { (0, self.cur_doc().len()) } else { (main.start(), main.end()) };
        let input = self.cur_doc().slice(start, end);
        match f(&input) {
            Ok(text) => self.apply_cmd(Cmd::ReplaceRange { start, end, text }),
            Err(e) => {
                self.message(title, e.message);
                if let Some(at) = e.at {
                    let v = self.cur_view_mut();
                    v.sels = SelSet::single(start + at);
                    v.want_reveal = true;
                    v.want_focus = true;
                }
            }
        }
    }

    /// Formatiert die Auswahl (ohne Auswahl: das Dokument) als JSON oder XML.
    fn format_selection(&mut self, kind: crate::format::FormatKind) {
        use crate::format::{self as f, FormatKind as K};
        let unit = crate::editor::indent_unit(&self.settings.ed);
        let main = self.cur_view().sels.main();
        let whole = main.is_empty();
        let base = if whole {
            String::new()
        } else {
            let d = self.cur_doc();
            let from = d.line_start(d.text.char_to_line(main.start()));
            let before = d.slice(from, main.start());
            if before.chars().all(|c| c == ' ' || c == '\t') { before } else { String::new() }
        };
        let json = matches!(kind, K::JsonPretty | K::JsonCompact);
        let title = crate::t!("format.menu");
        self.transform_selection(&title, |text| {
            let r = match kind {
                K::JsonPretty => f::json_pretty(text, &unit),
                K::JsonCompact => f::json_compact(text),
                K::XmlPretty => f::xml_pretty(text, &unit, &base),
                K::XmlCompact => f::xml_compact(text),
            };
            match r {
                Ok(mut s) => {
                    if whole && text.ends_with('\n') {
                        s.push('\n');
                    }
                    // XML setzt `base` selbst, nur an eigenen Zeilenanfängen.
                    Ok(if json { f::indent_following_lines(&s, &base) } else { s })
                }
                Err(e) => {
                    let (line, col, error) = (e.line, e.col, e.detail);
                    let message = if json {
                        crate::t!("format.invalid_json", line = line, col = col, error = error)
                    } else {
                        crate::t!("format.invalid_xml", line = line, col = col, error = error)
                    };
                    Err(TransformError { message, at: Some(e.offset) })
                }
            }
        });
    }

    pub fn select_range(&mut self, a: usize, b: usize) {
        let v = self.cur_view_mut();
        v.sels = SelSet::range(a, b);
        v.want_reveal = true;
    }

    /// Fügt pro Zeile ab dem Cursor einen Text in derselben Spalte ein.
    pub fn column_insert(&mut self, values: impl Fn(usize, usize) -> String) {
        let (first, last, col) = {
            let d = self.cur_doc();
            let sels = &self.cur_view().sels;
            let main = sels.main();
            let col_pos = sels.sels.iter().map(|s| s.start()).min().unwrap_or(main.head);
            let l0 = d.text.char_to_line(col_pos);
            let col = col_pos - d.line_start(l0);
            let l1 = if sels.sels.len() > 1 {
                d.text.char_to_line(sels.sels.last().expect("nicht leer").start())
            } else if !main.is_empty() {
                d.text.char_to_line(main.end())
            } else {
                d.lines() - 1
            };
            (l0, l1, col)
        };
        let before = self.cur_view().sels.clone();
        let id = self.cur_id();
        let d = self.docs.get_mut(&id).expect("offen");
        if d.read_only {
            return;
        }
        d.begin(Kind::Other, &before);
        for line in (first..=last).rev() {
            let len = d.line_len(line);
            let value = values(line - first, last - first + 1);
            let at = d.line_start(line) + col.min(len);
            let pad = " ".repeat(col.saturating_sub(len));
            d.splice(at, at, &format!("{pad}{value}"));
        }
        let start = d.line_start(first) + col.min(d.line_len(first));
        let after = SelSet::single(start);
        d.commit(&after);
        let rev = d.rev;
        let v = self.cur_view_mut();
        v.sels = after;
        v.seen_rev = rev;
    }

    fn hash_text(&self) -> String {
        let main = self.cur_view().sels.main();
        let d = self.cur_doc();
        if main.is_empty() {
            d.full_text()
        } else {
            d.slice(main.start(), main.end())
        }
    }

    pub fn change_font_size(&mut self, size: f32) {
        self.settings.font_size = size.clamp(6.0, 72.0);
        self.metrics = None;
    }

    pub fn run(&mut self, ctx: &Context, a: Action) {
        self.sync_views();
        // Speichern, Schließen, Tabwechsel, Springen: nichts Getipptes darf verloren gehen.
        // Den Fokus bekommt die Tabelle nur zurück, wo die Aktion ihn nicht woandershin legt
        // (Suchleiste, Dialoge).
        let refocus = matches!(
            a,
            Action::Cmd(_)
                | Action::Paste
                | Action::Save
                | Action::SaveAs
                | Action::SaveCopy
                | Action::SaveAll
                | Action::FindNext
                | Action::FindPrev
                | Action::FindSelectedNext
                | Action::BookmarkToggle
                | Action::BookmarkNext
                | Action::BookmarkPrev
                | Action::ZoomIn
                | Action::ZoomOut
                | Action::ZoomReset
        ) || matches!(a, Action::Table(c) if c != crate::ui_table::TableCmd::ShowFilter);
        self.commit_table_edits(refocus);
        match a {
            Action::Cmd(c) => self.apply_cmd(c),
            Action::Paste => match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(t) => self.apply_cmd(Cmd::Paste(t)),
                Err(_) => self.message(&crate::t!("app.paste"), crate::t!("msg.clipboard_no_text")),
            },
            Action::New => {
                self.new_doc();
            }
            Action::Open => {
                let mut dlg = rfd::FileDialog::new();
                if let Some(dir) = self.cur_doc().path.as_ref().and_then(|p| p.parent()) {
                    dlg = dlg.set_directory(dir);
                }
                if let Some(files) = dlg.pick_files() {
                    for f in files {
                        self.open_path(&f);
                    }
                }
            }
            Action::OpenPath(p) => {
                self.open_path(&p);
            }
            Action::Reload => {
                let id = self.cur_id();
                if self.cur_doc().is_modified() {
                    self.dialog = Some(Dialog::ReloadAsk { doc: id });
                } else {
                    self.reload_doc(id);
                }
            }
            Action::Save => {
                let id = self.cur_id();
                self.save_doc(id);
            }
            Action::SaveAs => {
                let id = self.cur_id();
                self.save_as(id);
            }
            Action::SaveCopy => {
                let id = self.cur_id();
                if let Some(p) = rfd::FileDialog::new().set_file_name(self.cur_doc().name()).save_file() {
                    self.write_doc(id, &p, true);
                }
            }
            Action::SaveAll => {
                let ids: Vec<DocId> = self.docs.values().filter(|d| d.is_modified()).map(|d| d.id).collect();
                for id in ids {
                    self.activate_doc(id);
                    if !self.save_doc(id) {
                        break;
                    }
                }
            }
            Action::Rename => {
                if self.cur_doc().path.is_none() {
                    let name = self.cur_doc().title.clone();
                    self.dialog = Some(Dialog::Rename { name, first: true });
                } else {
                    let name = self.cur_doc().name();
                    self.dialog = Some(Dialog::Rename { name, first: true });
                }
            }
            Action::Close => {
                let p = self.active_pane;
                let i = self.panes[p].active;
                self.request_close_view(p, i);
            }
            Action::ReopenClosed => self.reopen_closed(),
            Action::CloseAll => {
                self.closing = self.docs.keys().copied().collect();
                self.closing.sort();
            }
            Action::CloseOthers => {
                let keep = self.cur_id();
                self.closing = self.docs.keys().copied().filter(|d| *d != keep).collect();
                self.closing.sort();
            }
            Action::CloseTab(p, i) => self.request_close_view(p, i),
            Action::CloseOthersOf(p, i) => {
                if let Some(keep) = self.panes[p].tabs.get(i).map(|v| v.doc) {
                    self.closing = self.docs.keys().copied().filter(|d| *d != keep).collect();
                    self.closing.sort();
                }
            }
            Action::ActivateTab(p, i) => {
                if i < self.panes[p].tabs.len() {
                    self.panes[p].active = i;
                    self.activate_pane(p);
                    self.focus_editor();
                }
            }
            Action::NextTab | Action::PrevTab => {
                let p = &mut self.panes[self.active_pane];
                let n = p.tabs.len();
                if n > 0 {
                    p.active = if matches!(a, Action::NextTab) { (p.active + 1) % n } else { (p.active + n - 1) % n };
                }
                self.focus_editor();
            }
            Action::Print => self.open_print(),
            Action::Exit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::OpenExplorer => {
                if let Some(p) = self.cur_doc().path.clone() {
                    #[cfg(windows)]
                    {
                        let _ = std::process::Command::new("explorer").arg("/select,").arg(&p).spawn();
                    }
                    #[cfg(not(windows))]
                    {
                        open_external(p.parent().unwrap_or(&p));
                    }
                }
            }
            Action::OpenTerminal => {
                if let Some(dir) = self.cur_doc().path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf) {
                    #[cfg(windows)]
                    {
                        let _ = std::process::Command::new("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn();
                    }
                    #[cfg(not(windows))]
                    {
                        // Das erste vorhandene Terminal; welche es gibt, hängt von der Linux-Variante ab.
                        let started = ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "xterm"]
                            .iter()
                            .any(|t| std::process::Command::new(t).current_dir(&dir).spawn().is_ok());
                        if !started {
                            self.message(&crate::t!("app.terminal"), crate::t!("msg.no_terminal"));
                        }
                    }
                }
            }
            Action::CopyFullPath => {
                let t = self.cur_doc().path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| self.cur_doc().title.clone());
                ctx.copy_text(t);
            }
            Action::CopyFileName => ctx.copy_text(self.cur_doc().name()),
            Action::CopyDirPath => {
                if let Some(d) = self.cur_doc().path.as_ref().and_then(|p| p.parent()) {
                    ctx.copy_text(d.display().to_string());
                }
            }
            Action::ToggleReadOnly => {
                let d = self.cur_doc_mut();
                d.read_only = !d.read_only;
            }
            Action::Codec(c) => {
                use crate::codec::CodecError;
                let title = crate::t!("codec.menu");
                self.transform_selection(&title, |text| {
                    crate::codec::apply(c, text).map_err(|e| match e {
                        CodecError::NotBase64 => TransformError { message: crate::t!("codec.not_base64"), at: None },
                        CodecError::NotUtf8 => TransformError { message: crate::t!("codec.not_utf8"), at: None },
                        CodecError::BadPercent(i) => TransformError { message: crate::t!("codec.bad_percent", pos = i + 1), at: Some(i) },
                    })
                });
            }
            Action::Format(kind) => self.format_selection(kind),
            Action::ShowFind(tab) => self.show_find(tab),
            Action::FindNext => {
                self.find_step(false);
            }
            Action::FindPrev => {
                self.find_step(true);
            }
            Action::FindSelectedNext => {
                let main = self.cur_view().sels.main();
                if !main.is_empty() {
                    self.find.what = self.cur_doc().slice(main.start(), main.end());
                }
                self.find_step(false);
            }
            Action::GoToDialog => self.dialog = Some(Dialog::GoTo { input: String::new(), by_offset: false, first: true }),
            Action::MatchBrace => {
                let head = self.cur_view().sels.main().head;
                if let Some((a, b)) = editor::matching_brace(self.cur_doc(), head) {
                    let target = if head == a || head == a + 1 { b } else { a };
                    let v = self.cur_view_mut();
                    v.sels = SelSet::single(target);
                    v.want_reveal = true;
                }
            }
            Action::BookmarkToggle => {
                let head = self.cur_view().sels.main().head;
                let d = self.cur_doc_mut();
                let line = d.text.char_to_line(head);
                if !d.bookmarks.remove(&line) {
                    d.bookmarks.insert(line);
                }
            }
            Action::BookmarkNext => self.jump_bookmark(true),
            Action::BookmarkPrev => self.jump_bookmark(false),
            Action::BookmarksClear => self.cur_doc_mut().bookmarks.clear(),
            Action::BookmarksInvert => {
                let d = self.cur_doc_mut();
                let all: std::collections::BTreeSet<usize> = (0..d.lines()).filter(|l| !d.bookmarks.contains(l)).collect();
                d.bookmarks = all;
            }
            Action::BookmarksCopyLines => {
                let lines = self.cur_lines_for_bookmarks();
                let d = self.cur_doc();
                let t = lines.iter().map(|l| d.line_text(*l)).collect::<Vec<_>>().join("\n");
                ctx.copy_text(t);
            }
            Action::BookmarksDeleteLines => {
                let lines = self.cur_lines_for_bookmarks();
                if lines.is_empty() || self.cur_doc().read_only {
                    return;
                }
                let before = self.cur_view().sels.clone();
                let d = self.cur_doc_mut();
                d.begin(Kind::Other, &before);
                for l in lines.iter().rev() {
                    let n = d.lines();
                    let (a, b) = if *l + 1 < n {
                        (d.line_start(*l), d.line_start(*l + 1))
                    } else if *l > 0 {
                        (d.line_end(*l - 1), d.line_end(*l))
                    } else {
                        (0, d.line_end(*l))
                    };
                    d.splice(a, b, "");
                }
                d.commit(&SelSet::single(0));
                let rev = d.rev;
                let v = self.cur_view_mut();
                v.sels = SelSet::single(0);
                v.seen_rev = rev;
            }
            Action::ClearMarks => self.cur_doc_mut().marks.clear(),
            Action::ToggleWrap => self.settings.ed.wrap = !self.settings.ed.wrap,
            Action::ToggleWs => self.settings.ed.show_ws = !self.settings.ed.show_ws,
            Action::ToggleEol => self.settings.ed.show_eol = !self.settings.ed.show_eol,
            Action::ToggleAllSymbols => self.toggle_symbol_all(),
            Action::ToggleGuides => self.settings.ed.indent_guides = !self.settings.ed.indent_guides,
            Action::ToggleLineNumbers => self.settings.ed.line_numbers = !self.settings.ed.line_numbers,
            Action::ToggleTable => self.toggle_table(),
            Action::ToggleMarkdownPreview => {
                if self.md_preview.is_some() {
                    self.md_preview = None;
                } else if crate::ui_preview::pane0_is_markdown(self) {
                    // Vorschau und Vergleich brauchen beide die rechte Hälfte.
                    self.end_compare();
                    self.md_preview = Some(Default::default());
                    self.active_pane = 0;
                }
                self.focus_editor();
            }
            Action::ToggleSpell => {
                let d = self.cur_doc_mut();
                d.spell = Some(!crate::spell::spell_enabled(d));
            }
            Action::SetSpellLang(code) => self.cur_doc_mut().spell_lang = Some(code),
            Action::SpellReplace { pane, doc, start, end, word, with } => self.spell_replace(pane, doc, start, end, &word, with),
            Action::SpellAdd(w) => {
                self.spell_menu = None;
                self.speller.add_personal(&w);
            }
            Action::SpellIgnore(w) => {
                self.spell_menu = None;
                self.speller.ignore(&w);
            }
            Action::ImportDictionary => self.import_dictionary(),
            Action::Table(c) => self.table_cmd(c),
            Action::CompareDialog => self.dialog = Some(Dialog::ComparePick { selected: 0 }),
            Action::CompareWith(id) => self.compare_with(id),
            Action::CompareEnd => self.end_compare(),
            Action::DiffNext => self.diff_jump(true),
            Action::DiffPrev => self.diff_jump(false),
            Action::CsvDialect(dl) => {
                let d = self.cur_doc_mut();
                if let Some(c) = d.csv.as_mut() {
                    if c.dialect != dl {
                        c.set_dialect(dl);
                    }
                }
                // Sofort umfärben, damit schon das nächste Bild die neue Spalte meldet.
                let delim = crate::csv::hl_delim(d);
                d.hl.set_csv(delim);
            }
            Action::ZoomIn => self.change_font_size(self.settings.font_size + 1.0),
            Action::ZoomOut => self.change_font_size(self.settings.font_size - 1.0),
            Action::ZoomReset => self.change_font_size(16.0),
            Action::FoldAll => self.cur_doc_mut().fold_all(),
            Action::UnfoldAll => self.cur_doc_mut().unfold_all(),
            Action::FoldCurrent => {
                let head = self.cur_view().sels.main().head;
                let d = self.cur_doc_mut();
                let line = d.text.char_to_line(head);
                let mut l = line;
                loop {
                    if d.folded.contains_key(&l) || d.fold_end(l, true).is_some_and(|e| e >= line) {
                        d.toggle_fold(l);
                        break;
                    }
                    if l == 0 {
                        break;
                    }
                    l -= 1;
                }
                let start = d.line_start(l);
                let v = self.cur_view_mut();
                v.sels = SelSet::single(start);
            }
            Action::ToggleOnTop => {
                self.on_top = !self.on_top;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            Action::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            Action::MoveToOther => {
                self.md_preview = None;
                let from = self.active_pane;
                let to = 1 - from;
                if self.panes[from].tabs.len() + self.panes[to].tabs.len() > 1 {
                    let i = self.panes[from].active;
                    let v = self.panes[from].tabs.remove(i);
                    let f = &mut self.panes[from];
                    f.active = f.active.min(f.tabs.len().saturating_sub(1));
                    let t = &mut self.panes[to];
                    t.tabs.push(v);
                    t.active = t.tabs.len() - 1;
                    self.active_pane = to;
                    if self.panes[0].tabs.is_empty() {
                        self.panes.swap(0, 1);
                        self.active_pane = 0;
                    }
                    self.focus_editor();
                }
            }
            Action::CloneToOther => {
                self.md_preview = None;
                let id = self.cur_id();
                let to = 1 - self.active_pane;
                if let Some(i) = self.panes[to].tabs.iter().position(|v| v.doc == id) {
                    self.panes[to].active = i;
                    self.active_pane = to;
                } else {
                    let (top, sels) = (self.cur_view().top_row, self.cur_view().sels.clone());
                    self.add_view(to, id);
                    let v = self.cur_view_mut();
                    v.top_row = top;
                    v.sels = sels;
                }
            }
            Action::ToggleSyncV => {
                self.sync_v = !self.sync_v;
                // Während eines Vergleichs gewählt: gilt auch nach dessen Ende.
                if let Some(c) = &mut self.compare {
                    c.sync_before = self.sync_v;
                }
            }
            Action::ToggleSyncH => self.sync_h = !self.sync_h,
            Action::ToggleMap => self.show_map = !self.show_map,
            Action::ToggleFuncs => self.show_funcs = !self.show_funcs,
            Action::ToggleFolder => {
                self.show_folder = !self.show_folder;
                if self.show_folder && self.settings.workspace.is_none() {
                    self.pick_workspace();
                }
            }
            Action::PickWorkspace => self.pick_workspace(),
            Action::ToggleMonitor => {
                let d = self.cur_doc_mut();
                if d.path.is_some() {
                    d.monitor = !d.monitor;
                    d.read_only = d.monitor;
                }
            }
            Action::Summary => {
                let d = self.cur_doc();
                let s = textops::stats(&d.full_text());
                let sel: usize = self.cur_view().sels.sels.iter().map(|x| x.end() - x.start()).sum();
                let text = crate::t!(
                    "info.summary",
                    path = d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| d.title.clone()),
                    chars = s.chars,
                    words = s.words,
                    lines = s.lines,
                    bytes = s.bytes,
                    selected = sel,
                    encoding = d.enc.label(),
                    eol = d.eol.label(),
                );
                self.dialog = Some(Dialog::Summary { text });
            }
            Action::Encode(enc) => {
                // Dieselben Bytes neu lesen: bevorzugt von der Festplatte, sonst aus dem aktuellen Text.
                let id = self.cur_id();
                let d = &self.docs[&id];
                let bytes = if d.is_modified() {
                    None
                } else {
                    d.path.as_ref().and_then(|p| std::fs::read(p).ok())
                };
                let bytes = bytes.unwrap_or_else(|| fileio::encode(&d.full_text(), d.enc, d.eol).0);
                let text = fileio::to_lf(fileio::decode_with(&bytes, enc));
                let d = self.docs.get_mut(&id).expect("offen");
                let modified = d.is_modified();
                d.reset_text(&text);
                d.enc = enc;
                d.extra_dirty = modified;
                self.cur_view_mut().sels = SelSet::single(0);
            }
            Action::Convert(enc) => {
                let d = self.cur_doc_mut();
                if d.enc != enc {
                    d.enc = enc;
                    d.extra_dirty = true;
                }
            }
            Action::SetEol(e) => {
                let d = self.cur_doc_mut();
                if d.eol != e {
                    d.eol = e;
                    d.extra_dirty = true;
                }
            }
            Action::SetLanguage(l) => {
                let d = self.cur_doc_mut();
                d.hl.set_language(l);
                d.hl.manual = true;
            }
            Action::Preferences => self.dialog = Some(Dialog::Prefs),
            Action::SetTheme(t) => {
                self.settings.theme = t;
                self.style_dirty = true;
            }
            Action::Shortcuts => self.dialog = Some(Dialog::Shortcuts(Box::default())),
            Action::About => self.dialog = Some(Dialog::About),
            Action::CheckUpdates => self.start_update_check(true),
            Action::ColumnEditor => {
                self.dialog = Some(Dialog::Column {
                    text: String::new(),
                    numbers: false,
                    start: "1".into(),
                    step: "1".into(),
                    repeat: "1".into(),
                    leading: 0,
                    format: 0,
                })
            }
            Action::InsertDateTime => {
                let t = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                self.apply_cmd(Cmd::Insert(t));
            }
            Action::Autocomplete => {
                let id = self.cur_id();
                let p = &mut self.panes[self.active_pane];
                let i = p.active;
                let d = &self.docs[&id];
                editor::start_completion(d, &mut p.tabs[i]);
            }
            Action::Hash(kind) => {
                use md5::Digest as _;
                let text = self.hash_text();
                let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
                let (title, value) = match kind {
                    HashKind::Md5 => ("MD5", hex(&md5::Md5::digest(text.as_bytes()))),
                    HashKind::Sha1 => ("SHA-1", hex(&sha1::Sha1::digest(text.as_bytes()))),
                    HashKind::Sha256 => ("SHA-256", hex(&sha2::Sha256::digest(text.as_bytes()))),
                    HashKind::Sha512 => ("SHA-512", hex(&sha2::Sha512::digest(text.as_bytes()))),
                };
                self.dialog = Some(Dialog::Hash { title: title.into(), value });
            }
        }
    }

    fn pick_workspace(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            self.settings.workspace = Some(dir.display().to_string());
            self.folder_cache.clear();
            self.show_folder = true;
        }
    }

    // ---------- Hauptschleife ----------

    /// Sprache nach einer Änderung neu bestimmen, solange sie nicht von Hand gewählt wurde.
    /// So wird auch ein neues Dokument farbig, sobald es mit `#!/bin/bash` o. Ä. beginnt.
    fn auto_language(&mut self) {
        let d = self.cur_doc_mut();
        if d.large || d.hl.manual || d.hl.checked_rev == d.rev {
            return;
        }
        d.hl.checked_rev = d.rev;
        let name = match &d.path {
            Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            None => String::new(),
        };
        let head = d.slice(0, d.len().min(400));
        let lang = highlight::detect(&name, &head);
        if lang != d.hl.language {
            d.hl.set_language(lang);
        }
    }

    pub fn frame(&mut self, ctx: &Context) {
        self.sync_views();
        self.auto_language();
        let ppp_changed = self.metrics.as_ref().is_some_and(|m| m.ppp != ctx.pixels_per_point());
        if self.metrics.is_none() || self.rebuild_metrics || ppp_changed {
            self.rebuild_metrics = false;
            self.metrics = Some(Metrics::new(ctx, self.settings.font_size));
        }
        if self.style_dirty {
            self.style_dirty = false;
            let retro = self.settings.theme.retro();
            if retro != self.fonts_retro {
                self.fonts_retro = retro;
                crate::ui_chrome::setup_fonts(ctx, &self.settings.font, retro);
                self.rebuild_metrics = true;
            }
            self.apply_style(ctx);
        }
        self.handle_window_events(ctx);
        self.handle_shortcuts(ctx);
        self.draw_main(ctx);
        self.draw_dialogs(ctx);
        self.poll_find_job(ctx);
        self.poll_update();
        self.poll_spell_menu();
        self.poll_import();
        self.report_spell_load_failure();
        self.poll_print();
        self.run_pending(ctx);
        self.compare_tick();
        let focused_now = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        self.autosave_tick(Instant::now(), self.window_focused && !focused_now);
        self.window_focused = focused_now;
        if self.storage.is_some() {
            self.timers();
        }
        let title = {
            let d = self.cur_doc();
            let star = if d.is_modified() { "*" } else { "" };
            format!("{star}{} - {APP_NAME}", d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| d.title.clone()))
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        ctx.request_repaint_after(Duration::from_millis(1500));
    }

    fn handle_window_events(&mut self, ctx: &Context) {
        let forwarded: Vec<Vec<PathBuf>> = self.inbox.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for files in forwarded {
            for f in files {
                self.open_path(&f);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in dropped {
            if p.is_dir() {
                self.settings.workspace = Some(p.display().to_string());
                self.show_folder = true;
                self.folder_cache.clear();
            } else {
                self.open_path(&p);
            }
        }
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.close_confirmed {
            // Durchlauf nach der Speichern-Abfrage (`process_closing`): das Fenster schließt.
            self.install_on_close(ctx);
            return;
        }
        self.commit_table_edits(false);
        if self.settings.remember_session && self.storage.is_some() {
            // Alles Ungespeicherte wandert in die Sitzung und ist beim nächsten Start wieder da.
            if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
                self.settings.window = Some([r.width(), r.height()]);
            }
            self.save_session();
            self.install_on_close(ctx);
        } else if self.docs.values().any(|d| d.is_modified()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = self.docs.values().filter(|d| d.is_modified()).map(|d| d.id).collect();
            self.closing.sort();
            self.exit_after_close = true;
        } else {
            self.save_session();
            self.install_on_close(ctx);
        }
    }
}

/// Tastenkürzel ändern. `id` ist die Kennung eines Eintrags der Kürzeltabelle (`keymap::id`).
impl App {
    /// Legt `keys` auf den Eintrag `id`. Gehört die Kombination schon einem Eintrag, der an derselben
    /// Stelle ankäme (`Shortcut::competes_with`), bleibt alles, wie es war.
    pub fn assign_shortcut(&mut self, id: &str, keys: &str) -> Result<(), crate::keymap::AssignError> {
        use crate::keymap::AssignError;
        let table = crate::ui_chrome::shortcuts();
        let me = table.iter().find(|s| s.id() == id && !s.fixed).ok_or(AssignError::Fixed)?;
        let combo = crate::keymap::check(keys)?;
        let taken = table.iter().find(|o| !o.fixed && o.id() != id && me.competes_with(o) && crate::keymap::parse(&o.keys) == Some(combo));
        if let Some(o) = taken {
            return Err(AssignError::Conflict(o.id()));
        }
        self.store_shortcut(id, crate::keymap::text(combo));
        Ok(())
    }

    /// Wie `assign_shortcut`, nimmt die Kombination aber dem anderen Eintrag weg (der dann keins hat).
    pub fn force_assign_shortcut(&mut self, id: &str, keys: &str) {
        if let Err(crate::keymap::AssignError::Conflict(other)) = self.assign_shortcut(id, keys) {
            self.store_shortcut(&other, String::new());
            let _ = self.assign_shortcut(id, keys);
        }
    }

    /// Zurück zum Standard; belegt ihn inzwischen ein anderer Eintrag, kommt die Konfliktfrage.
    pub fn reset_shortcut(&mut self, id: &str) -> Result<(), crate::keymap::AssignError> {
        self.assign_shortcut(id, default_of(id))
    }

    pub fn reset_all_shortcuts(&mut self) {
        self.settings.keys.clear();
        crate::keymap::install(&self.settings.keys);
    }

    /// Merkt nur Abweichungen vom Standard und macht sie sofort wirksam.
    fn store_shortcut(&mut self, id: &str, keys: String) {
        if keys == default_of(id) {
            self.settings.keys.remove(id);
        } else {
            self.settings.keys.insert(id.to_string(), keys);
        }
        crate::keymap::install(&self.settings.keys);
    }
}

/// Standardkombination eines Eintrags: seine Kennung ohne „table:“.
fn default_of(id: &str) -> &str {
    id.strip_prefix("table:").unwrap_or(id)
}

/// Beispiel-Release 9.9.9 mit allen Dateien für Bildschirmfotos und Tests; der Plan zeigt auf
/// die laufende exe, installiert wird damit nie.
pub fn sample_update() -> (crate::update::Release, Result<crate::update::kind::Plan, crate::update::kind::Fallback>) {
    use crate::update::{asset_name, Asset, Platform, Release, SUMS_NAME};
    let version = "9.9.9";
    let asset = |name: String| Asset { url: format!("https://example.invalid/{name}"), name, size: 1 };
    let release = Release {
        version: version.into(),
        url: format!("{}/releases/tag/v{version}", crate::update::REPO_URL),
        notes: "- Neue Funktion\n- Fehler behoben".into(),
        assets: vec![asset(asset_name(version, Platform::WindowsSetup)), asset(SUMS_NAME.into())],
    };
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("quillpad.exe"));
    let kind = crate::update::kind::InstallKind::Installer { all_users: false };
    let plan = crate::update::kind::plan_for(&release, kind, exe);
    (release, plan)
}

pub fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Windows liefert kanonische Pfade mit der Vorsilbe \\?\ – die zeigen wir nicht an.
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.display().to_string();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}

pub fn open_external(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

/// HWND des Hauptfensters aus `raw_window_handle`; 0, wenn es keins gibt.
#[cfg(windows)]
fn win_hwnd(frame: &eframe::Frame) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if self.hwnd == 0 {
            self.hwnd = win_hwnd(frame);
        }
        #[cfg(not(windows))]
        let _ = frame;
        self.frame(ctx);
        // Bildschirmfoto erst, wenn die Druckvorschau fertig berechnet ist.
        let print_busy = matches!(&self.dialog, Some(Dialog::Print(p)) if p.busy());
        let Some(shot) = self.shot.as_mut() else { return };
        ctx.request_repaint();
        shot.frame += 1;
        if shot.frame >= 120 && !shot.sent && !print_busy {
            shot.sent = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [w, h] = image.size;
            let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
            let ok = image::save_buffer(&shot.path, &bytes, w as u32, h as u32, image::ExtendedColorType::Rgba8);
            if let Err(e) = &ok {
                eprintln!("Bild konnte nicht gespeichert werden: {e}");
            }
            std::process::exit(if ok.is_ok() { 0 } else { 1 });
        }
        if shot.frame > 900 {
            eprintln!("Kein Bild vom Fenster erhalten.");
            std::process::exit(2);
        }
    }

    /// Für automatische Bilder: Klicks, damit auch aufgeklappte Menüs geprüft werden können.
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        let Some(shot) = &self.shot else { return };
        for (i, p) in self.test_clicks.iter().enumerate() {
            let at = 30 + 20 * i as u32;
            let button = |pressed| egui::Event::PointerButton {
                pos: *p,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            if shot.frame == at {
                raw.events.push(egui::Event::PointerMoved(*p));
            } else if shot.frame == at + 2 {
                raw.events.push(button(true));
            } else if shot.frame == at + 4 {
                raw.events.push(button(false));
            }
        }
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {}
}
