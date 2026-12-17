//! Base64, Prozent-Kodierung und HTML-Entities: reine Funktionen auf Text.
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
    HtmlEncode,
    HtmlDecode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    NotBase64,
    NotUtf8,
    /// Zeichenindex des fehlerhaften `%`.
    BadPercent(usize),
}

const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

pub fn apply(c: Codec, input: &str) -> Result<String, CodecError> {
    match c {
        Codec::Base64Encode => Ok(STANDARD.encode(input.as_bytes())),
        Codec::Base64Decode => base64_decode(input),
        Codec::UrlEncode => Ok(utf8_percent_encode(input, UNRESERVED).to_string()),
        Codec::UrlDecode => url_decode(input),
        Codec::HtmlEncode => Ok(html_encode(input)),
        Codec::HtmlDecode => Ok(html_decode(input)),
    }
}

fn base64_decode(input: &str) -> Result<String, CodecError> {
    let clean: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = STANDARD
        .decode(&clean)
        .or_else(|_| URL_SAFE.decode(&clean))
        .or_else(|_| STANDARD_NO_PAD.decode(&clean))
        .or_else(|_| URL_SAFE_NO_PAD.decode(&clean))
        .map_err(|_| CodecError::NotBase64)?;
    String::from_utf8(bytes).map_err(|_| CodecError::NotUtf8)
}

fn url_decode(input: &str) -> Result<String, CodecError> {
    let chars: Vec<char> = input.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '%' && !(chars.get(i + 1).is_some_and(char::is_ascii_hexdigit) && chars.get(i + 2).is_some_and(char::is_ascii_hexdigit)) {
            return Err(CodecError::BadPercent(i));
        }
    }
    percent_decode_str(input).decode_utf8().map(|s| s.into_owned()).map_err(|_| CodecError::NotUtf8)
}

fn html_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Ersetzt `&name;`, `&#NNN;` und `&#xHH;`; Unbekanntes bleibt stehen.
fn html_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest[1..].find(';').filter(|&n| n <= 10).and_then(|n| {
            let ent = &rest[1..1 + n];
            let c = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => {
                    let num = ent.strip_prefix('#')?;
                    let code = match num.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => num.parse::<u32>().ok()?,
                    };
                    if num.is_empty() || num.starts_with('+') {
                        return None;
                    }
                    char::from_u32(code)
                }
            }?;
            Some((c, n + 2))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            apply(Codec::HtmlEncode, "<a href=\"x\">Tom & 'Jerry'</a>").unwrap(),
            "&lt;a href=&quot;x&quot;&gt;Tom &amp; &#39;Jerry&#39;&lt;/a&gt;"
        );
        assert_eq!(
            apply(Codec::HtmlDecode, "&lt;p&gt;&#228;&#xE4;&amp;nbsp;&unknown;&#xD800;").unwrap(),
            "<p>ää&nbsp;&unknown;&#xD800;"
        );
    }
}
