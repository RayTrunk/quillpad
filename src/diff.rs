//! Zwei Dokumente zeilenweise vergleichen: Abschnitte, Zuordnung der Zeilen fürs gemeinsame
//! Scrollen, Wortunterschiede in geänderten Zeilen und der Zustand eines laufenden Vergleichs.
//! Gerechnet wird im Hintergrund mit einer Frist; danach liefert `similar` ein gröberes, aber
//! gültiges Ergebnis.

use crate::doc::DocId;
use ropey::Rope;
use similar::{Algorithm, DiffOp};
use std::ops::Range;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Rechenfrist für einen Vergleich.
pub const DEADLINE: Duration = Duration::from_secs(2);
/// Nach einer Änderung wird erst neu gerechnet, wenn beide Dokumente so lange ruhen.
pub const EDIT_PAUSE: Duration = Duration::from_millis(300);
/// Frist für die Wortunterschiede eines Zeilenpaars.
const WORD_DEADLINE: Duration = Duration::from_millis(20);
/// Längere Zeilen (in Zeichen) bekommen keine Wortunterschiede.
pub const WORD_DIFF_MAX_CHARS: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunkKind {
    Equal,
    Removed,
    Added,
    Changed,
}

/// Ein Abschnitt; `left` und `right` sind Zeilenbereiche (ab 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub kind: HunkKind,
    pub left: Range<usize>,
    pub right: Range<usize>,
}

/// Zeilen beider Texte vergleichen (Zeilen ohne `\n`).
pub fn diff_lines(left: &str, right: &str, deadline: Instant) -> Vec<Hunk> {
    let a: Vec<&str> = left.split('\n').collect();
    let b: Vec<&str> = right.split('\n').collect();
    similar::capture_diff_slices_deadline(Algorithm::Patience, &a, &b, Some(deadline))
        .iter()
        .map(|op| {
            let kind = match op {
                DiffOp::Equal { .. } => HunkKind::Equal,
                DiffOp::Delete { .. } => HunkKind::Removed,
                DiffOp::Insert { .. } => HunkKind::Added,
                DiffOp::Replace { .. } => HunkKind::Changed,
            };
            Hunk { kind, left: op.old_range(), right: op.new_range() }
        })
        .collect()
}

/// Indizes der Abschnitte, die nicht gleich sind.
pub fn changes(h: &[Hunk]) -> Vec<usize> {
    h.iter().enumerate().filter(|(_, h)| h.kind != HunkKind::Equal).map(|(i, _)| i).collect()
}

/// Zeile (mit Bruchteil) der einen Seite auf die zugehörige Zeile der anderen Seite abbilden.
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
    let (se, de) = hunks.last().map_or((0, 0), |h| {
        let (s, d) = side(h);
        (s.end, d.end)
    });
    de as f64 + (line - se as f64).max(0.0)
}

/// Zeichenbereiche geänderter Wörter: (links, rechts).
pub type WordRanges = (Vec<Range<usize>>, Vec<Range<usize>>);

/// Geänderte Wörter zweier Zeilen als Zeichenbereiche (links, rechts). Nach kurzer Frist wird
/// das Ergebnis gröber; zu lange Zeilen bleiben ohne Wortunterschiede.
pub fn word_changes(a: &str, b: &str) -> WordRanges {
    if a.chars().count().max(b.chars().count()) > WORD_DIFF_MAX_CHARS {
        return (Vec::new(), Vec::new());
    }
    let d = similar::TextDiff::configure().deadline(Instant::now() + WORD_DEADLINE).diff_words(a, b);
    let starts = |it: &mut dyn Iterator<Item = &str>| {
        let mut v = vec![0];
        for s in it {
            v.push(v.last().copied().unwrap_or(0) + s.chars().count());
        }
        v
    };
    let (sa, sb) = (starts(&mut d.iter_old_slices()), starts(&mut d.iter_new_slices()));
    let (mut ra, mut rb): (Vec<Range<usize>>, Vec<Range<usize>>) = (Vec::new(), Vec::new());
    let push = |out: &mut Vec<Range<usize>>, r: Range<usize>| {
        if r.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(last) if last.end == r.start => last.end = r.end,
            _ => out.push(r),
        }
    };
    for op in d.ops() {
        if matches!(op, DiffOp::Equal { .. }) {
            continue;
        }
        let (o, n) = (op.old_range(), op.new_range());
        push(&mut ra, sa[o.start]..sa[o.end]);
        push(&mut rb, sb[n.start]..sb[n.end]);
    }
    (ra, rb)
}

/// Wortunterschiede je Zeilenpaar (Zeile links, Zeile rechts).
type WordCache = HashMap<(usize, usize), WordRanges>;

/// Ergebnis eines Hintergrundauftrags: Fassungen beider Texte und die Abschnitte.
type JobResult = (u64, u64, Vec<Hunk>);

/// Ein laufender Vergleich: links Bereich 0, rechts Bereich 1.
pub struct Compare {
    pub left: DocId,
    pub right: DocId,
    /// Abschnitte des letzten Ergebnisses; leer, solange der erste Auftrag läuft.
    pub hunks: Vec<Hunk>,
    /// Fassungen (`rev`) beider Dokumente, zu denen `hunks` gehören.
    pub revs: (u64, u64),
    /// Index in `changes(&hunks)` des zuletzt angesprungenen Unterschieds.
    pub current: Option<usize>,
    /// `sync_v` vor dem Vergleich (oder wie der Nutzer es währenddessen gestellt hat); wird am
    /// Ende wiederhergestellt.
    pub sync_before: bool,
    job: Option<Receiver<JobResult>>,
    /// Wortunterschiede je Zeilenpaar (links, rechts), gültig für die Fassungen im ersten Feld.
    words: RefCell<((u64, u64), WordCache)>,
    /// Im Test: wie oft Wortunterschiede wirklich berechnet wurden.
    #[cfg(test)]
    pub word_runs: std::cell::Cell<usize>,
}

impl Compare {
    pub fn new(left: DocId, right: DocId, sync_before: bool) -> Compare {
        Compare {
            left,
            right,
            hunks: Vec::new(),
            revs: (u64::MAX, u64::MAX),
            current: None,
            sync_before,
            job: None,
            words: RefCell::default(),
            #[cfg(test)]
            word_runs: Default::default(),
        }
    }

    /// Wortunterschiede eines Zeilenpaars zu den Fassungen `revs` aus dem Zwischenspeicher.
    /// Fehlt der Eintrag, wird er berechnet, solange `budget` noch nicht abgelaufen ist
    /// (sonst `None`: im nächsten Bild weiter).
    pub fn words(&self, revs: (u64, u64), pair: (usize, usize), texts: impl FnOnce() -> (String, String), budget: Instant) -> Option<WordRanges> {
        let mut w = self.words.borrow_mut();
        if w.0 != revs {
            *w = (revs, HashMap::new());
        }
        if let Some(r) = w.1.get(&pair) {
            return Some(r.clone());
        }
        if Instant::now() >= budget {
            return None;
        }
        let (a, b) = texts();
        let r = word_changes(&a, &b);
        #[cfg(test)]
        self.word_runs.set(self.word_runs.get() + 1);
        w.1.insert(pair, r.clone());
        Some(r)
    }

    /// Liegt schon ein Ergebnis vor? (`diff_lines` liefert immer mindestens einen Abschnitt.)
    pub fn ready(&self) -> bool {
        !self.hunks.is_empty()
    }

    /// Läuft ein Auftrag?
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Muss für die Fassungen `cur` neu gerechnet werden? Solange ein Auftrag läuft, nie: es
    /// läuft höchstens einer, sein Ergebnis wird abgeholt (zu alte verworfen) und erst danach
    /// startet der nächste.
    pub fn needs_job(&self, cur: (u64, u64)) -> bool {
        self.job.is_none() && self.revs != cur
    }

    /// Neuen Auftrag starten. Die Ropes kosten beim Klonen nichts; in `String` umgewandelt wird
    /// erst im Hintergrund, nicht im Bild.
    pub fn start(&mut self, left: Rope, right: Rope, revs: (u64, u64), done: impl FnOnce() + Send + 'static) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (left, right) = (left.to_string(), right.to_string());
            let h = diff_lines(&left, &right, Instant::now() + DEADLINE);
            if tx.send((revs.0, revs.1, h)).is_ok() {
                done();
            }
        });
        self.job = Some(rx);
    }

    /// Beide Texte sofort vergleichen (Bildschirmfotos), ohne Hintergrundauftrag.
    pub fn compute_now(&mut self, left: &str, right: &str, revs: (u64, u64)) {
        self.job = None;
        self.words.borrow_mut().1.clear();
        self.hunks = diff_lines(left, right, Instant::now() + DEADLINE);
        self.revs = revs;
        self.current = None;
    }

    /// Ergebnis abholen. Übernommen wird es nur, wenn es zu den aktuellen Fassungen `cur`
    /// gehört; sonst bleiben die alten Abschnitte stehen. true = neue Abschnitte.
    pub fn poll(&mut self, cur: (u64, u64)) -> bool {
        let Some(rx) = &self.job else { return false };
        match rx.try_recv() {
            Ok((a, b, h)) => {
                self.job = None;
                if (a, b) == cur {
                    self.words.borrow_mut().1.clear();
                    self.hunks = h;
                    self.revs = cur;
                    self.current = None;
                    return true;
                }
                false
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ropey::Rope;

    fn far() -> std::time::Instant {
        std::time::Instant::now() + std::time::Duration::from_secs(5)
    }

    #[test]
    fn hunks_cover_both_sides() {
        use HunkKind::*;
        let h = diff_lines("a\nb\nc\nd", "a\nB\nc\nd\ne", far());
        assert_eq!(
            h,
            vec![
                Hunk { kind: Equal, left: 0..1, right: 0..1 },
                Hunk { kind: Changed, left: 1..2, right: 1..2 },
                Hunk { kind: Equal, left: 2..4, right: 2..4 },
                Hunk { kind: Added, left: 4..4, right: 4..5 },
            ]
        );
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
        let r = |a, b| a..b;
        assert_eq!(word_changes("der rote Ball", "der blaue Ball"), (vec![r(4, 8)], vec![r(4, 9)]));
    }

    #[test]
    fn word_changes_count_chars_not_bytes() {
        let r = |a, b| a..b;
        assert_eq!(word_changes("größer als Öl", "größer als Ül"), (vec![r(11, 13)], vec![r(11, 13)]));
    }

    #[test]
    fn word_cap_counts_chars_not_bytes() {
        // 3000 Umlaute sind 6000 Bytes, aber nur 3000 Zeichen: noch unter der Grenze.
        let a = format!("{} alt", "ä".repeat(3000));
        let b = format!("{} neu", "ä".repeat(3000));
        assert_eq!(word_changes(&a, &b).0.len(), 1);
        let long = "x ".repeat(WORD_DIFF_MAX_CHARS);
        assert_eq!(word_changes(&long, &format!("{long}y")), (Vec::new(), Vec::new()));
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

    #[test]
    fn stale_results_are_dropped() {
        let mut c = Compare::new(1, 2, false);
        c.start(Rope::from_str("a"), Rope::from_str("b"), (1, 1), || {});
        let t = Instant::now();
        while c.busy() && t.elapsed() < Duration::from_secs(5) {
            assert!(!c.poll((2, 1)));
        }
        assert!(!c.ready(), "Ergebnis zu alter Fassung verworfen");
        c.start(Rope::from_str("a"), Rope::from_str("b"), (2, 1), || {});
        while c.busy() && t.elapsed() < Duration::from_secs(5) {
            c.poll((2, 1));
        }
        assert!(c.ready());
        assert_eq!(c.revs, (2, 1));
    }

    #[test]
    fn no_second_job_while_one_runs() {
        let mut c = Compare::new(1, 2, false);
        assert!(c.needs_job((1, 1)));
        c.start(Rope::from_str("a
b"), Rope::from_str("a
c"), (1, 1), || {});
        // Inzwischen geändert: erst nach dem laufenden Auftrag wird neu gerechnet.
        assert!(!c.needs_job((2, 1)), "Auftrag läuft noch");
        let t = Instant::now();
        while c.busy() && t.elapsed() < Duration::from_secs(5) {
            assert!(!c.poll((2, 1)), "veraltetes Ergebnis");
        }
        assert!(c.needs_job((2, 1)), "danach neu rechnen");
        c.start(Rope::from_str("a
b"), Rope::from_str("a
b"), (2, 1), || {});
        while c.busy() && t.elapsed() < Duration::from_secs(5) {
            c.poll((2, 1));
        }
        assert!(!c.needs_job((2, 1)), "Ergebnis passt");
        assert!(changes(&c.hunks).is_empty());
    }
}
