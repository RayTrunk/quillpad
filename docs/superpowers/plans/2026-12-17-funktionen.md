# Neue Funktionen (Dezember 2026) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Quillpad bekommt acht Funktionen: geschlossenen Tab wieder öffnen, Kodieren/Dekodieren, JSON/XML formatieren, automatisch speichern, Tastenkürzel anpassen, Markdown-Vorschau, Dateivergleich und Rechtschreibprüfung.

**Architecture:** Jede Funktion hat einen eigenen, fensterlos testbaren Kern in einem neuen Modul direkt unter `src/` (`codec.rs`, `format.rs`, `keymap.rs`, `diff.rs`, `spell.rs`, `ui_preview.rs`). Angebunden wird über neue `Action`-Varianten in `App::run`. Textänderungen laufen über einen neuen Befehl `Cmd::ReplaceRange` und damit über `Ed::change`, also genau ein Rückgängig-Schritt. Vergleich und Rechtschreibung zeichnen über eine neue Struktur `editor::Decor`, die `editor::show` als Parameter bekommt. Die Farben kommen aus neuen Feldern in `Palette` (`theme::palette`).

**Tech Stack:** Rust 2021, eframe/egui 0.31.1, ropey, syntect/two-face, serde_json (bereits vorhanden), neu: `base64` 0.22, `percent-encoding` 2.3, `quick-xml` 0.42, `similar` 3, `egui_commonmark` 0.20 + `egui_extras` 0.31, `spellbook` 0.4, `zip` 4.

**Spec:** `docs/superpowers/specs/2026-12-17-funktionen-design.md`

## Global Constraints

- Alle Texte dreisprachig. Neue Schlüssel stehen in einer neuen Bereichsdatei `locales/{de,en,fr}/features.toml` (wird in Task 1 angelegt und in `i18n.rs` eingetragen). Der Test `all_languages_parse_and_have_the_same_keys_and_placeholders` muss grün bleiben.
- Neue Module liegen direkt in `src/` (nicht in Unterordnern), weil `every_key_used_in_the_code_exists` nur `src/*.rs` durchsucht.
- „Nichts von Notepad++ oder Modern CSV übernehmen (Namen, Werte, Layout).“ Die neuen frei gewählten Kürzel sind **Strg+Umschalt+D** (Vergleichen mit …) und **Strg+Umschalt+M** (Markdown-Vorschau). Beide sind in Quillpad frei und laut `Parameters.cpp` von Notepad++ nicht vorbelegt. Strg+Umschalt+T, F8 und Umschalt+F8 schreibt die Spezifikation vor.
- „Jede Textänderung ist genau ein Rückgängig-Schritt; schreibgeschützte Dokumente werden nicht verändert (Meldung wie bisher).“ Die Meldung ist der vorhandene Text `find.read_only` in einem `Dialog::Message`.
- „Läuft unter Windows und Linux; neue Crates nur mit GPLv3-verträglicher Lizenz.“ Lizenzen: base64 MIT/Apache-2.0, percent-encoding MIT/Apache-2.0, quick-xml MIT, similar Apache-2.0, egui_commonmark MIT/Apache-2.0, egui_extras MIT/Apache-2.0, spellbook MPL-2.0, zip MIT.
- „Funktioniert in allen Farbschemata, Farben kommen aus `theme.rs`.“ Das betrifft alle 11 `ThemeId`, also auch GlassLight/GlassDark und Win98.
- `cargo clippy --all-targets` ohne neue Warnungen. Vor Task 1 einmal `cargo clippy --all-targets 2>&1 | grep -c "^warning"` ausführen und die Zahl notieren (erwartet 12 plus die Summenzeile). Nach jeder Task darf die Zahl nicht steigen.
- Bauen und testen mit `cargo test` / `cargo clippy --all-targets`. Ist `target/debug/quillpad.exe` gesperrt (laufende Instanz), stellt man den Befehlen `CARGO_TARGET_DIR=target/glas` voran.
- Die Arbeit läuft auf dem aktuellen Branch `csv-kontextmenue`, nicht auf `main`. Jede Commit-Nachricht ist deutsch, im Stil „Bereich: Was“, und endet mit der Zeile `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Keine Netzwerkzugriffe durch die neuen Funktionen (Markdown-Bilder, Wörterbücher).
- `doc.large` ist der Schalter für „große Datei“: keine Rechtschreibprüfung, keine Markdown-Vorschau. Beim Vergleich gilt eine Rechenfrist von 2 s.

## Review Focus

1. **Umlaute und Zeichen außerhalb von ASCII vor einer Fehlerstelle** (JSON/XML/Prozent-Kodierung): Zeile, Spalte und Schreibmarke müssen in *Zeichen* stimmen, nicht in Bytes. Test: `json_error_position_counts_chars_not_bytes` (Task 3) und `bad_percent_reports_char_position` (Task 2).
2. **Schreibgeschütztes Dokument und Tabellenansicht** bei Formatieren, Kodieren und Rechtschreib-Ersetzen: Der Text bleibt, es erscheint die Meldung. Tests: `transform_on_read_only_doc_shows_message_and_keeps_text` (Task 2) und `spell_replace_respects_read_only` (Task 10).
3. **Ein Dokument wird geschlossen, während Vergleich oder Vorschau es zeigen:** kein Absturz. Der Vergleich endet, die Vorschau zeigt den nächsten Tab. Tests: `closing_a_compared_doc_ends_the_compare` (Task 7) und `preview_follows_active_doc_and_survives_close` (Task 6).
4. **Ein angepasstes Kürzel nimmt einem anderen Befehl seine Taste weg:** „Zurücksetzen“ muss den Befehl wieder erreichbar machen, notfalls über die Konfliktfrage. Reservierte Kombinationen und Tasten ohne Strg/Alt werden abgelehnt. Tests: `reset_after_replace_makes_command_reachable_again` und `reserved_and_bare_keys_are_refused` (Task 5).
5. **Große Dateien:** Rechtschreibprüfung und Vorschau bleiben aus. Der Vergleich rechnet im Hintergrund mit Frist und blockiert die Eingabe nicht. Tests: `large_docs_are_not_spell_checked` (Task 9), `diff_respects_deadline` (Task 7) und `preview_refuses_large_docs` (Task 6).

---

## Dateistruktur

| Datei | Aufgabe |
|---|---|
| `src/codec.rs` (neu) | Base64/URL/HTML kodieren und dekodieren, reine Funktionen |
| `src/format.rs` (neu) | JSON/XML schön/kompakt mit Fehlerposition, reine Funktionen |
| `src/keymap.rs` (neu) | Tastenkombination parsen/anzeigen, Abweichungen (thread-lokal), Zustand des Kürzelfensters |
| `src/diff.rs` (neu) | Zeilenvergleich, Abschnitte, Zeilenzuordnung fürs Scrollen, Wortunterschiede, Zustand `Compare` |
| `src/ui_preview.rs` (neu) | Markdown-Vorschau (rechte Hälfte), Cache und Scrollanteil |
| `src/spell.rs` (neu) | Wörterbücher laden/importieren, Wortzerlegung, Prüfen mit Zeilencache, Wortliste |
| `assets/dictionaries/{de-DE,en-US,fr-FR}/` (neu) | .aff/.dic, Lizenztext, `SOURCE.md` mit Herkunft |
| `locales/{de,en,fr}/features.toml` (neu) | alle neuen Texte |
| `src/app.rs` | Actions, Felder, `transform_selection`, Wieder-Öffnen, Autospeichern, Testzustände |
| `src/commands.rs` | `Cmd::ReplaceRange` |
| `src/editor.rs` | `Decor`, `EditorOut::lines`, Wellenlinien, `indent_unit`, Reihen↔Zeilen |
| `src/highlight.rs` | `Span::prose` (Kommentar/Zeichenkette) |
| `src/theme.rs` | Diff- und Rechtschreibfarben in `Palette`, Kontrasttests |
| `src/ui_chrome.rs` | Kürzeltabelle, Menüs, Kontextmenü, Statusleiste, Zeichnen von Vergleich/Vorschau |
| `src/ui_panels.rs` | Kürzelfenster, Einstellungen (Autospeichern), Vergleichsauswahl, Info |
| `src/settings.rs` | `autosave`, `keys`, Sitzungsfelder für Rechtschreibung |
| `src/doc.rs` | `spell`, `spell_lang`, Autospeicher-Sperre |
| `src/tests.rs` | Durchläufe mit `Rig` |

---

### Task 1: Geschlossenen Tab wieder öffnen (Funktion 2)

**Files:**
- Create: `locales/de/features.toml`, `locales/en/features.toml`, `locales/fr/features.toml`
- Modify: `src/i18n.rs:72-89` (Makro `areas!` und `sources`: sechste Datei `features.toml`, Rückgabetyp `[&'static str; 6]`)
- Modify: `src/app.rs` (`ClosedTab`, `CLOSED_MAX`, Feld `closed`, `Action::ReopenClosed`, `close_view`, `reopen_closed`)
- Modify: `src/ui_chrome.rs` (`shortcuts()`, Menü Datei)
- Test: `src/tests.rs`

**Interfaces:**
- Produces: Bereichsdatei `features.toml`, die alle späteren Tasks ergänzen.
- Produces: `pub struct ClosedTab { pub path: PathBuf, pub anchor: usize, pub head: usize, pub top_row: f64 }`, `pub const CLOSED_MAX: usize = 20;`, `App.closed: Vec<ClosedTab>` (ältester vorne, neuester hinten), `Action::ReopenClosed`, `fn reopen_closed(&mut self)`.

- [ ] **Step 1: Texte anlegen.** In jede `features.toml` kommt ein Kopfkommentar `# Neue Funktionen Dezember 2026 (Tab wieder öffnen, Formatieren, Kodieren, …)` und:

```toml
# de
[reopen]
menu = "Geschlossenen Tab wieder öffnen"
missing = "Die Datei gibt es nicht mehr:\n{path}"
# en
[reopen]
menu = "Reopen closed tab"
missing = "The file no longer exists:\n{path}"
# fr
[reopen]
menu = "Rouvrir l’onglet fermé"
missing = "Le fichier n’existe plus :\n{path}"
```

In `i18n.rs` die Datei als sechsten Eintrag in `areas!` aufnehmen.

- [ ] **Step 2: Fehlschlagende Tests schreiben** (`src/tests.rs`):

```rust
#[test]
fn reopen_closed_tab_restores_file_and_caret() {
    let dir = temp_dir("reopen");
    let f = dir.join("a.txt");
    std::fs::write(&f, "eins\nzwei\ndrei").unwrap();
    let mut r = Rig::new();
    r.app.open_path(&f);
    r.frames(2);
    r.app.select_range(7, 7);
    r.act(Action::Close);
    assert!(r.app.docs.values().all(|d| d.path.is_none()));
    r.key(Key::T, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(r.app.cur_doc().path.as_deref().and_then(|p| p.file_name()).unwrap(), "a.txt");
    assert_eq!(r.head(), 7);
    assert!(r.app.closed.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reopen_missing_file_shows_message_and_drops_entry() {
    // a.txt öffnen, schließen, Datei löschen, ReopenClosed:
    // Dialog::Message, dessen text "Die Datei gibt es nicht mehr" enthält; r.app.closed.is_empty().
}

#[test]
fn reopen_only_activates_an_already_open_file() {
    // a.txt öffnen, schließen, a.txt wieder öffnen (open_path), b.txt öffnen, ReopenClosed:
    // aktives Dokument ist a.txt; genau ein Dokument mit Pfad a.txt; panes[0].tabs.len() == 2.
}

#[test]
fn reopen_list_keeps_twenty_and_skips_untitled() {
    // 22 Dateien f0.txt … f21.txt nacheinander öffnen und schließen; danach closed.len() == 20,
    // closed[0] ist f2.txt, closed[19] ist f21.txt. Ein unbenanntes Dokument mit Text "x" schließen
    // (confirm_close_answer(id, Some(false))): closed.len() bleibt 20.
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test reopen_`. Expected: FAIL (Kompilierfehler: `closed`/`ReopenClosed` fehlen).

- [ ] **Step 4: Umsetzen.**
  - `close_view`: Den entfernten `View` behalten (`let v = self.panes[pane].tabs.remove(idx);`). Wenn die letzte Ansicht des Dokuments verschwindet und `d.path` gesetzt ist, vor `self.docs.remove` `ClosedTab { path, anchor: v.sels.main().anchor, head: v.sels.main().head, top_row: v.top_row }` anhängen. Vorher Einträge mit demselben Pfad entfernen und vorne auf `CLOSED_MAX` kürzen.
  - `reopen_closed`: letzten Eintrag mit `pop` holen. Gibt es den Pfad nicht mehr, `message(&t!("reopen.menu"), t!("reopen.missing", path = …))` zeigen und fertig (der Eintrag ist damit verbraucht). Ist schon ein Dokument mit diesem Pfad offen, nur `activate_doc`. Sonst `open_path`, dann `sels = SelSet::range(anchor.min(n), head.min(n))`, `top_row` setzen, `want_reveal = true`.
  - Die Liste gehört nur zur laufenden Sitzung und wird nicht gespeichert.
  - `shortcuts()`: `sc!("Ctrl+Shift+T", "reopen.menu", true, true, false, T, false, A::ReopenClosed)`.
  - Menü Datei direkt unter „Zuletzt geöffnet“: `mi_en(ui, p, &t!("reopen.menu"), "Ctrl+Shift+T", !closed_empty, Action::ReopenClosed)`.

- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: alles PASS, keine neue Warnung.

- [ ] **Step 6: Commit**

```bash
git add locales src/i18n.rs src/app.rs src/ui_chrome.rs src/tests.rs
git commit -m "Tabs: geschlossenen Tab wieder öffnen (Strg+Umschalt+T)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Kodieren/Dekodieren (Funktion 6)

**Files:**
- Create: `src/codec.rs` (mit Modultests)
- Modify: `Cargo.toml` (`base64 = "0.22"`, `percent-encoding = "2.3"`; beide liegen schon in Cargo.lock), `src/main.rs` (`mod codec;`)
- Modify: `src/commands.rs` (`Cmd::ReplaceRange`), `src/editor.rs` (`pub fn indent_unit`), `src/app.rs` (`TransformError`, `transform_selection`, `Action::Codec`), `src/ui_chrome.rs` (Menü Werkzeuge)
- Modify: `locales/*/features.toml`
- Test: `src/codec.rs`, `src/tests.rs`

**Interfaces:**
- Produces: `pub enum Codec { Base64Encode, Base64Decode, UrlEncode, UrlDecode, HtmlEncode, HtmlDecode }` (Clone, Copy, Debug, PartialEq, Eq). Dazu `pub enum CodecError { NotBase64, NotUtf8, BadPercent(usize) }` (Zeichenindex) und `pub fn apply(c: Codec, input: &str) -> Result<String, CodecError>`.
- Produces: `Cmd::ReplaceRange { start: usize, end: usize, text: String }`. Die Umsetzung in `Ed::run` ist `self.map_range(start, end, |_| text)`: Bei einer Auswahl bleibt das Ergebnis ausgewählt, sonst bleibt die Schreibmarke. Ein Ergebnis gleich dem alten Text ergibt keinen Rückgängig-Schritt.
- Produces: `pub fn indent_unit(o: &EdOpts) -> String` in `editor.rs` (Leerzeichen × `tab_size` oder `"\t"`). `Ed::indent_unit` ruft es auf.
- Produces in `app.rs`: `pub struct TransformError { pub message: String, pub at: Option<usize> }`, wobei `at` ein Zeichenindex in der Eingabe ist. Dazu `pub fn transform_selection(&mut self, title: &str, f: impl FnOnce(&str) -> Result<String, TransformError>)`:
  - In der Tabellenansicht passiert nichts.
  - Bei `read_only` erscheint `message(title, t!("find.read_only"))`.
  - Der Bereich ist die nicht leere Hauptauswahl (weitere Auswahlen werden ignoriert, siehe Festlegung 1), sonst `0..len`.
  - `Ok(t)` läuft über `apply_cmd(Cmd::ReplaceRange{…})`.
  - `Err(e)` zeigt `message(title, e.message)`. Ist `at` gesetzt, steht die Schreibmarke danach auf `start + at` mit `want_reveal`/`want_focus`, und der Text bleibt.
- Produces: `Action::Codec(crate::codec::Codec)`.

> **Festlegung des Planers 1:** Bei mehreren Auswahlen wirken Formatieren und Kodieren nur auf die Hauptauswahl. Begründung: Die Spezifikation spricht von „der Auswahl“, und Fehlerposition und Rückgängig bleiben so eindeutig.
> **Festlegung des Planers 2:** Base64-Dekodieren ignoriert Leerraum und nimmt das Standard- und das URL-sichere Alphabet, jeweils mit oder ohne `=`. Kodiert wird Standard mit `=` und ohne Zeilenumbrüche. URL-Kodieren lässt nur `A–Z a–z 0–9 - . _ ~` stehen. URL-Dekodieren lässt `+` unverändert. HTML-Dekodieren kennt `amp lt gt quot apos nbsp` sowie `&#NNN;` und `&#xHH;`. Unbekannte oder ungültige Entities bleiben stehen und sind kein Fehler. Begründung: verlustfrei und vorhersehbar, ohne eine große Entity-Tabelle.

- [ ] **Step 1: Texte** in `features.toml`:

```toml
# de
[codec]
menu = "Kodieren"
base64_encode = "Base64 kodieren"
base64_decode = "Base64 dekodieren"
url_encode = "URL kodieren (Prozent)"
url_decode = "URL dekodieren"
html_encode = "HTML-Entities kodieren"
html_decode = "HTML-Entities dekodieren"
not_base64 = "Der Text ist kein gültiges Base64. Er bleibt unverändert."
not_utf8 = "Das Ergebnis ist kein gültiger UTF-8-Text. Der Text bleibt unverändert."
bad_percent = "Ungültige Prozent-Kodierung bei Zeichen {pos}. Der Text bleibt unverändert."
# en
[codec]
menu = "Encode/decode"
base64_encode = "Base64 encode"
base64_decode = "Base64 decode"
url_encode = "URL encode (percent)"
url_decode = "URL decode"
html_encode = "Encode HTML entities"
html_decode = "Decode HTML entities"
not_base64 = "The text is not valid Base64. It is left unchanged."
not_utf8 = "The result is not valid UTF-8 text. The text is left unchanged."
bad_percent = "Invalid percent encoding at character {pos}. The text is left unchanged."
# fr
[codec]
menu = "Encoder/décoder"
base64_encode = "Encoder en Base64"
base64_decode = "Décoder le Base64"
url_encode = "Encoder l’URL (pourcentage)"
url_decode = "Décoder l’URL"
html_encode = "Encoder les entités HTML"
html_decode = "Décoder les entités HTML"
not_base64 = "Le texte n’est pas du Base64 valide. Il reste inchangé."
not_utf8 = "Le résultat n’est pas un texte UTF-8 valide. Le texte reste inchangé."
bad_percent = "Encodage pourcentage invalide au caractère {pos}. Le texte reste inchangé."
```

- [ ] **Step 2: Fehlschlagende Modultests** in `src/codec.rs`:

```rust
#[test]
fn base64_roundtrip_and_errors() {
    assert_eq!(apply(Codec::Base64Encode, "Grüße").unwrap(), "R3LDvMOfZQ==");
    assert_eq!(apply(Codec::Base64Decode, "R3LDvMOfZQ==").unwrap(), "Grüße");
    assert_eq!(apply(Codec::Base64Decode, "R3LDvMOf\nZQ").unwrap(), "Grüße");
    assert_eq!(apply(Codec::Base64Decode, "@@@"), Err(CodecError::NotBase64));
    assert_eq!(apply(Codec::Base64Decode, "/w=="), Err(CodecError::NotUtf8));
}
#[test]
fn url_roundtrip_and_errors() {
    assert_eq!(apply(Codec::UrlEncode, "a b&c=ü/~").unwrap(), "a%20b%26c%3D%C3%BC%2F~");
    assert_eq!(apply(Codec::UrlDecode, "a%20b%26c%3D%C3%BC%2F~").unwrap(), "a b&c=ü/~");
    assert_eq!(apply(Codec::UrlDecode, "a+b").unwrap(), "a+b");
    assert_eq!(apply(Codec::UrlDecode, "%FF"), Err(CodecError::NotUtf8));
}
#[test]
fn bad_percent_reports_char_position() {
    assert_eq!(apply(Codec::UrlDecode, "äö%zz"), Err(CodecError::BadPercent(2)));
    assert_eq!(apply(Codec::UrlDecode, "ab%4"), Err(CodecError::BadPercent(2)));
}
#[test]
fn html_entities() {
    assert_eq!(apply(Codec::HtmlEncode, "<a href=\"x\">Tom & 'Jerry'</a>").unwrap(),
        "&lt;a href=&quot;x&quot;&gt;Tom &amp; &#39;Jerry&#39;&lt;/a&gt;");
    assert_eq!(apply(Codec::HtmlDecode, "&lt;p&gt;&#228;&#xE4;&amp;nbsp;&unknown;&#xD800;").unwrap(),
        "<p>ää&nbsp;&unknown;&#xD800;");
}
```

Dazu in `src/tests.rs`:

```rust
#[test]
fn codec_on_selection_is_one_undo_step() {
    let mut r = Rig::new();
    r.set_text("x Grüße y");
    r.app.select_range(2, 7);
    r.act(Action::Codec(crate::codec::Codec::Base64Encode));
    assert_eq!(r.text(), "x R3LDvMOfZQ== y");
    let s = r.app.cur_view().sels.main();
    assert_eq!((s.start(), s.end()), (2, 14), "Ergebnis bleibt ausgewählt");
    r.key(Key::Z, Modifiers::CTRL);
    assert_eq!(r.text(), "x Grüße y");
}
#[test]
fn codec_without_selection_takes_whole_doc_and_errors_keep_text() {
    // set_text("a%zz"), Schreibmarke 0, Action::Codec(UrlDecode): Text unverändert, Dialog::Message
    // mit "Zeichen 2", Schreibmarke == 1. Dialog schließen (r.app.dialog = None).
    // set_text("a%20b"), Codec(UrlDecode) → "a b".
}
#[test]
fn transform_on_read_only_doc_shows_message_and_keeps_text() {
    // set_text("Grüße"); Action::ToggleReadOnly; Codec(Base64Encode):
    // Text "Grüße", Dialog::Message mit text == "Das Dokument ist schreibgeschützt.".
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test codec`. Expected: FAIL (Modul fehlt).

- [ ] **Step 4: Umsetzen.** `codec.rs` mit `base64::engine::general_purpose::{STANDARD, URL_SAFE, STANDARD_NO_PAD, URL_SAFE_NO_PAD}` (in dieser Reihenfolge versuchen) und `percent_encoding::utf8_percent_encode` mit dem `AsciiSet` `NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~')`. Vor dem Dekodieren eine eigene Prüfung: Auf jedes `%` folgen zwei Hex-Ziffern, sonst `BadPercent(Zeichenindex des %)`. Danach `percent_decode_str(..).decode_utf8()`, ein Fehler dort ergibt `NotUtf8`. Die Fehlermeldungen in `App` bilden: `BadPercent(i)` wird zu `TransformError { message: t!("codec.bad_percent", pos = i + 1), at: Some(i) }`.
  Menü Werkzeuge: Untermenü `t!("codec.menu")` mit den sechs Einträgen in obiger Reihenfolge und einem Trenner nach jedem Paar. Es ist grau, solange `cur_table` gilt.

- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS, keine neue Warnung.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock src/codec.rs src/main.rs src/commands.rs src/editor.rs src/app.rs src/ui_chrome.rs locales src/tests.rs
git commit -m "Werkzeuge: Base64, URL und HTML-Entities kodieren/dekodieren" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: JSON/XML formatieren und prüfen (Funktion 3)

**Files:**
- Create: `src/format.rs` (mit Modultests)
- Modify: `Cargo.toml` (`quick-xml = "0.42"`, steht schon als indirekte Abhängigkeit in Cargo.lock), `src/main.rs`, `src/app.rs` (`Action::Format`), `src/ui_chrome.rs` (Menü), `locales/*/features.toml`
- Test: `src/format.rs`, `src/tests.rs`

**Interfaces:**
- Consumes: `App::transform_selection`, `TransformError`, `editor::indent_unit` (Task 2).
- Produces: `pub enum FormatKind { JsonPretty, JsonCompact, XmlPretty, XmlCompact }` (Clone, Copy, Debug, PartialEq, Eq). Dazu `pub struct FormatError { pub line: usize, pub col: usize, pub offset: usize, pub detail: String }`, wobei `line`/`col` bei 1 beginnen, `col` und `offset` in Zeichen zählen und `offset` ein Index in der Eingabe ist.
- Produces: `pub fn json_pretty(input: &str, unit: &str) -> Result<String, FormatError>`, `pub fn json_compact(input: &str) -> Result<String, FormatError>`, `pub fn xml_pretty(input: &str, unit: &str) -> Result<String, FormatError>`, `pub fn xml_compact(input: &str) -> Result<String, FormatError>`, `pub fn indent_following_lines(s: &str, base: &str) -> String`.
- Produces: `Action::Format(crate::format::FormatKind)`.

> **Festlegung des Planers 3:** Geprüft wird JSON mit `serde_json::from_str::<serde::de::IgnoredAny>`, das liefert Zeile, Spalte und Text. Formatiert wird mit einem eigenen kleinen Token-Durchlauf, der Zeichenketten und Zahlen *wörtlich* aus der Eingabe kopiert und nur Leerraum außerhalb von Zeichenketten neu setzt. Die Features `preserve_order`/`arbitrary_precision` werden **nicht** eingeschaltet. Begründung: Die Ziele der Spezifikation (Schlüsselreihenfolge bleibt, Zahlen bleiben textgleich) werden so vollständig erfüllt. Zusätzlich bleiben Escapes wie `\u00e9` und doppelte Schlüssel erhalten, die ein Umweg über `serde_json::Value` verändern würde. Und das globale Verhalten von serde_json (Einstellungen, Update-Abfrage über ureq) bleibt unberührt.
> **Festlegung des Planers 4:** Die Fehlertexte von serde_json und quick-xml bleiben englisch. Die Meldung drumherum ist übersetzt.
> **Festlegung des Planers 5:** Beginnt eine Auswahl nach reinem Leerraum am Zeilenanfang, bekommt jede weitere Ergebniszeile diesen Leerraum vorangestellt (`indent_following_lines`). Ein Ganzdokument endet genau dann mit `\n`, wenn die Eingabe so endet.

Regeln für `xml_pretty`:
1. Text nur aus Leerraum zwischen Markup fällt weg. Jedes Kind steht auf eigener Zeile mit Einrückung Tiefe × `unit`.
2. Ein Element, dessen *direkter* Inhalt nicht leeren Text oder eine Entity-Referenz (`Event::Text`/`Event::GeneralRef`) enthält, wird wörtlich aus der Quelle übernommen, vom Start- bis zum Endtag, auf einer Zeile (gemischter Inhalt, Leerraum ist dort bedeutsam).
3. Tags werden wörtlich übernommen, also mit Attributen, `<a/>` bleibt `<a/>`. Kommentare, CDATA, Verarbeitungsanweisungen, XML-Deklaration und DOCTYPE stehen wörtlich auf eigener Zeile.
4. `xml_compact` wendet nur Regel 1 ohne Zeilenumbrüche an, der Rest ist wörtlich.
5. Fehler: Fehler von quick-xml mit `reader.error_position()` (Byte) werden in Zeile/Spalte/Zeichen umgerechnet. Bleiben am Ende offene Elemente, gibt es einen eigenen Fehler mit `detail = "element <name> is never closed"` an der Position des offenen Starttags. Die Byte-Spannen der Ereignisse kommen aus `reader.buffer_position()` vor und nach `read_event()`.

- [ ] **Step 1: Texte:**

```toml
# de
[format]
menu = "Formatieren"
json_pretty = "JSON schön einrücken"
json_compact = "JSON kompakt"
xml_pretty = "XML schön einrücken"
xml_compact = "XML kompakt"
invalid_json = "Kein gültiges JSON (Zeile {line}, Spalte {col}):\n{error}"
invalid_xml = "Kein gültiges XML (Zeile {line}, Spalte {col}):\n{error}"
# en
[format]
menu = "Format"
json_pretty = "Pretty-print JSON"
json_compact = "Compact JSON"
xml_pretty = "Pretty-print XML"
xml_compact = "Compact XML"
invalid_json = "Not valid JSON (line {line}, column {col}):\n{error}"
invalid_xml = "Not valid XML (line {line}, column {col}):\n{error}"
# fr
[format]
menu = "Mettre en forme"
json_pretty = "Indenter le JSON"
json_compact = "JSON compact"
xml_pretty = "Indenter le XML"
xml_compact = "XML compact"
invalid_json = "JSON non valide (ligne {line}, colonne {col}) :\n{error}"
invalid_xml = "XML non valide (ligne {line}, colonne {col}) :\n{error}"
```

- [ ] **Step 2: Fehlschlagende Modultests** (`src/format.rs`):

```rust
const JSON: &str = r#"{"b":1,"a":[true,null,1.50e3,{}],"s":"\u00e9","e":[]}"#;
const PRETTY: &str = "{\n  \"b\": 1,\n  \"a\": [\n    true,\n    null,\n    1.50e3,\n    {}\n  ],\n  \"s\": \"\\u00e9\",\n  \"e\": []\n}";
#[test]
fn json_pretty_keeps_order_numbers_and_escapes() {
    assert_eq!(json_pretty(JSON, "  ").unwrap(), PRETTY);
    assert_eq!(json_pretty(JSON, "\t").unwrap(), PRETTY.replace("  ", "\t"));
    assert_eq!(json_compact(PRETTY).unwrap(), JSON);
    assert_eq!(json_pretty("{\"x\": \"a , b { c\"}", "  ").unwrap(), "{\n  \"x\": \"a , b { c\"\n}");
}
#[test]
fn json_error_has_line_and_column() {
    let e = json_pretty("{\n  \"a\": 1,\n  \"b\": x\n}", "  ").unwrap_err();
    assert_eq!((e.line, e.col), (3, 8));
    assert_eq!(e.offset, 19);
}
#[test]
fn json_error_position_counts_chars_not_bytes() {
    let e = json_compact("{\"ä\": ü}").unwrap_err();
    assert_eq!((e.line, e.col, e.offset), (1, 7, 6));
}
const XML: &str = r#"<?xml version="1.0"?><!-- Kopf --><r a="1"><x/><y>Text &amp; <b>fett</b></y><![CDATA[<roh>]]><?pi data?></r>"#;
#[test]
fn xml_pretty_and_compact() {
    let want = "<?xml version=\"1.0\"?>\n<!-- Kopf -->\n<r a=\"1\">\n  <x/>\n  <y>Text &amp; <b>fett</b></y>\n  <![CDATA[<roh>]]>\n  <?pi data?>\n</r>";
    assert_eq!(xml_pretty(XML, "  ").unwrap(), want);
    assert_eq!(xml_compact(want).unwrap(), XML);
}
#[test]
fn xml_errors_point_at_the_problem() {
    let e = xml_pretty("<r>\n  <a>\n</r>", "  ").unwrap_err();
    assert_eq!(e.line, 3);
    let e = xml_pretty("<r>\n  <a></a>", "  ").unwrap_err();
    assert_eq!((e.line, e.col), (1, 1), "offenes <r>");
}
#[test]
fn following_lines_get_the_base_indent() {
    assert_eq!(indent_following_lines("{\n  \"a\": 1\n}", "    "), "{\n      \"a\": 1\n    }");
}
```

Falls serde_json die Spalte bei `x` anders meldet als 8 (Spalte des störenden Zeichens), wird *nicht* der Test angepasst. Stattdessen wird die Umrechnung korrigiert: Die Schreibmarke soll vor dem störenden Zeichen stehen.

Dazu in `src/tests.rs`:

```rust
#[test]
fn format_json_selection_uses_editor_indent_and_one_undo_step() {
    // settings.ed.use_spaces = true, tab_size = 2; set_text("x = {\"a\":[1,2]}");
    // select_range(4, 15); Action::Format(JsonPretty) → "x = {\n  \"a\": [\n    1,\n    2\n  ]\n}";
    // Strg+Z → Ausgangstext.
}
#[test]
fn format_invalid_json_moves_caret_and_keeps_text() {
    // set_text("{\n  \"a\": 1,\n  \"b\": x\n}"); Format(JsonPretty): Text unverändert, Dialog::Message mit
    // "Zeile 3, Spalte 8"; Schreibmarke == 19.
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test format`. Expected: FAIL.

- [ ] **Step 4: Umsetzen.** Für JSON prüft zuerst serde_json die Gültigkeit. Danach läuft ein Token-Durchlauf über die `char_indices`: Zeichenketten samt Escapes und Atome (Zahl, `true`, `false`, `null`) werden wörtlich kopiert, `{ [ } ] , :` setzen die Zeilenumbrüche. Leere Container ergeben `{}` und `[]`. In `pretty` folgt auf `:` ein Leerzeichen. Die Umrechnung von Zeile/Spalte (serde zählt Bytes in der Zeile) auf Zeichen ist eine gemeinsame Hilfsfunktion `fn pos_from_line_byte(input: &str, line: usize, byte_col: usize) -> (usize /*col*/, usize /*offset*/)`. Sie dient auch für XML (`fn pos_from_byte(input, byte) -> (line, col, offset)`).
  `App`: `Action::Format(k)` ruft `transform_selection(&t!(…menu label…), |s| …)` auf. `unit` kommt aus `editor::indent_unit(&self.settings.ed)`, `base` ist der Leerraum vor dem Auswahlbeginn, sofern davor in der Zeile nur Leerraum steht. Aus dem Fehler wird `TransformError { message: t!("format.invalid_json", line, col, error = detail), at: Some(offset) }`.
  Menü Werkzeuge: Untermenü `t!("format.menu")` mit den vier Einträgen, grau in der Tabelle.

- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS.

- [ ] **Step 6: Commit** (`git commit -m "Werkzeuge: JSON und XML formatieren und prüfen" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"`)

---

### Task 4: Automatisch speichern (Funktion 7)

**Files:**
- Modify: `src/settings.rs` (`AutoSave`, Feld `autosave`), `src/doc.rs` (Feld `autosave_skip_rev: Option<u64>`), `src/app.rs` (`AUTOSAVE_PAUSE`, `window_focused`, `autosave_tick`, Aufruf in `frame`), `src/ui_panels.rs` (Einstellungen), `locales/*/features.toml`
- Test: `src/settings.rs`, `src/tests.rs`

**Interfaces:**
- Produces: `#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum AutoSave { #[default] Off, AfterPause, OnFocusLoss }`, `Settings.autosave: AutoSave`.
- Produces: `pub const AUTOSAVE_PAUSE: Duration = Duration::from_secs(2);`, `pub fn autosave_tick(&mut self, now: Instant, focus_lost: bool)`. Der Aufruf in `frame()` läuft unabhängig von `storage`, also auch in Tests: `focus_lost` ist `self.window_focused && !jetzt`, mit `jetzt = ctx.input(|i| i.viewport().focused).unwrap_or(true)`.

Regeln für `autosave_tick`: Infrage kommen Dokumente mit `is_modified()`, `path.is_some()`, `!read_only`, `!monitor` und `autosave_skip_rev != Some(rev)`.
- `AfterPause` speichert, wenn `now - last_edit >= AUTOSAVE_PAUSE`. `OnFocusLoss` speichert nur bei `focus_lost`. `Off` speichert nie.
- Gespeichert wird ohne Dialog. Liefert `fileio::encode` `lossy == true`, wird nicht gespeichert und `autosave_skip_rev = Some(rev)` gesetzt. Beim normalen Speichern fragt dann der vorhandene `LossySave`-Dialog.
- Weicht `mtime(path)` von `disk_mtime` ab oder fehlt die Datei, wird nicht gespeichert, und es gilt `autosave_skip_rev = Some(rev)`. Die Dateiüberwachung (`check_disk_changes`) meldet sich wie bisher.
- Schlägt `write_atomic` fehl, gilt still `autosave_skip_rev = Some(rev)`.
- Bei Erfolg: `disk_mtime = mtime(path)` und `mark_saved()`. Rückgängig bleibt unangetastet. Kein `add_recent`, keine Spracherkennung.

- [ ] **Step 1: Texte:**

```toml
# de
[autosave]
label = "Automatisch speichern:"
off = "Aus"
pause = "Nach einer Tipp-Pause (2 s)"
focus = "Beim Wechsel in ein anderes Fenster"
# en
[autosave]
label = "Save automatically:"
off = "Off"
pause = "After a typing pause (2 s)"
focus = "When switching to another window"
# fr
[autosave]
label = "Enregistrer automatiquement :"
off = "Désactivé"
pause = "Après une pause de frappe (2 s)"
focus = "En passant à une autre fenêtre"
```

- [ ] **Step 2: Fehlschlagende Tests.** In `settings.rs`: `Settings::default().autosave == AutoSave::Off`. `serde_json::from_str::<Settings>(r#"{"autosave":"after_pause"}"#)` ergibt `AfterPause`, und alte Einstellungen ohne das Feld ergeben `Off`. In `src/tests.rs`:

```rust
#[test]
fn autosave_after_pause_writes_file_and_keeps_undo() {
    let dir = temp_dir("autosave");
    let f = dir.join("a.txt");
    std::fs::write(&f, "alt").unwrap();
    let mut r = Rig::new();
    r.app.settings.autosave = crate::settings::AutoSave::AfterPause;
    r.app.open_path(&f);
    r.frames(2);
    r.key(Key::End, Modifiers::CTRL);
    r.typed("!");
    r.app.autosave_tick(std::time::Instant::now(), false);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "alt", "vor der Pause nicht");
    r.app.autosave_tick(std::time::Instant::now() + std::time::Duration::from_secs(3), false);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "alt!");
    assert!(!r.app.cur_doc().is_modified());
    r.key(Key::Z, Modifiers::CTRL);
    assert_eq!(r.text(), "alt");
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn autosave_on_focus_loss_only_then() {
    // OnFocusLoss: tick(now+3s, false) schreibt nicht; tick(now, true) schreibt.
}
#[test]
fn autosave_skips_untitled_read_only_and_off() {
    // Off: tick(now+3s, true) schreibt nicht. Unbenanntes Dokument: kein Absturz, bleibt geändert.
    // read_only (ToggleReadOnly nach dem Tippen): Datei bleibt.
}
#[test]
fn autosave_never_overwrites_external_change_or_loses_characters() {
    // AfterPause. a) Nach dem Tippen cur_doc_mut().disk_mtime = Some(UNIX_EPOCH): tick(now+3s) → Datei unverändert,
    //    kein Dialog. b) Datei b"G\xF6\n" (ANSI) öffnen, "日本" tippen, tick(now+3s) → Datei unverändert,
    //    r.app.dialog.is_none(); danach Strg+S → Dialog::LossySave.
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test autosave`. Expected: FAIL.
- [ ] **Step 4: Umsetzen** nach den Regeln oben. Einstellungen: nach „Geänderte Dateien ohne Nachfrage neu laden“ eine Zeile mit `t!("autosave.label")` und einer `ComboBox` (`from_id_salt("autosave")`) mit den drei Werten.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS.
- [ ] **Step 6: Commit** (`"Einstellungen: automatisch speichern (aus, nach Tipp-Pause, bei Fokusverlust)"` + Co-Authored-By-Zeile)

---

### Task 5: Tastenkürzel anpassen (Funktion 8)

**Files:**
- Create: `src/keymap.rs` (mit Modultests)
- Modify: `src/main.rs`, `src/settings.rs` (`keys: BTreeMap<String, String>`), `src/ui_chrome.rs` (`Shortcut`, `shortcuts()`, `handle_shortcuts`, `mi_en`, `check`, Werkzeugleisten-Tipps, Kontextmenü), `src/ui_table/cmds.rs:150,176` (Anzeige über `keymap`), `src/app.rs` (`Dialog::Shortcuts(Box<KeysUi>)`, Zuweisungen, `apply_test_state`), `src/ui_panels.rs:738-755` (Fenster), `locales/*/features.toml`
- Test: `src/keymap.rs`, `src/tests.rs`

**Interfaces:**
- Produces in `keymap.rs`:
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Combo { pub ctrl: bool, pub shift: bool, pub alt: bool, pub key: egui::Key }`
  - `pub fn parse(s: &str) -> Option<Combo>` und `pub fn text(c: Combo) -> String`. Die Schreibweise ist die englische der Tabelle (`"Ctrl+Shift+Up"`, `"Ctrl+="`, `"Ctrl+Plus"`, `"Del"`, `"Space"`, `"F8"`), Namen: `Up/Down/Left/Right↔Arrow*`, `Del↔Delete`, `Ins↔Insert`, `PgUp/PgDn`, `Esc↔Escape`, `=↔Equals`, `0–9↔Num0–9`, `Plus`, `Minus`. Sonst gilt `egui::Key::from_name`.
  - `pub fn from_event(key: egui::Key, m: egui::Modifiers) -> Option<Combo>`. Ergibt `None` ohne Strg/Alt, außer bei F1–F20. `Escape` ergibt immer `None`.
  - `pub fn reserved(c: Combo) -> bool`: true für Strg+C/X/V (mit und ohne Umschalt), Umschalt+Entf, Strg+Einfg und Umschalt+Einfg.
  - `pub fn id(default_keys: &str, table_only: bool) -> String`. Das ergibt `default_keys` oder `"table:" + default_keys`, die Standardkombination ist also die Kennung (siehe Festlegung 6).
  - `pub fn install(map: &BTreeMap<String, String>)` (thread-lokal, `thread_local!` mit `RefCell`), `pub fn effective(default_keys: &str) -> String`, `pub fn effective_table(default_keys: &str) -> String`. Sie liefern die Abweichung, wenn es eine gibt, sonst den Standard. `""` heißt „kein Kürzel“.
  - `pub struct KeysUi { pub recording: Option<String>, pub conflict: Option<Conflict>, pub note: Option<String> }` (Default) und `pub struct Conflict { pub id: String, pub keys: String, pub other: String }`.
  - `pub enum AssignError { Fixed, Reserved, NeedModifier, Conflict(String) }` (Kennung des anderen Eintrags).
- Produces in `ui_chrome.rs`: `Shortcut` bekommt `pub default_keys: &'static str`, `pub keys: String` (wirksam), `pub table_only: bool` (jetzt pub), `pub fixed: bool`, `combo: Option<Combo>` statt `ctrl/shift/alt/key`, und `pub fn id(&self) -> String`. `shortcuts()` wendet die Abweichungen an. Neues Makro `scf!(keys, label)` für feste Anzeigezeilen: `Ctrl+X`, `Ctrl+C`, `Ctrl+V` (Labels `menu.cut/copy/paste`), `Shift+Del` (`menu.cut`), `Ctrl+Ins` (`menu.copy`), `Shift+Ins` (`menu.paste`). Der Eintrag `table:Ctrl+Shift+C` wird `fixed`. Feste Einträge feuern in `handle_shortcuts` nie.
- Produces in `App`: `pub fn assign_shortcut(&mut self, id: &str, keys: &str) -> Result<(), AssignError>`, `pub fn force_assign_shortcut(&mut self, id: &str, keys: &str)` (der andere Eintrag gleicher Gruppe bekommt `""`), `pub fn reset_shortcut(&mut self, id: &str) -> Result<(), AssignError>` und `pub fn reset_all_shortcuts(&mut self)`. Jede Änderung schreibt `settings.keys` (nur Abweichungen; was dem Standard gleicht, wird entfernt) und ruft `keymap::install` auf. `App::new` ruft `install(&settings.keys)` auf.
- Ein Konflikt liegt vor, wenn die wirksame Kombination gleich ist *und* `table_only` gleich ist. Allgemeine Kürzel und Tabellenkürzel dürfen sich wie bisher bei `Ctrl+D` überschneiden.

> **Festlegung des Planers 6:** Die Kennung eines Eintrags ist seine Standardkombination, bei Tabellenkürzeln mit dem Präfix `table:`. Sie ist eindeutig (Test unten). Menüs, Kontextmenüs, Werkzeugleiste und Tabellenmenü geben weiter ihren Standardtext an `mi`/`check`/`with_keys`/`keys()` und zeigen `keymap::effective(...)` an. So ändern sich nur die vier Anzeigestellen, nicht jede einzelne Menüzeile. Texte ohne Eintrag in der Tabelle (`Alt+F4`, `Tab`, `Shift+Tab`, `Del`) gibt `effective` unverändert zurück.
> **Festlegung des Planers 7:** Kürzel ohne Strg/Alt sind nur bei F-Tasten erlaubt, sonst ginge das Tippen kaputt. Esc bricht die Aufnahme ab und kann nicht belegt werden.

- [ ] **Step 1: Texte:**

```toml
# de
[keys]
change = "Ändern"
reset = "Zurücksetzen"
reset_all = "Alle zurücksetzen"
press = "Tastenkombination drücken … (Esc bricht ab)"
fixed = "fest"
fixed_tip = "Kürzel der Zwischenablage lassen sich nicht ändern."
none = "(keins)"
conflict = "{keys} gehört schon zu „{other}“. Dort entfernen und hier verwenden?"
replace = "Ersetzen"
reserved = "{keys} ist für die Zwischenablage reserviert."
need_modifier = "Bitte Strg oder Alt dazu drücken (außer bei F-Tasten)."
# en
[keys]
change = "Change"
reset = "Reset"
reset_all = "Reset all"
press = "Press a key combination … (Esc cancels)"
fixed = "fixed"
fixed_tip = "Clipboard shortcuts cannot be changed."
none = "(none)"
conflict = "{keys} is already used by “{other}”. Remove it there and use it here?"
replace = "Replace"
reserved = "{keys} is reserved for the clipboard."
need_modifier = "Please hold Ctrl or Alt as well (except for function keys)."
# fr
[keys]
change = "Modifier"
reset = "Réinitialiser"
reset_all = "Tout réinitialiser"
press = "Appuyez sur une combinaison de touches … (Échap pour annuler)"
fixed = "fixe"
fixed_tip = "Les raccourcis du presse-papiers ne peuvent pas être modifiés."
none = "(aucun)"
conflict = "{keys} est déjà utilisé par « {other} ». Le retirer là-bas et l’utiliser ici ?"
replace = "Remplacer"
reserved = "{keys} est réservé au presse-papiers."
need_modifier = "Maintenez aussi Ctrl ou Alt (sauf pour les touches de fonction)."
```

- [ ] **Step 2: Fehlschlagende Tests.** In `keymap.rs`:

```rust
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
```

In `src/tests.rs`:

```rust
#[test]
fn changed_shortcut_runs_and_menu_shows_it() {
    let mut r = Rig::new();
    r.app.assign_shortcut("Ctrl+N", "Ctrl+Alt+K").unwrap();
    r.key(Key::K, Modifiers::CTRL | Modifiers::ALT);
    assert_eq!(r.app.panes[0].tabs.len(), 2);
    r.key(Key::N, Modifiers::CTRL);
    assert_eq!(r.app.panes[0].tabs.len(), 2, "alte Taste wirkt nicht mehr");
    assert_eq!(crate::keymap::effective("Ctrl+N"), "Ctrl+Alt+K");
    assert_eq!(r.app.settings.keys.get("Ctrl+N").map(String::as_str), Some("Ctrl+Alt+K"));
}
#[test]
fn conflict_is_reported_and_replace_moves_the_key() {
    let mut r = Rig::new();
    assert!(matches!(r.app.assign_shortcut("Ctrl+N", "Ctrl+O"), Err(crate::keymap::AssignError::Conflict(o)) if o == "Ctrl+O"));
    assert_eq!(crate::keymap::effective("Ctrl+N"), "Ctrl+N", "nichts geändert");
    r.app.force_assign_shortcut("Ctrl+N", "Ctrl+O");
    assert_eq!(crate::keymap::effective("Ctrl+O"), "");
    r.key(Key::O, Modifiers::CTRL);
    assert_eq!(r.app.panes[0].tabs.len(), 2, "Strg+O legt jetzt ein neues Dokument an");
}
#[test]
fn reset_after_replace_makes_command_reachable_again() {
    // force_assign("Ctrl+N","Ctrl+O"); reset_shortcut("Ctrl+O") == Err(Conflict("Ctrl+N"));
    // reset_all_shortcuts(); settings.keys leer; effective("Ctrl+O") == "Ctrl+O"; Strg+N legt neues Dokument an.
}
#[test]
fn reserved_and_bare_keys_are_refused() {
    // assign("Ctrl+N","Ctrl+C") == Err(Reserved); assign("Ctrl+N","K") == Err(NeedModifier);
    // assign("table:Ctrl+Shift+C","Ctrl+Alt+C") == Err(Fixed); assign("Ctrl+N","F9") == Ok.
}
#[test]
fn recording_in_the_dialog_takes_the_next_combination() {
    let mut r = Rig::new();
    r.act(Action::Shortcuts);
    if let Some(crate::app::Dialog::Shortcuts(k)) = &mut r.app.dialog { k.recording = Some("Ctrl+N".into()); }
    r.key(Key::J, Modifiers::CTRL | Modifiers::ALT);
    assert_eq!(crate::keymap::effective("Ctrl+N"), "Ctrl+Alt+J");
    assert_eq!(r.app.panes[0].tabs.len(), 1, "beim Aufnehmen läuft kein Befehl");
    // Danach: recording None, Dialog noch offen. Erneut recording setzen, Esc drücken:
    // recording None, Dialog offen, nichts geändert.
}
```

In `settings.rs`: Ein Roundtrip mit `keys = {"Ctrl+N": "Ctrl+Alt+K"}` bleibt erhalten, und alte Einstellungen ergeben eine leere Map.

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test keymap shortcut recording conflict reserved`. Expected: FAIL.
- [ ] **Step 4: Umsetzen.**
  - `handle_shortcuts`: Läuft gerade eine Aufnahme (`Dialog::Shortcuts(k)` mit `k.recording.is_some()`), sofort zurückkehren. Der Vergleich nutzt `s.combo`, feste Einträge und `combo == None` werden übersprungen.
  - Fenster (ui_panels):
    - Raster mit drei Spalten (Befehl, Kürzel oder `t!("keys.none")`, Knöpfe).
    - Feste Zeilen zeigen `t!("keys.fixed")` mit `on_hover_text(t!("keys.fixed_tip"))` statt Knöpfen.
    - In der Zeile, die gerade aufnimmt, steht `t!("keys.press")`.
    - Unten gibt es „Alle zurücksetzen“ und „Schließen“.
    - Das Aufnehmen liest `ctx.input(|i| i.events)`. `Event::Key{pressed:true}` geht über `from_event` und dann `assign_shortcut`. `Event::Copy/Cut/Paste` ergeben die Notiz `keys.reserved`. Esc beendet nur die Aufnahme und schließt das Fenster nicht.
    - Bei `Conflict(other)` wird `KeysUi.conflict` gesetzt. Gezeigt wird der Text `keys.conflict` mit `other` = Label-Text des anderen Eintrags und den Knöpfen `keys.replace` (dann `force_assign_shortcut`) und `dialog.cancel`.
  - `apply_test_state("shortcuts")` erzeugt `Dialog::Shortcuts(Box::default())`.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS. Alle bisherigen Kürzeltests bleiben grün.
- [ ] **Step 6: Commit** (`"Tastenkürzel: im Kürzelfenster ändern, zurücksetzen, Konflikte erkennen"` + Co-Authored-By-Zeile)

---

### Task 6: Markdown-Vorschau (Funktion 5)

**Files:**
- Create: `src/ui_preview.rs`
- Modify: `Cargo.toml`, `src/main.rs` (`mod ui_preview;`), `src/app.rs` (Felder, `Action::ToggleMarkdownPreview`, Bilder-Lader), `src/ui_chrome.rs` (`draw_panes`, Menü Ansicht, `shortcuts()`), `locales/*/features.toml`
- Test: `src/tests.rs`

**Abhängigkeiten:** `egui_commonmark = { version = "0.20", default-features = false, features = ["pulldown_cmark", "load-images"] }` und `egui_extras = { version = "0.31", default-features = false, features = ["image", "file"] }`. Nach dem Eintragen mit `cargo tree -i egui@0.31.1` prüfen, dass genau **eine** egui-Version gebaut wird. Ist das bei 0.20 nicht so, die neueste `0.20.x` mit `egui = "0.31"` wählen (Cargo.toml in `~/.cargo/registry/src/*/egui_commonmark-*/` ansehen). Das Feature `fetch` (Netzwerk) bleibt aus.

**Interfaces:**
- Produces: `pub struct Preview { pub cache: egui_commonmark::CommonMarkCache, text: Option<(DocId, u64, String)>, content_h: f32 }` (Default) und `App.md_preview: Option<Preview>` (None = aus). Dazu `Action::ToggleMarkdownPreview`, `pub fn is_markdown(doc: &Document) -> bool` (`doc.hl.language.as_deref() == Some("Markdown")`, den Namen mit `highlight::engine().names` prüfen) und `pub fn draw_preview(app: &mut App, ui: &mut egui::Ui, rect: egui::Rect)` in `ui_preview.rs`.
- Beim Einschalten: `active_pane = 0`. `draw_panes` teilt bei `md_preview.is_some()` wie beim Teilen (`split_frac`, Griff), zeichnet links `draw_pane(ui, 0, left)` und rechts `draw_preview`. Bereich 1 bleibt dabei unsichtbar und erscheint nach dem Ausschalten wieder.
- `MoveToOther`, `CloneToOther` und `CompareWith` (Task 7) schalten die Vorschau vorher aus.

> **Festlegung des Planers 8:** Die Vorschau zeigt immer das *aktive Dokument von Bereich 0*. Ist es kein Markdown, steht dort `md.not_markdown`; bei `doc.large` steht `md.large`. Der Menüeintrag ist nur für Markdown-Dokumente aktiv (zum Ausschalten immer). Begründung: Ein Tabwechsel links schaltet nichts ab, und es gibt keinen verwaisten Zustand.
> **Festlegung des Planers 9:** Es werden nur Bilder als lokale Dateien relativ zum Dokumentordner geladen (`CommonMarkViewer::default_implicit_uri_scheme(format!("file://{}/", dir))`, `egui_extras::install_image_loaders` einmal in `App::new`). http(s)-Bilder bleiben Platzhalter, weil kein Lader für das Netz installiert ist. Links öffnet egui wie üblich über `ctx.open_url` im Browser (eframe nutzt `webbrowser`).
> **Festlegung des Planers 10:** Mitscrollen läuft anteilig: Ändert sich `top_row` links, wird der Scrollwert der Vorschau zu `anteil × (content_h − Höhe)` mit `anteil = top_row / max_top`.

- [ ] **Step 1: Texte:**

```toml
# de
[md]
menu = "Markdown-Vorschau"
title = "Vorschau: {name}"
not_markdown = "Die Vorschau zeigt Dokumente mit der Sprache Markdown."
large = "Diese Datei ist zu groß für die Vorschau."
# en
[md]
menu = "Markdown preview"
title = "Preview: {name}"
not_markdown = "The preview shows documents whose language is Markdown."
large = "This file is too large for the preview."
# fr
[md]
menu = "Aperçu Markdown"
title = "Aperçu : {name}"
not_markdown = "L’aperçu affiche les documents dont le langage est Markdown."
large = "Ce fichier est trop volumineux pour l’aperçu."
```

- [ ] **Step 2: Fehlschlagende Tests** (`src/tests.rs`):

```rust
#[test]
fn markdown_preview_shows_rendered_text_and_follows_typing() {
    let dir = temp_dir("md");
    let f = dir.join("a.md");
    std::fs::write(&f, "# Titel\n\nZusatzabsatz").unwrap();
    let mut r = Rig::new();
    r.app.open_path(&f);
    r.frames(2);
    assert_eq!(r.shown_text().matches("Zusatzabsatz").count(), 1);
    r.key(Key::M, Modifiers::CTRL | Modifiers::SHIFT);
    let shown = r.shown_text();
    assert!(shown.contains("Vorschau: a.md"));
    assert_eq!(shown.matches("Zusatzabsatz").count(), 2, "Editor und Vorschau");
    r.key(Key::End, Modifiers::CTRL);
    r.typed("\n\nNeuerAbsatz");
    assert_eq!(r.shown_text().matches("NeuerAbsatz").count(), 2);
    r.key(Key::M, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(r.app.md_preview.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn preview_follows_active_doc_and_survives_close() {
    // a.md öffnen, Vorschau an, Strg+N (neues Dokument links aktiv): shown_text enthält md.not_markdown.
    // Strg+W (schließt das neue): Vorschau zeigt wieder a.md. Strg+W (a.md zu): kein Absturz, Hinweis sichtbar.
}
#[test]
fn preview_refuses_large_docs() {
    // a.md öffnen, cur_doc_mut().large = true, Vorschau an: shown_text enthält "zu groß für die Vorschau".
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test preview`. Expected: FAIL.
- [ ] **Step 4: Umsetzen.**
  - `draw_preview`: Oben ein Streifen der Höhe `VIEW_STRIP_H` mit `t!("md.title", name)` in `chrome.text_dim`. Darunter die Fläche `palette.bg` mit dem Rahmen wie im Editor (Win98: `theme::bevel`).
  - `ui.visuals_mut().override_text_color = Some(pal.fg)`, dazu `ScrollArea::vertical().id_salt("md_preview")` und `CommonMarkViewer::new().show(ui, cache, text)`.
  - Der Text wird nur bei geänderter `rev` neu geholt (`full_text()`).
  - Menü Ansicht nach „Tabelle“: `check(ui, p, &t!("md.menu"), on, "Ctrl+Shift+M", Action::ToggleMarkdownPreview)`, aktiv nach Festlegung 8.
  - `shortcuts()`: `sc!("Ctrl+Shift+M", "md.menu", true, true, false, M, false, A::ToggleMarkdownPreview)`.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`, dann `cargo tree -d | grep egui`. Expected: PASS, und keine zweite egui-Version.
- [ ] **Step 6: Commit** (`"Ansicht: Markdown-Vorschau in der rechten Hälfte"` + Co-Authored-By-Zeile)

---

### Task 7: Zwei Dateien vergleichen (Funktion 4)

**Files:**
- Create: `src/diff.rs` (mit Modultests)
- Modify: `Cargo.toml` (`similar = "3"`), `src/main.rs`, `src/editor.rs` (`Decor`, `show`-Signatur, `row_to_line_f`/`line_to_row_f`, `EditorOut::lines`), `src/theme.rs` (Diff-Farben, Test), `src/app.rs` (`compare`, Actions, Auswahl-Dialog, Status), `src/ui_chrome.rs` (Zeichnen, Scrollen, Menü, Statusleiste, Kürzel), `src/ui_panels.rs` (`Dialog::ComparePick`), `locales/*/features.toml`
- Test: `src/diff.rs`, `src/theme.rs`, `src/editor.rs`, `src/tests.rs`

**Interfaces:**
- Produces in `diff.rs`:
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum HunkKind { Equal, Removed, Added, Changed }`
  - `#[derive(Clone, Debug, PartialEq, Eq)] pub struct Hunk { pub kind: HunkKind, pub left: std::ops::Range<usize>, pub right: std::ops::Range<usize> }` (Zeilen)
  - `pub fn diff_lines(left: &str, right: &str, deadline: std::time::Instant) -> Vec<Hunk>`: Zeilen ohne `\n` (`split('\n')`), `similar::capture_diff_slices_deadline(Algorithm::Patience, …)`, `Delete→Removed`, `Insert→Added`, `Replace→Changed`
  - `pub fn changes(h: &[Hunk]) -> Vec<usize>` (Indizes der Nicht-Equal-Abschnitte)
  - `pub fn map_line(h: &[Hunk], from_left: bool, line: f64) -> f64`
  - `pub fn word_changes(a: &str, b: &str) -> (Vec<std::ops::Range<usize>>, Vec<std::ops::Range<usize>>)` (Zeichenbereiche, `similar::TextDiff::from_words`)
  - `pub struct Compare { pub left: DocId, pub right: DocId, pub hunks: Vec<Hunk>, pub revs: (u64, u64), pub current: Option<usize> /*Index in changes()*/, pub sync_before: bool, job: Option<(std::sync::mpsc::Receiver<(u64, u64, Vec<Hunk>)>, (u64, u64))> }`
- Produces in `editor.rs`: `#[derive(Default)] pub struct Decor { pub line_bg: Vec<(std::ops::Range<usize>, Color32)>, pub char_bg: Vec<(std::ops::Range<usize>, Color32)> }` (Zeilen bzw. absolute Zeichen). Dazu `pub fn show(ui, doc, v, o, m, pal, decor: &Decor)`, `EditorOut.lines: std::ops::Range<usize>` (gezeichnete Zeilen), `pub fn row_to_line_f(doc: &Document, v: &View, row: f64) -> f64` und `pub fn line_to_row_f(doc: &Document, v: &View, line: f64) -> f64`.
- Produces in `Palette`: `diff_add`, `diff_del`, `diff_chg`, `diff_word: Color32`. Die Werte setzt `theme::palette` je Schema, `Palette::light()`/`dark()` enthalten Standardwerte.
- Produces: `App.compare: Option<diff::Compare>` und die Actions `CompareDialog`, `CompareWith(DocId)`, `CompareEnd`, `DiffNext`, `DiffPrev`. Dazu `pub fn diff_status(&self) -> Option<String>` und `Dialog::ComparePick { selected: usize }`.

Ablauf:
- `CompareWith(id)` beendet eine laufende Vorschau oder einen laufenden Vergleich. Links steht das aktive Dokument im aktiven Tab von Bereich 0 (vorhandene Ansicht aktivieren, sonst `add_view(0, …)`), rechts `id` in Bereich 1. Außerdem `sync_before = sync_v; sync_v = true`, und der Job startet sofort. Bei `id == aktiv` passiert nichts.
- Der Job läuft in `std::thread::spawn` mit Kopien beider Texte und einer Frist von 2 s.
- Nach Änderungen (`revs` ≠ aktuelle `rev`) startet ein neuer Job, sobald beide `last_edit` mindestens 300 ms zurückliegen. Ergebnisse mit veralteten `revs` werden verworfen, die alten Abschnitte bleiben bis dahin stehen.
- Bild für Bild im Ablauf von `frame`: Fehlt eines der beiden Dokumente in `docs`, wird `compare = None` und `sync_v = sync_before`.
- Markierungen gibt es nur, solange Bereich 0 `left` und Bereich 1 `right` aktiv zeigen:
  - Links: `Removed` erhält `diff_del`, `Changed` erhält `diff_chg`.
  - Rechts: `Added` erhält `diff_add`, `Changed` erhält `diff_chg`.
  - Bei `Changed` mit gleich vielen Zeilen bekommen die sichtbaren Zeilenpaare zusätzlich `word_changes` mit der Farbe `diff_word`.
- Scrollen: Statt `o.top_row = top` gilt im Vergleich `o.top_row = line_to_row_f(other, map_line(h, pane == 0, row_to_line_f(self, top)))`.
- `DiffNext`: Ist `current = Some(i)`, geht es zu `(i + 1) % m`. Sonst zum ersten Unterschied, dessen Start auf der aktiven Seite größer ist als die Zeile der Schreibmarke, und gibt es keinen, zum ersten. `DiffPrev` funktioniert umgekehrt (`(i + m - 1) % m`, sonst der letzte mit Start kleiner als die Zeile, und gibt es keinen, der letzte). Das Ziel wird in `current` gespeichert. Beide Schreibmarken springen an den Start ihrer Seite (`min(start, lines-1)`), mit `want_reveal`. Ein neues Rechenergebnis setzt `current = None`. Ein gespeicherter Index ist nötig, weil ein angefügter Abschnitt am Ende links hinter der letzten Zeile beginnen kann.
- `diff_status`:
  - Ohne Unterschiede `t!("diff.none")`.
  - Sonst `t!("diff.status", n, m)`. Mit `n = current + 1`, und ohne `current` ist `n` der erste Unterschied (ab 1), dessen Ende auf der aktiven Seite größer ist als die Zeile der Schreibmarke; gibt es keinen, ist `n = m`.
  - Solange der erste Job läuft, `None`.
- Die Statusleiste zeigt `diff_status` links nach der Position (mit `dot`/`frame` wie die anderen Felder).

Zuordnung für das Scrollen (wird von Signatur und Tests nicht festgelegt):

```rust
pub fn map_line(hunks: &[Hunk], from_left: bool, line: f64) -> f64 {
    let side = |h: &Hunk| if from_left { (h.left.clone(), h.right.clone()) } else { (h.right.clone(), h.left.clone()) };
    for h in hunks {
        let (src, dst) = side(h);
        if (src.start as f64) <= line && line < src.end as f64 {
            let off = line - src.start as f64;
            return match h.kind {
                HunkKind::Equal => dst.start as f64 + off,
                // Geänderte Abschnitte anteilig; ein leerer Zielabschnitt bleibt an seinem Anfang.
                _ => dst.start as f64 + off * dst.len() as f64 / src.len() as f64,
            };
        }
    }
    // Hinter dem letzten Abschnitt: Abstand zum Ende beibehalten.
    let (se, de) = hunks.last().map_or((0, 0), |h| { let (s, d) = side(h); (s.end, d.end) });
    de as f64 + (line - se as f64).max(0.0)
}
```

`row_to_line_f`: `let (l, _) = v.map.row_to_line(row.floor() as u64, doc); let r0 = v.map.line_to_row(l) as f64; let n = (v.map.line_to_row(l + 1) - v.map.line_to_row(l)).max(1) as f64; l as f64 + ((row - r0) / n).clamp(0.0, 1.0)`. `line_to_row_f` ist die Umkehrung mit derselben Aufteilung.

> **Festlegung des Planers 11:** „Vergleichen mit …“ steht im Menü Ansicht unter „Geteilte Ansicht“ und öffnet ein kleines Auswahlfenster mit den anderen offenen Dokumenten (Kürzel Strg+Umschalt+D). Darunter stehen „Vergleich beenden“, „Nächster Unterschied“ (F8) und „Voriger Unterschied“ (Umschalt+F8), alle drei nur bei laufendem Vergleich aktiv.
> **Festlegung des Planers 12:** Innerhalb geänderter Zeilen werden die geänderten Wörter mit `diff_word` hervorgehoben, aber nur bei Abschnitten mit gleich vielen Zeilen und nur für sichtbare Zeilen.
> **Festlegung des Planers 13:** Die Frist bei großen Dateien beträgt 2 s. Danach liefert `similar` ein gröberes, aber gültiges Ergebnis.

- [ ] **Step 1: Texte:**

```toml
# de
[diff]
menu = "Vergleichen mit …"
pick_title = "Vergleichen mit"
pick_hint = "Das aktive Dokument steht links, das gewählte rechts."
no_other = "Es ist kein anderes Dokument offen."
compare = "Vergleichen"
end = "Vergleich beenden"
next = "Nächster Unterschied"
prev = "Voriger Unterschied"
status = "Unterschied {n} von {m}"
none = "Keine Unterschiede"
# en
[diff]
menu = "Compare with …"
pick_title = "Compare with"
pick_hint = "The active document is shown on the left, the chosen one on the right."
no_other = "No other document is open."
compare = "Compare"
end = "End comparison"
next = "Next difference"
prev = "Previous difference"
status = "Difference {n} of {m}"
none = "No differences"
# fr
[diff]
menu = "Comparer avec …"
pick_title = "Comparer avec"
pick_hint = "Le document actif est à gauche, celui choisi à droite."
no_other = "Aucun autre document n’est ouvert."
compare = "Comparer"
end = "Terminer la comparaison"
next = "Différence suivante"
prev = "Différence précédente"
status = "Différence {n} sur {m}"
none = "Aucune différence"
```

- [ ] **Step 2: Fehlschlagende Modultests** (`diff.rs`):

```rust
fn far() -> std::time::Instant { std::time::Instant::now() + std::time::Duration::from_secs(5) }
#[test]
fn hunks_cover_both_sides() {
    use HunkKind::*;
    let h = diff_lines("a\nb\nc\nd", "a\nB\nc\nd\ne", far());
    assert_eq!(h, vec![
        Hunk { kind: Equal, left: 0..1, right: 0..1 },
        Hunk { kind: Changed, left: 1..2, right: 1..2 },
        Hunk { kind: Equal, left: 2..4, right: 2..4 },
        Hunk { kind: Added, left: 4..4, right: 4..5 },
    ]);
    assert_eq!(changes(&h), vec![1, 3]);
    assert!(changes(&diff_lines("x\n", "x\n", far())).is_empty());
}
#[test]
fn map_line_keeps_related_lines_side_by_side() {
    let h = diff_lines("x\ny", "n1\nn2\nn3\nx\ny", far());
    assert_eq!(map_line(&h, true, 0.0), 3.0);
    assert_eq!(map_line(&h, true, 1.5), 4.5);
    assert_eq!(map_line(&h, false, 1.0), 0.0);
    assert_eq!(map_line(&h, false, 4.0), 1.0);
    let c = diff_lines("a\nb", "A\nB\nC\nD", far());
    assert_eq!(map_line(&c, true, 1.0), 2.0);
}
#[test]
fn word_changes_mark_only_changed_words() {
    assert_eq!(word_changes("der rote Ball", "der blaue Ball"), (vec![4..8], vec![4..9]));
}
#[test]
fn diff_respects_deadline() {
    let a: String = (0..20_000).map(|i| format!("{}\n", i * 7 % 1000)).collect();
    let b: String = (0..20_000).map(|i| format!("{}\n", i * 11 % 1000)).collect();
    let t = std::time::Instant::now();
    let h = diff_lines(&a, &b, std::time::Instant::now() + std::time::Duration::from_millis(200));
    assert!(t.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(h.last().unwrap().left.end, 20_001);
}
```

In `theme.rs`:

```rust
#[test]
fn diff_and_spell_colors_are_readable() {
    let hex = |c: Color32| (u32::from(c.r()) << 16) | (u32::from(c.g()) << 8) | u32::from(c.b());
    for t in ThemeId::ALL {
        let p = palette(t);
        for (name, c) in [("add", p.diff_add), ("del", p.diff_del), ("chg", p.diff_chg), ("word", p.diff_word)] {
            assert!(contrast(hex(p.fg), hex(c)) >= 4.5, "{t:?} {name}: Text schlecht lesbar");
            assert!(contrast(hex(c), hex(p.bg)) >= 1.05 || t == ThemeId::HighContrast && c != p.bg, "{t:?} {name}: kaum sichtbar");
        }
        assert!(p.diff_add != p.diff_del && p.diff_del != p.diff_chg && p.diff_add != p.diff_chg, "{t:?}");
    }
}
```

Vorschläge, solange sie die Regeln erfüllen: hell `add 0xDDF4E4`, `del 0xFBE1E1`, `chg 0xFFF1C2`, `word 0xF3CF6E`; dunkel `0x22402C`, `0x4A2527`, `0x45401F`, `0x6A5A1C`; Win98 `0xC0FFC0`, `0xFFC0C0`, `0xFFFF99`, `0xFFFF00`; HighContrast `0x004000`, `0x500000`, `0x404000`, `0x606000`.

In `editor.rs`: In einem Dokument mit 10 Zeilen, ohne Umbruch und Faltung, gilt `row_to_line_f(3.5) == 3.5` und `line_to_row_f(3.5) == 3.5`.

In `src/tests.rs` (Hilfe `fn wait_compare(r: &mut Rig)`: höchstens 300 Durchläufe `r.frames(1); std::thread::sleep(10 ms)`, bis `diff_status().is_some()` gilt und kein Job läuft):

```rust
#[test]
fn compare_two_docs_and_jump_between_changes() {
    let mut r = Rig::new();
    r.set_text("a\nb\nc\nd\ne\nf");
    let left = r.app.cur_id();
    r.key(Key::N, Modifiers::CTRL);
    r.set_text("a\nB\nc\nd\ne\nf\ng");
    let right = r.app.cur_id();
    r.app.activate_doc(left);
    r.key(Key::Home, Modifiers::CTRL);
    r.act(Action::CompareWith(right));
    wait_compare(&mut r);
    assert_eq!(r.app.panes[0].tabs[r.app.panes[0].active].doc, left);
    assert_eq!(r.app.panes[1].tabs[r.app.panes[1].active].doc, right);
    r.key(Key::F8, Modifiers::NONE);
    assert_eq!(r.app.diff_status().as_deref(), Some("Unterschied 1 von 2"));
    assert!(r.shown_text().contains("Unterschied 1 von 2"));
    r.key(Key::F8, Modifiers::NONE);
    assert_eq!(r.app.diff_status().as_deref(), Some("Unterschied 2 von 2"));
    r.key(Key::F8, Modifiers::NONE);
    assert_eq!(r.app.diff_status().as_deref(), Some("Unterschied 1 von 2"));
    r.key(Key::F8, Modifiers::SHIFT);
    assert_eq!(r.app.diff_status().as_deref(), Some("Unterschied 2 von 2"));
}
#[test]
fn compare_recomputes_after_edits_and_ends() {
    // Wie oben; im rechten Dokument "B" zu "b" machen; 350 ms schlafen; wait_compare;
    // changes == 1 (nur noch "g"). Action::CompareEnd: compare None, sync_v wieder wie vorher.
    // Gleiche Texte → diff_status() == Some("Keine Unterschiede").
}
#[test]
fn closing_a_compared_doc_ends_the_compare() {
    // Vergleich starten, rechten Tab schließen (Action::CloseTab(1, …)): r.app.compare.is_none(), kein Absturz.
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test diff compare row_to_line`. Expected: FAIL.
- [ ] **Step 4: Umsetzen** nach dem Ablauf oben.
  - Zeichnen in `editor::show`: Zeilenhintergründe direkt nach der Zeilenhervorhebung (vor Markierungen und Auswahl) über die ganze Breite von `row_rect`. Die Zeichenbereiche mit derselben `paint_range` wie bei `marks`.
  - `shortcuts()`: `sc!("Ctrl+Shift+D", "diff.menu", true, true, false, D, false, A::CompareDialog)`, `sc!("F8", "diff.next", false, false, false, F8, false, A::DiffNext)` und `sc!("Shift+F8", "diff.prev", false, true, false, F8, false, A::DiffPrev)`.
  - Der Auswahl-Dialog zeigt `pick_hint` und eine Liste der anderen Dokumente als `selectable_value`. Dazu die Knöpfe `diff.compare` und `dialog.cancel`. Ohne andere Dokumente erscheint `no_other` mit „OK“.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS.
- [ ] **Step 6: Commit** (`"Ansicht: zwei Dateien nebeneinander vergleichen"` + Co-Authored-By-Zeile)

---

### Task 8: Rechtschreibung A – Wörterbücher und Prüfkern (Funktion 10)

**Files:**
- Create: `assets/dictionaries/de-DE/{de_DE_frami.aff,de_DE_frami.dic,COPYING,SOURCE.md}`, `assets/dictionaries/en-US/{en_US.aff,en_US.dic,LICENSE.txt,SOURCE.md}`, `assets/dictionaries/fr-FR/{fr.aff,fr.dic,LICENSE.txt,SOURCE.md}`
- Create: `src/spell.rs` (mit Modultests)
- Modify: `Cargo.toml` (`spellbook = "0.4"`), `src/main.rs`, `src/app.rs` (Feld `speller`)
- Test: `src/spell.rs`

**Wörterbücher besorgen.** Der Umsetzer lädt die Dateien aus dem LibreOffice-Repository `https://github.com/LibreOffice/dictionaries` (Zweig `master`) herunter:
- `de/de_DE_frami.aff`, `de/de_DE_frami.dic` und den Lizenztext aus `de/` (igerman98: GPLv2/GPLv3/OASIS)
- `en/en_US.aff`, `en/en_US.dic` und `en/README_en_US.txt` (SCOWL, freie Lizenz)
- `fr_FR/fr.aff`, `fr_FR/fr.dic` und `fr_FR/README_fr.txt` (Grammalecte/dicollecte, MPL-2.0)

Jede `SOURCE.md` enthält: genaue URL, Commit-Hash des Repos, Abrufdatum, Version aus der README, Lizenzname, SHA-256 beider Dateien (`sha256sum`). Prüfen, dass jede `.aff` `SET UTF-8` hat. Wenn nicht, mit `spell::to_utf8` umwandeln und das in `SOURCE.md` vermerken. Die Downloads liegen erst in einem leeren eigenen Ordner, die Dateien werden nicht ausgeführt.

**Interfaces:**
- Produces in `spell.rs`:
  - `pub const BUILTIN: [&str; 3] = ["de-DE", "en-US", "fr-FR"];` mit den Bytes per `include_bytes!` (`fn builtin_files(code) -> Option<(&'static [u8], &'static [u8])>`).
  - `pub fn default_code(l: crate::i18n::Lang) -> &'static str` (De→de-DE, En→en-US, Fr→fr-FR)
  - `pub fn words(line: &str) -> Vec<(usize, usize)>`: Zeichenbereiche der Wörter in einer Zeile
  - `pub fn to_utf8(aff_or_dic: &[u8], set_from_aff: Option<&[u8]>) -> String`: liest `SET` aus der .aff, dekodiert mit `encoding_rs::Encoding::for_label` und ersetzt die `SET`-Zeile durch `SET UTF-8`
  - `pub fn normalize_code(s: &str) -> String` (`"de_DE"` → `"de-DE"`)
  - `pub struct Speller` mit `pub fn new(user_dir: Option<PathBuf>) -> Speller`, `pub fn languages(&self) -> Vec<String>` (Builtins, dann importierte, sortiert), `pub fn insert_dictionary(&mut self, code: &str, d: spellbook::Dictionary)`, `pub fn ready(&mut self, code: &str) -> bool` (startet bei Bedarf das Laden in einem Thread und liefert true, sobald geladen), `pub fn wait_ready(&mut self, code: &str, timeout: Duration) -> bool`, `pub fn correct(&mut self, code: &str, word: &str) -> Option<bool>` (None, solange geladen wird), `pub fn suggest(&mut self, code: &str, word: &str, max: usize) -> Vec<String>`, `pub fn add_personal(&mut self, word: &str)` und `pub fn ignore(&mut self, word: &str)`.
- Wortliste: `<user_dir>/dictionaries/personal.txt`, ein Wort je Zeile, UTF-8. Sie wird bei `new` gelesen, in jedes geladene Wörterbuch per `Dictionary::add` übernommen und bei `add_personal` ergänzt. Ohne `user_dir` gilt sie nur im Speicher. `ignore` gilt nur für die Sitzung. Beide leeren alle Zeilencaches (Task 9).

Regeln für `words`: Ein Wort ist eine maximale Folge aus Buchstaben (`char::is_alphabetic`). Die Zeichen `'`, `’` und `-` gehören dazu, wenn auf beiden Seiten ein Buchstabe steht. Übersprungen werden:
- Wörter, die direkt an eine Ziffer oder `_` grenzen (Bezeichner),
- Wörter mit nur einem Zeichen,
- Wörter mit Großbuchstaben nach einem Kleinbuchstaben im Inneren (camelCase),
- alles innerhalb eines durch Leerraum begrenzten Stücks, das `://` oder `@` enthält (URL, E-Mail).

> **Festlegung des Planers 14:** Mitgeliefert werden die Hunspell-Dateien aus dem LibreOffice-Repository. Eingebettet ist das .aff/.dic-Paar, die Lizenztexte liegen nur im Repo und im Paket (siehe Task 11). Geladen wird beim ersten Bedarf in einem Hintergrund-Thread, damit der Programmstart nicht wartet.

- [ ] **Step 1: Wörterbücher besorgen und dokumentieren** wie oben. Prüfen mit `ls -l assets/dictionaries/*/` (sechs Wörterbuchdateien, drei Lizenzen, drei `SOURCE.md`).
- [ ] **Step 2: Fehlschlagende Modultests:**

```rust
const AFF: &str = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\n";
const DIC: &str = "3\nHallo\nWelt\nTest\n";
fn tiny() -> Speller {
    let mut s = Speller::new(None);
    s.insert_dictionary("xx-TEST", spellbook::Dictionary::new(AFF, DIC).unwrap());
    s
}
#[test]
fn words_skip_code_urls_and_short_tokens() {
    let l = "Hallo Welt, foo_bar x2 camelCase a https://x.de/Seite l'été Nord-Süd mail@x.de";
    let got: Vec<&str> = words(l).iter().map(|(a, b)| &l[l.char_indices().nth(*a).unwrap().0..l.char_indices().nth(*b).map_or(l.len(), |c| c.0)]).collect();
    assert_eq!(got, vec!["Hallo", "Welt", "l'été", "Nord-Süd"]);
}
#[test]
fn check_suggest_personal_and_ignore() {
    let mut s = tiny();
    assert_eq!(s.correct("xx-TEST", "Hallo"), Some(true));
    assert_eq!(s.correct("xx-TEST", "Wellt"), Some(false));
    assert!(s.suggest("xx-TEST", "Wellt", 5).contains(&"Welt".to_string()));
    s.ignore("Wellt");
    assert_eq!(s.correct("xx-TEST", "Wellt"), Some(true));
    s.add_personal("Quillpad");
    assert_eq!(s.correct("xx-TEST", "Quillpad"), Some(true));
}
#[test]
fn personal_list_is_saved_in_the_settings_folder() {
    // temp dir d; Speller::new(Some(d)).add_personal("Quillpad"); d/dictionaries/personal.txt enthält "Quillpad\n";
    // neuer Speller::new(Some(d)) + tiny-Wörterbuch: correct("xx-TEST","Quillpad") == Some(true).
}
#[test]
fn builtin_dictionaries_load() {
    let mut s = Speller::new(None);
    for (code, good, bad) in [("en-US", "colour", "colur"), ("de-DE", "Haus", "Hauss"), ("fr-FR", "maison", "maisonn")] {
        assert!(s.wait_ready(code, std::time::Duration::from_secs(30)), "{code}");
        assert_eq!(s.correct(code, good), Some(true), "{code} {good}");
        assert_eq!(s.correct(code, bad), Some(false), "{code} {bad}");
    }
}
#[test]
fn legacy_encodings_become_utf8() {
    assert_eq!(to_utf8(b"SET ISO8859-1\nTRY \xe4\n", None), "SET UTF-8\nTRY ä\n");
    assert_eq!(to_utf8(b"1\nGr\xfc\xdfe\n", Some(b"SET ISO8859-1\n")), "1\nGrüße\n");
    assert_eq!(normalize_code("de_DE"), "de-DE");
}
```

(`colour` steht im en_US-Wörterbuch nicht. Ist es dort doch erlaubt, nimmt man `colr` als falsches und `color` als richtiges Wort. Die Regel für den Test bleibt: ein richtiges und ein falsches Wort je Sprache.)

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test spell`. Expected: FAIL.
- [ ] **Step 4: Umsetzen.** Pro Sprache gibt es einen Cache `HashMap<String, bool>` für Wörter (ab 50 000 Einträgen geleert). Das Laden läuft als `std::thread::spawn` → `mpsc` → `Arc<Dictionary>`. Importierte Codes werden in `new` aus `<user_dir>/dictionaries/*.aff` gelesen, nur wenn eine `.dic` mit gleichem Namen daneben liegt. Mit `App.speller: crate::spell::Speller` legt `App::new` ihn an: `Speller::new(storage.map(|s| s.dir))`.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` (der Test `builtin_dictionaries_load` darf einige Sekunden dauern) und `cargo clippy --all-targets`. Expected: PASS. Mit `cargo build --release` und `ls -l target/release/quillpad*` prüfen, dass die Größe um die Wörterbücher wächst und nicht um ein Vielfaches mehr.
- [ ] **Step 6: Commit** (`git add assets/dictionaries src/spell.rs …`; `"Rechtschreibung: Hunspell-Wörterbücher de/en/fr und Prüfkern"` + Co-Authored-By-Zeile)

---

### Task 9: Rechtschreibung B – Anzeige im Editor und Schalter

**Files:**
- Modify: `src/highlight.rs` (`Span::prose`, `highlight_line`), alle `Span { … }`-Stellen (`grep -n "Span {" src -r`), `src/spell.rs` (Zeilencache, `marks`), `src/editor.rs` (`Decor::squiggles`, Wellenlinie), `src/theme.rs` (`Palette::spell`), `src/doc.rs` (`spell`, `spell_lang`), `src/settings.rs` (`SessionTab`), `src/app.rs` (Sitzung, Actions, `spell_enabled`), `src/ui_chrome.rs` (Menü Ansicht/Dokument, `draw_pane`), `locales/*/features.toml`
- Test: `src/highlight.rs`, `src/spell.rs`, `src/tests.rs`

**Interfaces:**
- Consumes: `Speller` (Task 8), `Decor` (Task 7).
- Produces: `Span { chars, color, bold, pub prose: bool }`. `prose` ist true, wenn der Bereichsstapel an dieser Stelle einen Scope mit dem Präfix `comment` oder `string` enthält. Dafür vor `HighlightIterator` `hs.path.clone()` sichern und parallel `syntect::easy::ScopeRangeIterator::new(&ops, &s)` mit `ScopeStack::apply` durchlaufen. Beide teilen an denselben Op-Positionen. Gleichfarbige Stücke werden nur bei gleichem `prose` zusammengelegt. CSV- und Papier-Spans haben `prose: false`.
- Produces: `Document.spell: Option<bool>` (None = Standard) und `Document.spell_lang: Option<String>` (None = `spell::default_code(i18n::lang())`). Dazu `pub fn spell_enabled(d: &Document) -> bool` in `spell.rs`: `!d.large && d.spell.unwrap_or(d.csv.is_none() && matches!(d.hl.language.as_deref(), None | Some("Markdown")))`.
- Produces: `impl Speller { pub fn check_visible(&mut self, d: &Document, code: &str, lines: Range<usize>, budget: Duration) -> bool /*fertig*/; pub fn marks(&self, doc: DocId) -> Vec<(usize, usize)> }`. Der Zeilencache hängt am Dokument (`DocId`), an `code` und am Hash des Zeilentexts. Bei Sprache ohne Syntax (None/Markdown) wird die ganze Zeile geprüft, sonst nur `prose`-Bereiche aus `d.hl.spans(line)`; fehlen die Spans noch, ist die Zeile „nicht fertig“.
- Produces: `Decor.squiggles: Vec<(usize, usize)>` und `Palette.spell: Color32` (aus `syntax(t).bad`). Die Wellenlinie ist eine Zickzacklinie (Amplitude 1,5 px, Periode 4 px) 2 px über der Unterkante der Reihe.
- Produces: `Action::ToggleSpell` und `Action::SetSpellLang(String)`. `SessionTab` bekommt `spell: Option<bool>` und `spell_lang: Option<String>` (serde default).
- Ablauf in `draw_pane` (nur Textansicht): Wenn `spell_enabled(doc)` gilt, läuft `speller.check_visible(doc, code, view.last_lines, 4 ms)`. Die Zeilen kommen aus `EditorOut.lines` des letzten Bilds, das in `View` gespeichert wird (`pub last_lines: Range<usize>`, Standard `0..0`). Ist das Ergebnis false oder das Wörterbuch noch nicht bereit, folgt `request_repaint_after(50 ms)`. `Decor.squiggles = speller.marks(doc.id)`.

> **Festlegung des Planers 15:** „Rechtschreibung prüfen“ gilt je Dokument. Der Standard ist an für Klartext und Markdown, aus für Programmiersprachen und CSV-Dateien. Der Schalter wird in der Sitzung gemerkt. Begründung: Die Spezifikation nennt den Standard je Dokumentart. CSV in der Textansicht wäre sonst voller Wellenlinien unter Namen; einschalten lässt es sich trotzdem.

- [ ] **Step 1: Texte:**

```toml
# de
[spell]
menu_check = "Rechtschreibung prüfen"
menu_lang = "Sprache der Rechtschreibung"
lang_de = "Deutsch (Deutschland)"
lang_en = "Englisch (USA)"
lang_fr = "Französisch (Frankreich)"
# en
[spell]
menu_check = "Check spelling"
menu_lang = "Spelling language"
lang_de = "German (Germany)"
lang_en = "English (USA)"
lang_fr = "French (France)"
# fr
[spell]
menu_check = "Vérifier l’orthographe"
menu_lang = "Langue de l’orthographe"
lang_de = "Allemand (Allemagne)"
lang_en = "Anglais (États-Unis)"
lang_fr = "Français (France)"
```

Importierte Sprachen zeigen ihren Code (z. B. `nl-NL`).

- [ ] **Step 2: Fehlschlagende Tests.** In `highlight.rs`:

```rust
#[test]
fn prose_flag_marks_comments_and_strings() {
    let mut hl = DocHl::new(Some("Rust".into()));
    let text = ropey::Rope::from_str("let s = \"Hallo Welt\"; // Kommentar hier\n");
    assert!(hl.ensure(&text, 0, 1, std::time::Duration::from_secs(5)));
    let spans = hl.spans(0).unwrap();
    let line: Vec<char> = text.line(0).chars().collect();
    let mut prose = String::new();
    let mut i = 0;
    for s in spans.iter() { let n = s.chars as usize; if s.prose { prose.extend(&line[i..(i + n).min(line.len())]); } i += n; }
    assert!(prose.contains("Hallo Welt") && prose.contains("Kommentar hier"), "{prose}");
    assert!(!prose.contains("let"));
}
```

In `spell.rs`:
- `marks_cover_only_unknown_words`: Ein Dokument (Sprache None) mit dem Text `"Hallo Wellt\nTest Fehlr"`, Prüfung mit dem tiny-Wörterbuch über die Zeilen `0..2`, ergibt `marks == [(6, 11), (17, 22)]`. Nach einer Änderung der Zeile 0 zu `"Hallo Welt"` und erneuter Prüfung bleibt `[(16, 21)]` (neue Positionen).
- `code_docs_check_only_comments_and_strings`: Rust-Dokument mit `"let wrongg = 1; // Fehlr\n"`. Nach `hl.ensure` liefert `check_visible` die Markierung nur für `Fehlr`.

In `src/tests.rs`:

```rust
#[test]
fn spell_check_underlines_and_toggles() {
    let mut r = Rig::new();
    r.app.speller.insert_dictionary("xx-TEST", spellbook::Dictionary::new("SET UTF-8\n", "2\nHallo\nWelt\n").unwrap());
    r.app.cur_doc_mut().spell_lang = Some("xx-TEST".into());
    r.set_text("Hallo Wellt");
    r.frames(3);
    assert_eq!(r.app.speller.marks(r.app.cur_id()), vec![(6, 11)]);
    r.act(Action::ToggleSpell);
    assert_eq!(r.app.cur_doc().spell, Some(false));
    r.frames(2);
    // ausgeschaltet: draw_pane gibt keine Wellenlinien an Decor (marks werden nicht mehr gezeichnet)
}
#[test]
fn large_docs_are_not_spell_checked() {
    // Wie oben, aber cur_doc_mut().large = true: spell_enabled false; marks(id) bleibt leer.
}
#[test]
fn table_view_is_not_spell_checked() {
    // open_csv(...) mit "Nmae;Wert\nx;1\n"; Tabellenansicht; spell = Some(true): marks leer.
}
#[test]
fn spell_settings_survive_the_session() {
    // SessionTab-Roundtrip in settings.rs: spell Some(false), spell_lang Some("fr-FR") bleiben erhalten;
    // alte Sitzung ohne die Felder → None/None.
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test prose spell`. Expected: FAIL.
- [ ] **Step 4: Umsetzen.**
  - Menü Ansicht nach „Markdown-Vorschau“: `check(ui, p, &t!("spell.menu_check"), spell_enabled(d), "", Action::ToggleSpell)`, grau in der Tabelle und bei `large`. `ToggleSpell` setzt `d.spell = Some(!spell_enabled(d))`.
  - Menü Dokument nach „Zeilenende“: Untermenü `t!("spell.menu_lang")`. Darin `check` je Code aus `speller.languages()` mit der Beschriftung `spell.lang_de/en/fr` bzw. dem Code; der aktive Code ist hervorgehoben.
  - `Palette.spell` kommt in den Farbtest von Task 7: `contrast(spell, bg) >= 3.0`.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS. Prüfen, dass der Drucktest (Papier-Spans) unverändert grün bleibt.
- [ ] **Step 6: Commit** (`"Rechtschreibung: Wellenlinien in Klartext, Markdown, Kommentaren und Zeichenketten"` + Co-Authored-By-Zeile)

---

### Task 10: Rechtschreibung C – Kontextmenü, Import, Hinweis im Info-Fenster

**Files:**
- Modify: `Cargo.toml` (`zip = { version = "4", default-features = false, features = ["deflate-flate2-zlib-rs"] }`; prüfen, ob `cargo tree -i flate2` keine zweite flate2-Version zieht), `src/spell.rs` (`import`, `bad_word_at`), `src/app.rs` (`SpellMenu`, Actions), `src/ui_chrome.rs` (Kontextmenü, Menü Dokument), `src/ui_panels.rs` (Info-Fenster), `locales/*/features.toml`
- Test: `src/spell.rs`, `src/tests.rs`

**Interfaces:**
- Consumes: `Cmd::ReplaceRange` (Task 2), `Speller` (Task 8/9).
- Produces in `spell.rs`: `pub enum ImportError { NoPair, TooLarge, Io(String), NoStorage }` und `pub fn import(src: &Path, user_dir: &Path) -> Result<String /*code*/, ImportError>`. Eine `.xpi` ist ein Zip. Der Code kommt aus `manifest.json` → `"dictionaries": {code: "pfad.dic"}`, sonst aus dem Dateinamen der `.dic`; die `.aff` liegt mit gleichem Namen daneben. Eine `.aff` oder `.dic` braucht die Geschwisterdatei mit gleichem Namen. Jede Datei darf höchstens 50 MB haben (`Read::take`). Ergebnis: `<user_dir>/dictionaries/<code>.aff` und `.dic` in UTF-8 (`to_utf8`). Danach `Speller::refresh_languages(&mut self)`.
- Produces: `impl Speller { pub fn bad_word_at(&self, doc: DocId, pos: usize) -> Option<(usize, usize)> }`.
- Produces in `app.rs`: `pub struct SpellMenu { pub doc: DocId, pub start: usize, pub end: usize, pub word: String, pub suggestions: Vec<String> }`, `App.spell_menu: Option<SpellMenu>` und `pub fn open_spell_menu_at(&mut self, pos: usize)`. Letzteres wird von `draw_pane` bei `out.context_menu` aufgerufen und berechnet höchstens 5 Vorschläge, die bis zum nächsten Rechtsklick gelten.
- Produces: die Actions `SpellReplace { doc: DocId, start: usize, end: usize, word: String, with: String }`, `SpellAdd(String)`, `SpellIgnore(String)` und `ImportDictionary`.
  - `SpellReplace` aktiviert `doc` und ersetzt nur, wenn `slice(start, end) == word`, über `transform`-gleiche Prüfungen (read_only → Meldung) und `Cmd::ReplaceRange`.
  - `ImportDictionary` öffnet `rfd::FileDialog` mit dem Filter `xpi, aff, dic`. Danach `message(t!("spell.import"), t!("spell.imported"/"spell.import_failed", …))`. Ohne `storage` erscheint `no_storage`.

Kontextmenü (`draw_pane`, vor den vorhandenen Einträgen, nur wenn `spell_menu.doc == doc`): die Vorschläge als Einträge, oder `spell.no_suggestions` grau; ein Trenner; dann `spell.add` und `spell.ignore`; ein Trenner.

> **Festlegung des Planers 16:** „Markiertes Wort“ heißt hier: ein Wort mit Wellenlinie unter dem Mauszeiger beim Rechtsklick. Die Schreibmarke steht danach dort, wie bisher beim Rechtsklick außerhalb einer Auswahl. Die Vorschläge werden einmal beim Öffnen berechnet, weil `suggest` bei deutschen Komposita mehrere 10 ms brauchen kann.

- [ ] **Step 1: Texte** (Ergänzung zu `[spell]`):

```toml
# de
add = "Zum Wörterbuch hinzufügen"
ignore = "Ignorieren"
no_suggestions = "(keine Vorschläge)"
import = "Wörterbuch importieren …"
imported = "Wörterbuch „{code}“ importiert."
import_failed = "Import fehlgeschlagen: {error}"
no_pair = "Im Paket wurde kein .aff/.dic-Paar gefunden."
too_large = "Eine Datei ist größer als 50 MB."
no_storage = "Ohne Einstellungsordner kann kein Wörterbuch importiert werden."
about = "Wörterbücher: Deutsch (igerman98, GPL), Englisch (SCOWL), Französisch (Grammalecte, MPL 2.0)"
# en
add = "Add to dictionary"
ignore = "Ignore"
no_suggestions = "(no suggestions)"
import = "Import dictionary …"
imported = "Dictionary “{code}” imported."
import_failed = "Import failed: {error}"
no_pair = "No .aff/.dic pair was found in the package."
too_large = "A file is larger than 50 MB."
no_storage = "Without a settings folder no dictionary can be imported."
about = "Dictionaries: German (igerman98, GPL), English (SCOWL), French (Grammalecte, MPL 2.0)"
# fr
add = "Ajouter au dictionnaire"
ignore = "Ignorer"
no_suggestions = "(aucune suggestion)"
import = "Importer un dictionnaire …"
imported = "Dictionnaire « {code} » importé."
import_failed = "Échec de l’importation : {error}"
no_pair = "Aucune paire .aff/.dic n’a été trouvée dans le paquet."
too_large = "Un fichier dépasse 50 Mo."
no_storage = "Sans dossier de paramètres, aucun dictionnaire ne peut être importé."
about = "Dictionnaires : allemand (igerman98, GPL), anglais (SCOWL), français (Grammalecte, MPL 2.0)"
```

- [ ] **Step 2: Fehlschlagende Tests.** In `spell.rs`:

```rust
#[test]
fn import_xpi_and_pair() {
    // temp dir d; Zip in d/t.xpi mit manifest.json {"dictionaries":{"xx-TEST":"dictionaries/xx.dic"}},
    // dictionaries/xx.aff ("SET ISO8859-1\n"), dictionaries/xx.dic ("1\nGr\xfc\xdfe\n" als Bytes).
    // import(&d.join("t.xpi"), &d) == Ok("xx-TEST"); d/dictionaries/xx-TEST.dic ist UTF-8 "1\nGrüße\n".
    // Speller::new(Some(d)).languages() enthält "xx-TEST"; wait_ready; correct("xx-TEST","Grüße") == Some(true).
    // Paar: d/nl_NL.aff + d/nl_NL.dic → import(&d.join("nl_NL.aff"), &d) == Ok("nl-NL").
    // Nur d/a.aff ohne .dic → Err(NoPair). Zip ohne .dic → Err(NoPair).
}
```

In `src/tests.rs`:

```rust
#[test]
fn spell_menu_replaces_adds_and_ignores() {
    let mut r = Rig::new();
    r.app.speller.insert_dictionary("xx-TEST", spellbook::Dictionary::new("SET UTF-8\nTRY elt\n", "2\nHallo\nWelt\n").unwrap());
    r.app.cur_doc_mut().spell_lang = Some("xx-TEST".into());
    r.set_text("Hallo Wellt");
    r.frames(3);
    r.app.open_spell_menu_at(8);
    let m = r.app.spell_menu.as_ref().unwrap();
    assert_eq!((m.start, m.end, m.word.as_str()), (6, 11, "Wellt"));
    assert!(m.suggestions.iter().any(|s| s == "Welt"));
    let id = r.app.cur_id();
    r.act(Action::SpellReplace { doc: id, start: 6, end: 11, word: "Wellt".into(), with: "Welt".into() });
    assert_eq!(r.text(), "Hallo Welt");
    r.key(Key::Z, Modifiers::CTRL);
    assert_eq!(r.text(), "Hallo Wellt", "ein Rückgängig-Schritt");
    r.act(Action::SpellIgnore("Wellt".into()));
    r.frames(2);
    assert!(r.app.speller.marks(id).is_empty());
}
#[test]
fn spell_replace_respects_read_only() {
    // Wie oben bis zum Menü; ToggleReadOnly; SpellReplace → Text "Hallo Wellt", Dialog::Message "schreibgeschützt".
    // Text vorher geändert (slice != word) → SpellReplace tut nichts.
}
```

- [ ] **Step 3: Tests laufen lassen.** Run: `cargo test import_xpi spell_menu spell_replace`. Expected: FAIL.
- [ ] **Step 4: Umsetzen.** Das Menü Dokument bekommt im Untermenü „Sprache der Rechtschreibung“ nach einem Trenner `mi(ui, p, &t!("spell.import"), "", Action::ImportDictionary)`. Das Info-Fenster bekommt nach `about.license` die Zeile `RichText::new(t!("spell.about")).small()` mit `hyperlink_to(t!("about.license_text"), format!("{}/tree/main/assets/dictionaries", REPO_URL))`.
- [ ] **Step 5: Tests laufen lassen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS.
- [ ] **Step 6: Commit** (`"Rechtschreibung: Vorschläge, eigene Wortliste, Wörterbücher importieren"` + Co-Authored-By-Zeile)

---

### Task 11: Dokumentation und Bildschirmfoto-Zustände

**Files:**
- Modify: `README.md`, `README.de.md`, `README.fr.md` (Abschnitt Features und neuer Abschnitt Dictionaries/Wörterbücher/Dictionnaires), `src/app.rs` (`apply_test_state`), `packaging/windows/quillpad.iss` und `packaging/linux/*` (nur falls sie Lizenzdateien auflisten: die drei Lizenztexte der Wörterbücher mitliefern), `docs/screenshots/`
- Test: `src/tests.rs`

**Interfaces:**
- Consumes: alle vorherigen Tasks.
- Produces: die Zustände `compare` (zwei eingebaute Beispieltexte mit Unterschieden, Vergleich gestartet, Ergebnis synchron berechnet), `mdpreview` (eingebautes Markdown-Beispiel mit Überschrift, Liste, Code, Link; Vorschau an), `spell` (Klartext mit zwei Tippfehlern, Sprache passend zu `lang=`; vor dem Bild `wait_ready`), `keys` (Kürzelfenster, eine Zeile in Aufnahme) und `format` (JSON-Beispiel, Fehlermeldung offen).

> **Festlegung des Planers 17:** Für Bildschirmfotos wartet der Zustand `compare` synchron auf das Ergebnis (`diff_lines` direkt aufrufen) und `spell` auf das Wörterbuch (`wait_ready`, 30 s). So entsteht das Bild nach 120 Bildern sicher mit Markierungen.

- [ ] **Step 1: Fehlschlagender Test:**

```rust
#[test]
fn new_screenshot_states_build_without_panic() {
    for s in ["compare", "mdpreview", "spell,lang=en", "keys", "format"] {
        let mut r = Rig::new();
        r.app.apply_test_state(s);
        r.frames(5);
    }
    let mut r = Rig::new();
    r.app.apply_test_state("compare");
    r.frames(3);
    assert!(r.app.diff_status().is_some());
}
```

- [ ] **Step 2: Test laufen lassen.** Run: `cargo test new_screenshot_states`. Expected: FAIL.
- [ ] **Step 3: Zustände umsetzen.** Sie bauen auf `drop_blank_tab`/`alloc_doc` wie `tablestats` auf.
- [ ] **Step 4: README ergänzen** (je Sprache, Stil der vorhandenen Liste). Fünf neue Punkte:
  - Geschlossene Tabs wieder öffnen.
  - JSON/XML formatieren und prüfen sowie Base64/URL/HTML kodieren.
  - Zwei Dateien nebeneinander vergleichen; Markdown-Vorschau.
  - Rechtschreibprüfung für Deutsch, Englisch, Französisch, weitere als Thunderbird-Wörterbuch importierbar.
  - Tastenkürzel anpassen, automatisch speichern.

  Dazu ein Abschnitt „Dictionaries / Wörterbücher / Dictionnaires“ mit Herkunft und Lizenz je Wörterbuch und dem Hinweis auf `assets/dictionaries/`.
- [ ] **Step 5: Bilder erzeugen** (release bauen, dann je Sprache):

```bash
cargo build --release
for l in de en fr; do
  target/release/quillpad --screenshot docs/screenshots/$l-compare.png --state lang=$l,compare
  target/release/quillpad --screenshot docs/screenshots/$l-spell.png --state lang=$l,spell
done
```

Expected: Jeder Aufruf endet mit Code 0, sechs PNG-Dateien entstehen. Jedes Bild mit dem Read-Werkzeug ansehen: Markierungen sichtbar, nichts abgeschnitten. Im README unter dem CSV-Bild einbinden.
- [ ] **Step 6: Alles prüfen.** Run: `cargo test` und `cargo clippy --all-targets`. Expected: PASS, Zahl der Warnungen wie zu Beginn.
- [ ] **Step 7: Commit** (`"Doku: neue Funktionen im README, Bildschirmfotos für Vergleich und Rechtschreibung"` + Co-Authored-By-Zeile)

---

## Selbstprüfung (erledigt)

- **Abdeckung der Spezifikation:**
  - 2 → Task 1, 6 → Task 2, 3 → Task 3, 7 → Task 4, 8 → Task 5, 5 → Task 6, 4 → Task 7, 10 → Tasks 8–10.
  - Globale Vorgaben: Texte über `features.toml`, Rückgängig über `ReplaceRange`, Farben über `Palette`/`theme.rs` mit Tests, Lizenzen in den Global Constraints.
  - Anti-Ziele: Autospeichern überschreibt nichts, was außen geändert wurde (Task 4). Prüfen und Vergleichen bremsen nicht (Zeilencache und Budget, Hintergrund-Thread). „Zurücksetzen“ hilft immer (Task 5).
- **Typen:**
  - `Cmd::ReplaceRange`, `TransformError`, `transform_selection` und `indent_unit` werden in Task 2 eingeführt und in Task 3 und 10 benutzt.
  - `Decor` entsteht in Task 7 und wird in Task 9 um `squiggles` ergänzt.
  - `Speller` entsteht in Task 8 und wird in 9/10 erweitert (`check_visible`, `marks`, `bad_word_at`, `refresh_languages`).
  - Kürzel-Kennungen = Standardkombination (Task 5). Die später eingetragenen Kürzel aus Task 6/7 sind damit automatisch anpassbar.
