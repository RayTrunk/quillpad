//! Rechtschreibprüfung: Hunspell-Wörterbücher laden, Wörter zerlegen, prüfen, vorschlagen.
//! Geladen wird beim ersten Bedarf in einem Hintergrund-Thread; die Oberfläche wartet nie.
//! Geprüft werden nur die sichtbaren Zeilen, mit Zeitbudget und Zeilencache.

use crate::doc::{DocId, Document};
use crate::i18n::Lang;
use spellbook::Dictionary;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Mitgelieferte Wörterbücher (Sprachcodes).
pub const BUILTIN: [&str; 3] = ["de-DE", "en-US", "fr-FR"];

/// Ab so vielen Einträgen wird der Wortcache einer Sprache geleert.
const CACHE_LIMIT: usize = 50_000;
/// Ab so vielen Einträgen wird der Zeilencache eines Dokuments geleert.
const LINE_CACHE_LIMIT: usize = 20_000;
/// Längere Zeilen werden nicht geprüft (wie bei der Färbung).
const MAX_LINE: usize = 20_000;

/// Ob die Rechtschreibung in diesem Dokument prüft: von Hand geschaltet, sonst nur in
/// Klartext und Markdown. Große Dateien nie.
pub fn spell_enabled(d: &Document) -> bool {
    !d.large && d.spell.unwrap_or(d.csv.is_none() && matches!(d.hl.language.as_deref(), None | Some("Markdown")))
}

/// Sprache der Rechtschreibung eines Dokuments: von Hand gewählt, sonst die der Oberfläche.
pub fn doc_code(d: &Document) -> String {
    d.spell_lang.clone().unwrap_or_else(|| default_code(crate::i18n::lang()).to_string())
}

/// Ergebnisse je Zeile eines Dokuments, gültig für eine Sprache und einen Stand der Wortlisten.
struct LineCache {
    code: String,
    epoch: u64,
    /// Hash aus Zeilentext und geprüften Bereichen -> Fehlerstellen (Zeichen in der Zeile).
    lines: HashMap<u64, Vec<(usize, usize)>>,
    /// Fehlerstellen der zuletzt geprüften sichtbaren Zeilen (absolute Zeichenindizes).
    marks: Vec<(usize, usize)>,
}

/// `.aff` und `.dic` eines mitgelieferten Wörterbuchs (UTF-8).
fn builtin_files(code: &str) -> Option<(&'static [u8], &'static [u8])> {
    match code {
        "de-DE" => Some((
            include_bytes!("../assets/dictionaries/de-DE/de_DE_frami.aff"),
            include_bytes!("../assets/dictionaries/de-DE/de_DE_frami.dic"),
        )),
        "en-US" => Some((
            include_bytes!("../assets/dictionaries/en-US/en_US.aff"),
            include_bytes!("../assets/dictionaries/en-US/en_US.dic"),
        )),
        "fr-FR" => Some((
            include_bytes!("../assets/dictionaries/fr-FR/fr.aff"),
            include_bytes!("../assets/dictionaries/fr-FR/fr.dic"),
        )),
        _ => None,
    }
}

pub fn default_code(l: Lang) -> &'static str {
    match l {
        Lang::De => "de-DE",
        Lang::En => "en-US",
        Lang::Fr => "fr-FR",
    }
}

/// `de_DE` wird zu `de-DE`.
pub fn normalize_code(s: &str) -> String {
    s.trim().replace('_', "-")
}

/// Wandelt den Inhalt einer Hunspell-Datei nach UTF-8. Die Zeichenkodierung steht in der
/// `SET`-Zeile der `.aff` (bei einer `.dic` übergibt man diese als `set_from_aff`). Eine
/// `SET`-Zeile im Ergebnis lautet immer `SET UTF-8`.
pub fn to_utf8(aff_or_dic: &[u8], set_from_aff: Option<&[u8]>) -> String {
    let src = set_from_aff.unwrap_or(aff_or_dic);
    let enc = set_label(src)
        .and_then(|l| {
            let l = l.to_ascii_lowercase();
            let l = l.strip_prefix("microsoft-").unwrap_or(&l).to_string();
            encoding_rs::Encoding::for_label(l.as_bytes())
        })
        .unwrap_or(encoding_rs::UTF_8);
    let (text, _) = enc.decode_with_bom_removal(aff_or_dic);
    let mut out = String::with_capacity(text.len());
    let mut replaced = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if !replaced && (t.starts_with("SET ") || t.starts_with("SET\t")) {
            replaced = true;
            out.push_str("SET UTF-8");
            out.push_str(&line[line.trim_end_matches(['\r', '\n']).len()..]);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Das Wort hinter `SET` in der ersten passenden Zeile.
fn set_label(aff: &[u8]) -> Option<String> {
    aff.split(|&b| b == b'\n').find_map(|line| {
        let line = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line);
        let line = line.trim_ascii();
        let rest = line.strip_prefix(b"SET")?;
        if !rest.first()?.is_ascii_whitespace() {
            return None;
        }
        Some(String::from_utf8_lossy(rest.trim_ascii()).into_owned())
    })
}

fn is_joiner(c: char) -> bool {
    matches!(c, '\'' | '’' | '-')
}

/// Zeichenbereiche `(von, bis)` (bis ausgeschlossen) der zu prüfenden Wörter einer Zeile.
pub fn words(line: &str) -> Vec<(usize, usize)> {
    let cs: Vec<char> = line.chars().collect();
    let n = cs.len();
    // Stücke zwischen Leerraum, die wie URL oder E-Mail aussehen, überspringen.
    let mut skip = vec![false; n];
    let mut i = 0;
    while i < n {
        if cs[i].is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && !cs[i].is_whitespace() {
            i += 1;
        }
        let piece: String = cs[start..i].iter().collect();
        if piece.contains("://") || piece.contains('@') {
            skip[start..i].iter_mut().for_each(|s| *s = true);
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if !cs[i].is_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        while i < n {
            let joined = is_joiner(cs[i]) && i + 1 < n && cs[i + 1].is_alphabetic() && i > start;
            if !cs[i].is_alphabetic() && !joined {
                break;
            }
            i += 1;
        }
        let end = i;
        let glued = |c: Option<&char>| c.is_some_and(|c| c.is_numeric() || *c == '_');
        let before = start.checked_sub(1).and_then(|k| cs.get(k));
        if skip[start] || glued(before) || glued(cs.get(end)) || end - start < 2 {
            continue;
        }
        let camel = cs[start..end].windows(2).any(|w| w[0].is_lowercase() && w[1].is_uppercase());
        if !camel {
            out.push((start, end));
        }
    }
    out
}

enum Slot {
    Loading(Receiver<Option<Dictionary>>),
    Ready(Arc<Dictionary>),
    Failed,
}

pub struct Speller {
    user_dir: Option<PathBuf>,
    slots: HashMap<String, Slot>,
    /// Importierte Wörterbücher: Code -> (.aff, .dic).
    imported: HashMap<String, (PathBuf, PathBuf)>,
    personal: Vec<String>,
    ignored: HashSet<String>,
    caches: HashMap<String, HashMap<String, bool>>,
    lines: HashMap<DocId, LineCache>,
    /// Zählt jede Änderung an Wortliste und Ignorierliste; Zeilencaches vergleichen damit.
    pub epoch: u64,
}

impl Speller {
    pub fn new(user_dir: Option<PathBuf>) -> Speller {
        let mut s = Speller {
            user_dir,
            slots: HashMap::new(),
            imported: HashMap::new(),
            personal: Vec::new(),
            ignored: HashSet::new(),
            caches: HashMap::new(),
            lines: HashMap::new(),
            epoch: 0,
        };
        if let Some(dir) = s.dict_dir() {
            s.personal = std::fs::read_to_string(dir.join("personal.txt"))
                .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                .unwrap_or_default();
            s.imported = scan_imported(&dir);
        }
        s
    }

    fn dict_dir(&self) -> Option<PathBuf> {
        self.user_dir.as_ref().map(|d| d.join("dictionaries"))
    }

    /// Mitgelieferte Sprachen, dann importierte, sortiert.
    pub fn languages(&self) -> Vec<String> {
        let mut extra: Vec<String> = self.imported.keys().filter(|k| !BUILTIN.contains(&k.as_str())).cloned().collect();
        extra.sort();
        BUILTIN.iter().map(|s| s.to_string()).chain(extra).collect()
    }

    /// Setzt ein fertiges Wörterbuch ein (Tests und Import).
    #[cfg_attr(not(test), allow(dead_code))] // Import folgt mit Task 10.
    pub fn insert_dictionary(&mut self, code: &str, d: Dictionary) {
        let mut arc = Arc::new(d);
        self.apply_personal(&mut arc);
        self.slots.insert(code.to_string(), Slot::Ready(arc));
        self.caches.remove(code);
        // Ein ersetztes Wörterbuch macht die Zeilencaches ungültig.
        self.epoch += 1;
    }

    fn apply_personal(&self, d: &mut Arc<Dictionary>) {
        if let Some(d) = Arc::get_mut(d) {
            for w in &self.personal {
                let _ = d.add(w);
            }
        }
    }

    /// Wahr, sobald das Wörterbuch geladen ist; startet das Laden bei Bedarf.
    pub fn ready(&mut self, code: &str) -> bool {
        match self.slots.get(code) {
            Some(Slot::Ready(_)) => return true,
            Some(Slot::Failed) => return false,
            Some(Slot::Loading(rx)) => {
                let got = match rx.try_recv() {
                    Ok(d) => d,
                    Err(std::sync::mpsc::TryRecvError::Empty) => return false,
                    Err(_) => None,
                };
                let slot = match got {
                    Some(d) => {
                        let mut arc = Arc::new(d);
                        self.apply_personal(&mut arc);
                        Slot::Ready(arc)
                    }
                    None => Slot::Failed,
                };
                let ok = matches!(slot, Slot::Ready(_));
                self.slots.insert(code.to_string(), slot);
                return ok;
            }
            None => {}
        }
        let (tx, rx) = channel();
        let loader: Option<Box<dyn FnOnce() -> Option<Dictionary> + Send>> = if let Some((aff, dic)) = builtin_files(code) {
            Some(Box::new(move || load(aff, dic)))
        } else if let Some((aff, dic)) = self.imported.get(code).cloned() {
            Some(Box::new(move || {
                let aff = std::fs::read(aff).ok()?;
                let dic = std::fs::read(dic).ok()?;
                load(&aff, &dic)
            }))
        } else {
            None
        };
        match loader {
            Some(f) => {
                std::thread::spawn(move || {
                    let _ = tx.send(f());
                });
                self.slots.insert(code.to_string(), Slot::Loading(rx));
            }
            None => {
                self.slots.insert(code.to_string(), Slot::Failed);
            }
        }
        false
    }

    /// Wartet höchstens `timeout`, bis das Wörterbuch geladen ist (für Tests).
    #[cfg(test)]
    pub fn wait_ready(&mut self, code: &str, timeout: Duration) -> bool {
        let t0 = Instant::now();
        loop {
            if self.ready(code) {
                return true;
            }
            if matches!(self.slots.get(code), Some(Slot::Failed)) || t0.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// `None`, solange das Wörterbuch noch lädt. Ein Wörterbuch, das sich nicht laden lässt,
    /// beanstandet nichts.
    pub fn correct(&mut self, code: &str, word: &str) -> Option<bool> {
        if !self.ready(code) {
            return if matches!(self.slots.get(code), Some(Slot::Failed)) { Some(true) } else { None };
        }
        if self.ignored.contains(word) {
            return Some(true);
        }
        if let Some(&v) = self.caches.get(code).and_then(|c| c.get(word)) {
            return Some(v);
        }
        let Some(Slot::Ready(d)) = self.slots.get(code) else { return None };
        let mut ok = d.check(word);
        if !ok && word.contains('’') {
            ok = d.check(&word.replace('’', "'"));
        }
        let cache = self.caches.entry(code.to_string()).or_default();
        if cache.len() >= CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(word.to_string(), ok);
        Some(ok)
    }

    /// Bis zu `max` Vorschläge; leer, solange das Wörterbuch nicht bereit ist.
    #[cfg_attr(not(test), allow(dead_code))] // Kontextmenü folgt mit Task 10.
    pub fn suggest(&mut self, code: &str, word: &str, max: usize) -> Vec<String> {
        if !self.ready(code) {
            return Vec::new();
        }
        let Some(Slot::Ready(d)) = self.slots.get(code) else { return Vec::new() };
        let mut out = Vec::new();
        d.suggest(word, &mut out);
        let mut seen = HashSet::new();
        out.retain(|s| seen.insert(s.clone()));
        out.truncate(max);
        out
    }

    /// Nimmt ein Wort dauerhaft in die persönliche Wortliste auf.
    #[cfg_attr(not(test), allow(dead_code))] // Kontextmenü folgt mit Task 10.
    pub fn add_personal(&mut self, word: &str) {
        let word = word.trim();
        if word.is_empty() || word.contains(|c: char| c == '/' || c.is_whitespace()) {
            return;
        }
        if !self.personal.iter().any(|w| w == word) {
            self.personal.push(word.to_string());
            for slot in self.slots.values_mut() {
                if let Slot::Ready(d) = slot {
                    if let Some(d) = Arc::get_mut(d) {
                        let _ = d.add(word);
                    }
                }
            }
            self.save_personal();
        }
        self.caches.clear();
        self.epoch += 1;
    }

    /// Gilt nur für diese Sitzung.
    #[cfg_attr(not(test), allow(dead_code))] // Kontextmenü folgt mit Task 10.
    pub fn ignore(&mut self, word: &str) {
        self.ignored.insert(word.to_string());
        self.caches.clear();
        self.epoch += 1;
    }

    /// Prüft die Zeilen `lines` von `d` und merkt sich die Fehlerstellen für `marks`.
    /// Ohne Sprache und in Markdown zählt die ganze Zeile, sonst nur Kommentare und
    /// Zeichenketten aus der Färbung. Bereits geprüfte Zeilen kommen aus dem Cache, neue
    /// nur, solange `budget` reicht. false = noch nicht alles geprüft (Wörterbuch lädt,
    /// Färbung fehlt oder Zeit um), später weiter.
    pub fn check_visible(&mut self, d: &Document, code: &str, lines: Range<usize>, budget: Duration) -> bool {
        let t0 = Instant::now();
        let ready = self.ready(code);
        if !ready && matches!(self.slots.get(code), Some(Slot::Failed)) {
            // Ein Wörterbuch, das sich nicht laden lässt, beanstandet nichts und ist fertig.
            self.lines.remove(&d.id);
            return true;
        }
        let epoch = self.epoch;
        let mut cache = self
            .lines
            .remove(&d.id)
            .filter(|c| c.code == code && c.epoch == epoch)
            .unwrap_or_else(|| LineCache { code: code.to_string(), epoch, lines: HashMap::new(), marks: Vec::new() });
        if cache.lines.len() > LINE_CACHE_LIMIT {
            cache.lines.clear();
        }
        // Ohne Färbung nach Sprache (keine, Markdown oder unbekannt) zählt die ganze Zeile.
        let whole = d.hl.language.as_deref() == Some("Markdown") || !d.hl.has_syntax();
        let total = d.lines();
        let mut done = true;
        let mut marks = Vec::new();
        for l in lines.start.min(total)..lines.end.min(total) {
            let line = d.text.line(l);
            if line.len_chars() > MAX_LINE {
                continue;
            }
            let mut cs: Vec<char> = line.chars().collect();
            while cs.last().is_some_and(|c| *c == '\n' || *c == '\r') {
                cs.pop();
            }
            let segments = if whole {
                std::iter::once(0..cs.len()).collect()
            } else {
                let Some(spans) = d.hl.spans(l) else {
                    done = false;
                    continue;
                };
                prose_segments(&spans, cs.len())
            };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            cs.hash(&mut h);
            segments.hash(&mut h);
            let key = h.finish();
            let start = d.text.line_to_char(l);
            if let Some(found) = cache.lines.get(&key) {
                marks.extend(found.iter().map(|(a, b)| (start + a, start + b)));
                continue;
            }
            if !ready || t0.elapsed() > budget {
                done = false;
                continue;
            }
            match self.check_line(code, &cs, &segments) {
                Some(found) => {
                    marks.extend(found.iter().map(|(a, b)| (start + a, start + b)));
                    cache.lines.insert(key, found);
                }
                None => done = false,
            }
        }
        cache.marks = marks;
        if self.lines.len() >= 64 {
            self.lines.clear();
        }
        self.lines.insert(d.id, cache);
        done
    }

    /// Vergisst den Zeilencache eines geschlossenen Dokuments.
    pub fn forget(&mut self, doc: DocId) {
        self.lines.remove(&doc);
    }

    /// Fehlerstellen der zuletzt mit `check_visible` geprüften Zeilen (absolute Zeichenindizes).
    pub fn marks(&self, doc: DocId) -> Vec<(usize, usize)> {
        self.lines.get(&doc).map(|c| c.marks.clone()).unwrap_or_default()
    }

    /// Unbekannte Wörter in den Bereichen `segments` der Zeile; None, solange ein Wort offen bleibt.
    fn check_line(&mut self, code: &str, cs: &[char], segments: &[Range<usize>]) -> Option<Vec<(usize, usize)>> {
        let mut out = Vec::new();
        for seg in segments {
            let text: String = cs[seg.clone()].iter().collect();
            for (a, b) in words(&text) {
                let word: String = cs[seg.start + a..seg.start + b].iter().collect();
                if !self.correct(code, &word)? {
                    out.push((seg.start + a, seg.start + b));
                }
            }
        }
        Some(out)
    }

    #[cfg_attr(not(test), allow(dead_code))] // Kontextmenü folgt mit Task 10.
    fn save_personal(&self) {
        let Some(dir) = self.dict_dir() else { return };
        let _ = std::fs::create_dir_all(&dir);
        let mut text = self.personal.join("\n");
        text.push('\n');
        let _ = std::fs::write(dir.join("personal.txt"), text);
    }
}

/// Zusammenhängende Bereiche mit `prose` (Zeichen in der Zeile, höchstens bis `len`).
fn prose_segments(spans: &[crate::highlight::Span], len: usize) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut i = 0;
    for s in spans {
        let end = (i + s.chars as usize).min(len);
        if s.prose && i < end {
            match out.last_mut() {
                Some(last) if last.end == i => last.end = end,
                _ => out.push(i..end),
            }
        }
        i = end;
    }
    out
}

/// Liest `.aff`/`.dic` (beliebige Kodierung) und baut das Wörterbuch.
fn load(aff: &[u8], dic: &[u8]) -> Option<Dictionary> {
    let a = to_utf8(aff, None);
    let d = to_utf8(dic, Some(aff));
    Dictionary::new(&a, &d).ok()
}

/// Importierte Wörterbücher: jede `.aff` mit gleichnamiger `.dic`.
fn scan_imported(dir: &Path) -> HashMap<String, (PathBuf, PathBuf)> {
    let mut out = HashMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("aff") {
            continue;
        }
        let dic = p.with_extension("dic");
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        if dic.is_file() {
            out.insert(normalize_code(stem), (p.clone(), dic));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let got: Vec<&str> = words(l)
            .iter()
            .map(|(a, b)| &l[l.char_indices().nth(*a).unwrap().0..l.char_indices().nth(*b).map_or(l.len(), |c| c.0)])
            .collect();
        assert_eq!(got, vec!["Hallo", "Welt", "l'été", "Nord-Süd"]);
    }

    #[test]
    fn words_keep_joiners_only_between_letters() {
        let l = "'quoted' -dash- it’s";
        let got: Vec<(usize, usize)> = words(l);
        assert_eq!(got, vec![(1, 7), (10, 14), (16, 20)]);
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
        let d = std::env::temp_dir().join(format!("quillpad-spell-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Speller::new(Some(d.clone())).add_personal("Quillpad");
        assert_eq!(std::fs::read_to_string(d.join("dictionaries/personal.txt")).unwrap(), "Quillpad\n");
        let mut s = Speller::new(Some(d.clone()));
        s.insert_dictionary("xx-TEST", spellbook::Dictionary::new(AFF, DIC).unwrap());
        assert_eq!(s.correct("xx-TEST", "Quillpad"), Some(true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn imported_dictionaries_are_listed_and_load() {
        let d = std::env::temp_dir().join(format!("quillpad-spell-imp-{}", std::process::id()));
        let dd = d.join("dictionaries");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&dd).unwrap();
        std::fs::write(dd.join("xx_YY.aff"), "SET ISO8859-1\n").unwrap();
        std::fs::write(dd.join("xx_YY.dic"), b"1\nGr\xfc\xdfe\n").unwrap();
        std::fs::write(dd.join("lonely.aff"), "SET UTF-8\n").unwrap();
        let mut s = Speller::new(Some(d.clone()));
        assert_eq!(s.languages(), vec!["de-DE", "en-US", "fr-FR", "xx-YY"]);
        assert!(s.wait_ready("xx-YY", Duration::from_secs(10)));
        assert_eq!(s.correct("xx-YY", "Grüße"), Some(true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unknown_language_flags_nothing() {
        let mut s = Speller::new(None);
        assert_eq!(s.correct("zz-ZZ", "qwxyz"), Some(true));
    }

    #[test]
    fn builtin_dictionaries_load() {
        let mut s = Speller::new(None);
        for (code, good, bad) in [("en-US", "colour", "colur"), ("de-DE", "Haus", "Hauss"), ("fr-FR", "maison", "maisonn")] {
            assert!(s.wait_ready(code, Duration::from_secs(30)), "{code}");
            assert_eq!(s.correct(code, bad), Some(false), "{code} {bad}");
            let good = if code == "en-US" { "color" } else { good };
            assert_eq!(s.correct(code, good), Some(true), "{code} {good}");
        }
    }

    #[test]
    fn legacy_encodings_become_utf8() {
        assert_eq!(to_utf8(b"SET ISO8859-1\nTRY \xe4\n", None), "SET UTF-8\nTRY ä\n");
        assert_eq!(to_utf8(b"1\nGr\xfc\xdfe\n", Some(b"SET ISO8859-1\n")), "1\nGrüße\n");
        assert_eq!(normalize_code("de_DE"), "de-DE");
        assert_eq!(default_code(Lang::De), "de-DE");
    }

    fn plain_doc(text: &str) -> crate::doc::Document {
        crate::doc::Document::new(1, "a".into(), text, crate::fileio::Enc::Utf8, crate::fileio::Eol::Lf)
    }

    #[test]
    fn marks_cover_only_unknown_words() {
        let mut s = tiny();
        let mut d = plain_doc("Hallo Wellt\nTest Fehlr");
        assert!(s.check_visible(&d, "xx-TEST", 0..2, Duration::from_secs(1)));
        assert_eq!(s.marks(d.id), vec![(6, 11), (17, 22)]);
        d.text = ropey::Rope::from_str("Hallo Welt\nTest Fehlr");
        assert!(s.check_visible(&d, "xx-TEST", 0..2, Duration::from_secs(1)));
        assert_eq!(s.marks(d.id), vec![(16, 21)]);
    }

    #[test]
    fn code_docs_check_only_comments_and_strings() {
        let mut s = tiny();
        let mut d = plain_doc("let wrongg = 1; // Fehlr\n");
        d.hl.set_language(Some("Rust".into()));
        assert!(!s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)), "ohne Färbung nicht fertig");
        assert!(d.hl.ensure(&d.text, 0, 1, Duration::from_secs(5)));
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert_eq!(s.marks(d.id), vec![(19, 24)]);
    }

    #[test]
    fn personal_words_invalidate_the_line_cache() {
        let mut s = tiny();
        let d = plain_doc("Hallo Wellt");
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert_eq!(s.marks(d.id), vec![(6, 11)]);
        s.ignore("Wellt");
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert!(s.marks(d.id).is_empty());
    }

    #[test]
    fn failed_dictionary_is_done_and_flags_nothing() {
        let mut s = Speller::new(None);
        let d = plain_doc("Hallo Wellt");
        for _ in 0..3 {
            assert!(s.check_visible(&d, "zz-ZZ", 0..1, Duration::from_secs(1)));
        }
        assert!(s.marks(d.id).is_empty());
    }

    #[test]
    fn unknown_syntax_checks_the_whole_line() {
        let mut s = tiny();
        let mut d = plain_doc("Hallo Wellt");
        d.hl.set_language(Some("Gibt es nicht".into()));
        d.spell = Some(true);
        assert!(d.hl.ensure(&d.text, 0, 1, Duration::from_secs(1)));
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert_eq!(s.marks(d.id), vec![(6, 11)]);
    }

    #[test]
    fn escapes_in_strings_are_not_glued_to_words() {
        let mut s = Speller::new(None);
        s.insert_dictionary("xx-TEST", spellbook::Dictionary::new(AFF, "2\nZeile\nneue\n").unwrap());
        let mut d = plain_doc("let s = \"Zeile\\nneue\";\n");
        d.hl.set_language(Some("Rust".into()));
        assert!(d.hl.ensure(&d.text, 0, 1, Duration::from_secs(5)));
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert!(s.marks(d.id).is_empty(), "{:?}", s.marks(d.id));
    }

    #[test]
    fn replacing_a_dictionary_and_closing_reset_the_line_cache() {
        let mut s = tiny();
        let d = plain_doc("Hallo Wellt");
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert_eq!(s.marks(d.id), vec![(6, 11)]);
        s.insert_dictionary("xx-TEST", spellbook::Dictionary::new(AFF, "2\nHallo\nWellt\n").unwrap());
        assert!(s.check_visible(&d, "xx-TEST", 0..1, Duration::from_secs(1)));
        assert!(s.marks(d.id).is_empty());
        s.forget(d.id);
        assert!(s.lines.is_empty());
    }

    #[test]
    fn spell_is_on_for_prose_and_off_for_code_csv_and_large() {
        let mut d = plain_doc("x");
        assert!(spell_enabled(&d));
        d.hl.set_language(Some("Markdown".into()));
        assert!(spell_enabled(&d));
        d.hl.set_language(Some("Rust".into()));
        assert!(!spell_enabled(&d));
        d.spell = Some(true);
        assert!(spell_enabled(&d));
        d.large = true;
        assert!(!spell_enabled(&d));
    }
}
