//! JSON und XML schön einrücken, verdichten und dabei auf Gültigkeit prüfen.

use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatKind {
    JsonPretty,
    JsonCompact,
    XmlPretty,
    XmlCompact,
}

/// Fehlerstelle; `line` und `col` beginnen bei 1, `col` und `offset` zählen Zeichen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError {
    pub line: usize,
    pub col: usize,
    pub offset: usize,
    pub detail: String,
}

/// Rechnet Zeile und Byte-Spalte (beide ab 1, wie serde_json) in Zeichen-Spalte und -Offset um.
fn pos_from_line_byte(input: &str, line: usize, byte_col: usize) -> (usize, usize) {
    let mut start = 0;
    for _ in 1..line.max(1) {
        match input[start..].find('\n') {
            Some(i) => start += i + 1,
            None => break,
        }
    }
    let rest = &input[start..];
    let mut end = byte_col.saturating_sub(1).min(rest.len());
    while !rest.is_char_boundary(end) {
        end -= 1;
    }
    let in_line = rest[..end].chars().count();
    (in_line + 1, input[..start].chars().count() + in_line)
}

/// Byte-Index in Zeile, Spalte und Zeichen-Offset.
fn pos_from_byte(input: &str, byte: usize) -> (usize, usize, usize) {
    let mut b = byte.min(input.len());
    while !input.is_char_boundary(b) {
        b -= 1;
    }
    let before = &input[..b];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, col, before.chars().count())
}

fn check_json(input: &str) -> Result<(), FormatError> {
    serde_json::from_str::<serde::de::IgnoredAny>(input).map(|_| ()).map_err(|e| {
        let (col, offset) = pos_from_line_byte(input, e.line(), e.column());
        let text = e.to_string();
        // serde hängt eine byte-basierte Position an; wir melden sie selbst in Zeichen.
        let detail = text.rsplit_once(" at line ").map_or(text.clone(), |(m, _)| m.to_string());
        FormatError { line: e.line().max(1), col, offset, detail }
    })
}

fn json_layout(input: &str, unit: Option<&str>) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    let mut depth = 0usize;
    let mut chars = input.chars().peekable();
    let newline = |out: &mut String, depth: usize| {
        if let Some(u) = unit {
            out.push('\n');
            for _ in 0..depth {
                out.push_str(u);
            }
        }
    };
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '"' => {
                out.push('"');
                while let Some(s) = chars.next() {
                    out.push(s);
                    if s == '\\' {
                        if let Some(n) = chars.next() {
                            out.push(n);
                        }
                    } else if s == '"' {
                        break;
                    }
                }
            }
            '{' | '[' => {
                out.push(c);
                let close = if c == '{' { '}' } else { ']' };
                while chars.next_if(|n| n.is_whitespace()).is_some() {}
                if chars.peek() == Some(&close) {
                    out.push(close);
                    chars.next();
                } else {
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(',');
                newline(&mut out, depth);
            }
            ':' => {
                out.push(':');
                if unit.is_some() {
                    out.push(' ');
                }
            }
            c => out.push(c),
        }
    }
    out
}

pub fn json_pretty(input: &str, unit: &str) -> Result<String, FormatError> {
    check_json(input)?;
    Ok(json_layout(input, Some(unit)))
}

pub fn json_compact(input: &str) -> Result<String, FormatError> {
    check_json(input)?;
    Ok(json_layout(input, None))
}

struct Ev {
    start: usize,
    end: usize,
    kind: Kind,
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Start,
    End,
    Blank,
    Content,
    CData,
    Other,
}

fn xml_error(input: &str, byte: usize, detail: String) -> FormatError {
    let (line, col, offset) = pos_from_byte(input, byte);
    FormatError { line, col, offset, detail }
}

fn xml_events(input: &str) -> Result<Vec<Ev>, FormatError> {
    let mut reader = Reader::from_str(input);
    let mut events = Vec::new();
    let mut open: Vec<(usize, String)> = Vec::new();
    let mut roots = 0usize;
    loop {
        let start = reader.buffer_position() as usize;
        let ev = reader.read_event().map_err(|e| xml_error(input, reader.error_position() as usize, e.to_string()))?;
        let end = reader.buffer_position() as usize;
        if open.is_empty() {
            let stray = match &ev {
                Event::Start(_) | Event::Empty(_) => {
                    roots += 1;
                    (roots > 1).then(|| (start, crate::t!("format.xml_multiple_roots")))
                }
                Event::Text(_) => {
                    let t = &input[start..end];
                    (!t.trim().is_empty()).then(|| (start + t.len() - t.trim_start().len(), crate::t!("format.xml_text_outside_root")))
                }
                Event::GeneralRef(_) | Event::CData(_) => Some((start, crate::t!("format.xml_text_outside_root"))),
                _ => None,
            };
            if let Some((at, msg)) = stray {
                return Err(xml_error(input, at, msg));
            }
        }
        let kind = match &ev {
            Event::Eof => break,
            Event::Start(s) => {
                open.push((start, String::from_utf8_lossy(s.name().as_ref().as_bytes()).into_owned()));
                Kind::Start
            }
            Event::End(_) => {
                open.pop();
                Kind::End
            }
            Event::Text(_) if input[start..end].trim().is_empty() => Kind::Blank,
            Event::Text(_) | Event::GeneralRef(_) => Kind::Content,
            Event::CData(_) => Kind::CData,
            _ => Kind::Other,
        };
        events.push(Ev { start, end, kind });
    }
    if roots == 0 {
        return Err(xml_error(input, 0, crate::t!("format.xml_no_root")));
    }
    if let Some((at, name)) = open.pop() {
        return Err(xml_error(input, at, crate::t!("format.xml_unclosed", name = name)));
    }
    Ok(events)
}

/// `unit`: Einrückung je Ebene (`None` = kompakt); `base` steht vor jeder Zeile, die das
/// Layout selbst beginnt, nie in mehrzeiligem Inhalt (CDATA, Kommentar, Text).
fn xml_layout(input: &str, unit: Option<&str>, base: &str) -> Result<String, FormatError> {
    let events = xml_events(input)?;
    let mut out = String::new();
    let mut depth = 0usize;
    let mut i = 0;
    let line = |out: &mut String, depth: usize, text: &str| {
        if let Some(u) = unit {
            if !out.is_empty() {
                out.push('\n');
                out.push_str(base);
            }
            for _ in 0..depth {
                out.push_str(u);
            }
        }
        out.push_str(text);
    };
    while i < events.len() {
        let e = &events[i];
        let src = &input[e.start..e.end];
        match e.kind {
            Kind::Blank => {}
            Kind::Start => {
                let mut level = 0usize;
                let mut mixed = false;
                let (mut cdata, mut markup) = (false, false);
                let mut j = i;
                loop {
                    match events[j].kind {
                        Kind::Start => {
                            markup |= level == 1;
                            level += 1;
                        }
                        Kind::End => level -= 1,
                        Kind::Content if level == 1 => mixed = true,
                        Kind::CData if level == 1 => cdata = true,
                        Kind::Other if level == 1 => markup = true,
                        _ => {}
                    }
                    if level == 0 {
                        break;
                    }
                    j += 1;
                }
                // Gemischter Inhalt steht wörtlich da, bis zum passenden Endtag.
                // CDATA allein im Element ist Inhalt (Leerraum zählt), neben Markup eine eigene Zeile.
                if mixed || (cdata && !markup) {
                    line(&mut out, depth, &input[e.start..events[j].end]);
                    i = j;
                } else {
                    line(&mut out, depth, src);
                    if events[i + 1].kind == Kind::End {
                        out.push_str(&input[events[i + 1].start..events[i + 1].end]);
                        i += 1;
                    } else {
                        depth += 1;
                    }
                }
            }
            Kind::End => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth, src);
            }
            Kind::Content | Kind::CData | Kind::Other => line(&mut out, depth, src),
        }
        i += 1;
    }
    Ok(out)
}

/// XML schön einrücken. `base`: Einrückung, mit der die Auswahl beginnt; jede neue Zeile bekommt
/// sie vorangestellt, mehrzeiliger Inhalt (CDATA, Kommentar, Text) bleibt unverändert.
pub fn xml_pretty(input: &str, unit: &str, base: &str) -> Result<String, FormatError> {
    xml_layout(input, Some(unit), base)
}

pub fn xml_compact(input: &str) -> Result<String, FormatError> {
    xml_layout(input, None, "")
}

/// Stellt jeder Zeile außer der ersten `base` voran (Auswahl, die eingerückt beginnt). Nur für
/// JSON: dort enthält die Ausgabe keine Zeilenumbrüche innerhalb von Werten.
pub fn indent_following_lines(s: &str, base: &str) -> String {
    if base.is_empty() {
        return s.to_string();
    }
    s.split('\n').enumerate().map(|(i, l)| if i == 0 { l.to_string() } else { format!("{base}{l}") }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ganze Dokumente: ohne Grundeinrückung.
    fn xml_pretty(input: &str, unit: &str) -> Result<String, FormatError> {
        super::xml_pretty(input, unit, "")
    }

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
    fn json_detail_has_no_byte_position() {
        let e = json_compact("{\"ä\": ü}").unwrap_err();
        assert!(!e.detail.contains(" at line "), "{}", e.detail);
        assert!(!e.detail.contains("column 8"), "{}", e.detail);
    }
    #[test]
    fn xml_cdata_counts_as_content() {
        let x = "<r><a><![CDATA[ x ]]></a></r>";
        assert_eq!(xml_pretty(x, "  ").unwrap(), "<r>
  <a><![CDATA[ x ]]></a>
</r>");
        assert_eq!(xml_compact(x).unwrap(), x);
    }
    #[test]
    fn xml_needs_exactly_one_root() {
        for bad in ["abc", "", "  
", "<!-- c -->", "<a/><b/>", "<a></a>
<b/>", "<a/>tail", "x<a/>", "&amp;<a/>"] {
            assert!(xml_pretty(bad, "  ").is_err(), "{bad:?}");
            assert!(xml_compact(bad).is_err(), "{bad:?}");
        }
        let e = xml_pretty("<a/>
über", "  ").unwrap_err();
        assert_eq!((e.line, e.col, e.offset), (2, 1, 5));
        let e = xml_pretty("<a/><b/>", "  ").unwrap_err();
        assert_eq!((e.line, e.col, e.offset), (1, 5, 4));
        assert!(xml_pretty("  <a/>
", "  ").is_ok());
    }
    #[test]
    fn xml_error_position_counts_chars() {
        let e = xml_pretty("<r>ä
<a></b></r>", "  ").unwrap_err();
        assert_eq!(e.line, 2);
        assert_eq!(e.offset, e.col - 1 + 5, "{e:?}");
    }
    #[test]
    fn xml_details_of_quillpad_are_translated() {
        crate::i18n::set_lang(crate::i18n::Lang::De);
        let detail = |x: &str| xml_pretty(x, "  ").unwrap_err().detail;
        assert_eq!(detail("<a/><b/>"), "mehr als ein Wurzelelement");
        assert_eq!(detail("<a/>tail"), "Text außerhalb des Wurzelelements");
        assert_eq!(detail("<!-- c -->"), "kein Wurzelelement");
        assert_eq!(detail("<r><a>"), "Element <a> wird nicht geschlossen");
    }
    #[test]
    fn following_lines_get_the_base_indent() {
        assert_eq!(indent_following_lines("{\n  \"a\": 1\n}", "    "), "{\n      \"a\": 1\n    }");
    }
}
