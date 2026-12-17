//! Farbdesigns: Oberfläche, Schreibfeld und Syntaxfarben je Design an einer Stelle.
use crate::editor::Palette;
use crate::ui_chrome::Chrome;
use egui::{pos2, Color32, Painter, Rect, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ThemeId {
    #[default]
    GlassLight,
    GlassDark,
    Light,
    Dark,
    SolarizedLight,
    SolarizedDark,
    Nord,
    Monokai,
    Sepia,
    HighContrast,
    Win98,
}

impl ThemeId {
    pub const ALL: [ThemeId; 11] = [
        ThemeId::GlassLight,
        ThemeId::GlassDark,
        ThemeId::Light,
        ThemeId::Dark,
        ThemeId::SolarizedLight,
        ThemeId::SolarizedDark,
        ThemeId::Nord,
        ThemeId::Monokai,
        ThemeId::Sepia,
        ThemeId::HighContrast,
        ThemeId::Win98,
    ];

    pub fn label(self) -> String {
        match self {
            ThemeId::GlassLight => crate::t!("theme.glass_light"),
            ThemeId::GlassDark => crate::t!("theme.glass_dark"),
            ThemeId::Light => crate::t!("theme.light"),
            ThemeId::Dark => crate::t!("theme.dark"),
            ThemeId::SolarizedLight => crate::t!("theme.solarized_light"),
            ThemeId::SolarizedDark => crate::t!("theme.solarized_dark"),
            ThemeId::Nord => "Nord".into(),
            ThemeId::Monokai => "Monokai".into(),
            ThemeId::Sepia => crate::t!("theme.sepia"),
            ThemeId::HighContrast => crate::t!("theme.high_contrast"),
            ThemeId::Win98 => "Windows 98".into(),
        }
    }

    /// Kurzname für --state theme=…
    pub fn key(self) -> &'static str {
        match self {
            ThemeId::GlassLight => "glass-light",
            ThemeId::GlassDark => "glass-dark",
            ThemeId::Light => "light",
            ThemeId::Dark => "dark",
            ThemeId::SolarizedLight => "solarized-light",
            ThemeId::SolarizedDark => "solarized-dark",
            ThemeId::Nord => "nord",
            ThemeId::Monokai => "monokai",
            ThemeId::Sepia => "sepia",
            ThemeId::HighContrast => "contrast",
            ThemeId::Win98 => "win98",
        }
    }

    pub fn from_key(k: &str) -> Option<ThemeId> {
        ThemeId::ALL.into_iter().find(|t| t.key() == k)
    }

    pub fn is_dark(self) -> bool {
        matches!(self, ThemeId::GlassDark | ThemeId::Dark | ThemeId::SolarizedDark | ThemeId::Nord | ThemeId::Monokai | ThemeId::HighContrast)
    }

    /// Klassischer Look mit 3D-Kanten, eigener Schrift und bunten Symbolen.
    pub fn retro(self) -> bool {
        self == ThemeId::Win98
    }

    /// Glas: Verlauf als Fensterhintergrund, schwebende abgerundete Leisten.
    pub fn glass(self) -> bool {
        matches!(self, ThemeId::GlassLight | ThemeId::GlassDark)
    }
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Syntaxfarben eines Designs.
pub struct Syntax {
    pub fg: u32,
    pub bg: u32,
    pub comment: u32,
    pub string: u32,
    pub number: u32,
    pub keyword: u32,
    pub typ: u32,
    pub pre: u32,
    pub op: u32,
    pub func: u32,
    pub bad: u32,
    pub attr: u32,
    pub inserted: u32,
}

pub fn syntax(t: ThemeId) -> Syntax {
    match t {
        // Glas: Syntaxfarben wie Hell und Dunkel; dunkel auf leicht bläulichem Grund.
        ThemeId::GlassLight => syntax(ThemeId::Light),
        ThemeId::GlassDark => Syntax { bg: GLASS_DARK_BG, fg: 0xE6E6EA, ..syntax(ThemeId::Dark) },
        ThemeId::Light => Syntax {
            fg: 0x1E1E1E, bg: 0xFFFFFF, comment: 0x6A7B7D, string: 0x1C7C54, number: 0xB35C00, keyword: 0x7A3FBF,
            typ: 0x1F6FB2, pre: 0x9C5D27, op: 0x4A4A4A, func: 0x2457A6, bad: 0xD12F2F, attr: 0xAD6A00, inserted: 0x2E7D32,
        },
        // Nur Farben der klassischen 16-Farben-Palette: Navy, Teal, Maroon, Purple, Olive, Grün, Blau.
        ThemeId::Win98 => Syntax {
            fg: 0x000000, bg: 0xFFFFFF, comment: 0x008080, string: 0x800000, number: 0x800080, keyword: 0x000080,
            typ: 0x008000, pre: 0x808000, op: 0x000000, func: 0x0000FF, bad: 0xFF0000, attr: 0x800080, inserted: 0x008000,
        },
        ThemeId::Dark => Syntax {
            fg: 0xDCDCDC, bg: 0x1F1F1F, comment: 0x8FBC6F, string: 0xD0A070, number: 0xE0A050, keyword: 0x7FB4F0,
            typ: 0xC8A0F0, pre: 0xC09060, op: 0xC0C8F0, func: 0xE0D080, bad: 0xF08070, attr: 0xF0A0A0, inserted: 0x8FBC6F,
        },
        ThemeId::SolarizedLight => Syntax {
            fg: 0x586E75, bg: 0xFDF6E3, comment: 0x93A1A1, string: 0x2AA198, number: 0xD33682, keyword: 0x859900,
            typ: 0xB58900, pre: 0xCB4B16, op: 0x657B83, func: 0x268BD2, bad: 0xDC322F, attr: 0x6C71C4, inserted: 0x859900,
        },
        ThemeId::SolarizedDark => Syntax {
            fg: 0x93A1A1, bg: 0x002B36, comment: 0x586E75, string: 0x2AA198, number: 0xD33682, keyword: 0x859900,
            typ: 0xB58900, pre: 0xCB4B16, op: 0x839496, func: 0x268BD2, bad: 0xDC322F, attr: 0x6C71C4, inserted: 0x859900,
        },
        ThemeId::Nord => Syntax {
            fg: 0xD8DEE9, bg: 0x2E3440, comment: 0x7B88A1, string: 0xA3BE8C, number: 0xB48EAD, keyword: 0x81A1C1,
            typ: 0x8FBCBB, pre: 0x5E81AC, op: 0x81A1C1, func: 0x88C0D0, bad: 0xBF616A, attr: 0xD08770, inserted: 0xA3BE8C,
        },
        ThemeId::Monokai => Syntax {
            fg: 0xF8F8F2, bg: 0x272822, comment: 0x75715E, string: 0xE6DB74, number: 0xAE81FF, keyword: 0xF92672,
            typ: 0x66D9EF, pre: 0xF92672, op: 0xF92672, func: 0xA6E22E, bad: 0xF44747, attr: 0xA6E22E, inserted: 0xA6E22E,
        },
        ThemeId::Sepia => Syntax {
            fg: 0x433422, bg: 0xF4ECD8, comment: 0x8A7A5C, string: 0x8C4A2F, number: 0xA0522D, keyword: 0x2F5D7C,
            typ: 0x6B4C9A, pre: 0x7A5C1E, op: 0x5A4632, func: 0x1F6B5A, bad: 0xB22222, attr: 0x9C5B1F, inserted: 0x4F7A28,
        },
        ThemeId::HighContrast => Syntax {
            fg: 0xFFFFFF, bg: 0x000000, comment: 0x00FF00, string: 0xFFFF00, number: 0xFF80FF, keyword: 0x00FFFF,
            typ: 0xFFB000, pre: 0xFF8040, op: 0xFFFFFF, func: 0x80C0FF, bad: 0xFF4040, attr: 0xFFB000, inserted: 0x00FF00,
        },
    }
}

/// Spaltenfarben für CSV in der Textansicht: sechs je Design, zyklisch verwendet,
/// jede mit Kontrast ≥ 4,5 zum Hintergrund des Schreibfelds.
pub fn csv_columns(t: ThemeId) -> &'static [Color32] {
    const fn six(c: [u32; 6]) -> [Color32; 6] {
        [rgb(c[0]), rgb(c[1]), rgb(c[2]), rgb(c[3]), rgb(c[4]), rgb(c[5])]
    }
    static LIGHT: [Color32; 6] = six([0x1F5FAF, 0xA0461E, 0x1E7A3C, 0x8A3FA8, 0x7F6200, 0x0F7480]);
    // Klassisch: dunkle Töne in der Art der 16-Farben-Palette.
    static WIN98: [Color32; 6] = six([0x000080, 0x800000, 0x007000, 0x800080, 0x006F6F, 0x7A4A00]);
    static DARK: [Color32; 6] = six([0x6FB0F0, 0xE8A060, 0x8CCB7A, 0xD09CF0, 0xE6D070, 0x6CCFC8]);
    static SOL_LIGHT: [Color32; 6] = six([0x1F6FA8, 0xA8401A, 0x5A6A00, 0xA02D6C, 0x0E7068, 0x765600]);
    static SOL_DARK: [Color32; 6] = six([0x6CB0E8, 0xE08A50, 0xA8BC3A, 0xE07AB0, 0x4CC8BC, 0xD8B040]);
    static NORD: [Color32; 6] = six([0x88C0D0, 0xE0A890, 0xA3BE8C, 0xD0ACCC, 0xEBCB8B, 0xA8BEE8]);
    static MONOKAI: [Color32; 6] = six([0x66D9EF, 0xFD971F, 0xA6E22E, 0xB89AFF, 0xFF7AA8, 0xE6DB74]);
    static SEPIA: [Color32; 6] = six([0x2F5D7C, 0x8C3F22, 0x3F6A22, 0x6B4C9A, 0x6E520C, 0x1F6B5A]);
    static HIGH: [Color32; 6] = six([0x80C0FF, 0xFFB000, 0x00FF80, 0xFF80FF, 0xFFFF00, 0x00FFFF]);
    match t {
        ThemeId::Light | ThemeId::GlassLight => &LIGHT,
        ThemeId::GlassDark => &DARK,
        ThemeId::Win98 => &WIN98,
        ThemeId::Dark => &DARK,
        ThemeId::SolarizedLight => &SOL_LIGHT,
        ThemeId::SolarizedDark => &SOL_DARK,
        ThemeId::Nord => &NORD,
        ThemeId::Monokai => &MONOKAI,
        ThemeId::Sepia => &SEPIA,
        ThemeId::HighContrast => &HIGH,
    }
}

/// Gedämpfte, aber lesbare Farbe für Trennzeichen in CSV.
pub fn csv_delim(t: ThemeId) -> Color32 {
    rgb(match t {
        ThemeId::Light | ThemeId::Win98 | ThemeId::GlassLight => 0x6E6E6E,
        ThemeId::Dark | ThemeId::GlassDark => 0x9A9A9A,
        ThemeId::SolarizedLight => 0x5F6C70,
        ThemeId::SolarizedDark => 0x8A9A9C,
        ThemeId::Nord => 0xA0A8B8,
        ThemeId::Monokai => 0xA09E90,
        ThemeId::Sepia => 0x6A5D4A,
        ThemeId::HighContrast => 0xB0B0B0,
    })
}

/// Farben des Schreibfelds.
pub fn palette(t: ThemeId) -> Palette {
    let s = syntax(t);
    let base = Palette {
        bg: rgb(s.bg),
        fg: rgb(s.fg),
        caret: rgb(s.fg),
        ..if t.is_dark() { Palette::dark() } else { Palette::light() }
    };
    let p = match t {
        ThemeId::GlassLight => Palette {
            line_bg: rgb(0xF2F6FC), sel_bg: rgb(0xCCE0FF), gutter_bg: rgb(0xFFFFFF), gutter_fg: rgb(0x9AA3B0),
            margin_bg: rgb(0xF7F9FC), guide: rgb(0xE6EAF0), bookmark: rgb(0x007AFF),
            scroll_bg: rgb(0xFFFFFF), scroll_fg: rgb(0xC9D1DD), ..Palette::light()
        },
        ThemeId::GlassDark => Palette {
            line_bg: rgb(0x262A36), sel_bg: rgb(0x2E4C7A), gutter_bg: rgb(GLASS_DARK_BG), gutter_fg: rgb(0x6C7184),
            margin_bg: rgb(0x1A1D26), guide: rgb(0x2C3040), bookmark: rgb(0x0A84FF), caret: rgb(0xF5F5F7),
            scroll_bg: rgb(GLASS_DARK_BG), scroll_fg: rgb(0x3E4458), ..base
        },
        ThemeId::Light => Palette::light(),
        ThemeId::Dark => Palette::dark(),
        ThemeId::SolarizedLight => Palette {
            line_bg: rgb(0xEEE8D5), sel_bg: rgb(0xD9D2BC), gutter_bg: rgb(0xEEE8D5), gutter_fg: rgb(0x93A1A1),
            margin_bg: rgb(0xF5EFDC), symbol: rgb(0xC5BEA8), guide: rgb(0xE0DAC6), brace_bg: rgb(0xF2C9B8),
            smart_bg: rgb(0xD5E3A6), mark_bg: rgb(0xB8E0DC), bookmark: rgb(0x268BD2), fold: rgb(0x93A1A1),
            scroll_bg: rgb(0xF5EFDC), scroll_fg: rgb(0xD3CBB4),
            diff_add: rgb(0xEDF1D5), diff_del: rgb(0xFCECD9), diff_chg: rgb(0xF8EECA), diff_word: rgb(0xFEEF96), ..base
        },
        ThemeId::SolarizedDark => Palette {
            line_bg: rgb(0x073642), sel_bg: rgb(0x0E4B5A), gutter_bg: rgb(0x073642), gutter_fg: rgb(0x586E75),
            margin_bg: rgb(0x03313C), symbol: rgb(0x2C5560), guide: rgb(0x154452), brace_bg: rgb(0x5A3A2A),
            smart_bg: rgb(0x2D4A1A), mark_bg: rgb(0x0F5552), bookmark: rgb(0x268BD2), fold: rgb(0x839496),
            scroll_bg: rgb(0x03313C), scroll_fg: rgb(0x1B4D5A),
            diff_add: rgb(0x003930), diff_del: rgb(0x5B1920), diff_chg: rgb(0x142F46), diff_word: rgb(0x2E351C), ..base
        },
        ThemeId::Nord => Palette {
            line_bg: rgb(0x3B4252), sel_bg: rgb(0x434C5E), gutter_bg: rgb(0x2E3440), gutter_fg: rgb(0x4C566A),
            margin_bg: rgb(0x2B303B), symbol: rgb(0x4C566A), guide: rgb(0x3B4252), brace_bg: rgb(0x5E4A57),
            smart_bg: rgb(0x445A4A), mark_bg: rgb(0x3A5A66), bookmark: rgb(0x88C0D0), fold: rgb(0x81A1C1),
            caret: rgb(0xECEFF4), scroll_bg: rgb(0x2B303B), scroll_fg: rgb(0x4C566A),
            diff_chg: rgb(0x403858), diff_word: rgb(0x4D3C18), ..base
        },
        ThemeId::Monokai => Palette {
            line_bg: rgb(0x3E3D32), sel_bg: rgb(0x49483E), gutter_bg: rgb(0x272822), gutter_fg: rgb(0x90908A),
            margin_bg: rgb(0x23241E), symbol: rgb(0x5A5A50), guide: rgb(0x3B3A32), brace_bg: rgb(0x6A4A30),
            smart_bg: rgb(0x4A5A28), mark_bg: rgb(0x2C5A66), bookmark: rgb(0x66D9EF), fold: rgb(0xA0A090),
            caret: rgb(0xF8F8F0), scroll_bg: rgb(0x23241E), scroll_fg: rgb(0x55554B),
            diff_add: rgb(0x22381D), diff_chg: rgb(0x382F3F), diff_word: rgb(0x3E3115), ..base
        },
        ThemeId::Sepia => Palette {
            line_bg: rgb(0xEADFC4), sel_bg: rgb(0xD8C9A3), gutter_bg: rgb(0xE8DDC2), gutter_fg: rgb(0x9C8B6C),
            margin_bg: rgb(0xEFE5CD), symbol: rgb(0xC2B392), guide: rgb(0xDDD0B2), brace_bg: rgb(0xEBC0A8),
            smart_bg: rgb(0xCFDDA8), mark_bg: rgb(0xB9D8CF), bookmark: rgb(0x2F5D7C), fold: rgb(0x8A7A5C),
            scroll_bg: rgb(0xEFE5CD), scroll_fg: rgb(0xCDBE9C),
            diff_add: rgb(0xCFE1B8), diff_del: rgb(0xF2D5C3), diff_chg: rgb(0xEADB99), diff_word: rgb(0xEBDAA4), ..base
        },
        ThemeId::HighContrast => Palette {
            line_bg: rgb(0x1A1A40), sel_bg: rgb(0x0000C0), gutter_bg: rgb(0x000000), gutter_fg: rgb(0xFFFF00),
            margin_bg: rgb(0x101010), symbol: rgb(0x808080), guide: rgb(0x606060), brace_bg: rgb(0x800000),
            smart_bg: rgb(0x006000), mark_bg: rgb(0x006060), bookmark: rgb(0x00FFFF), fold: rgb(0xFFFFFF),
            scroll_bg: rgb(0x000000), scroll_fg: rgb(0xC0C0C0),
            diff_add: rgb(0x004000), diff_del: rgb(0x500000), diff_chg: rgb(0x404000), diff_word: rgb(0x503D00), ..base
        },
        ThemeId::Win98 => Palette {
            line_bg: rgb(0xFFFFE8), sel_bg: rgb(0xA6CAF0), gutter_bg: rgb(0xC0C0C0), gutter_fg: rgb(0x000000),
            margin_bg: rgb(0xDFDFDF), symbol: rgb(0x808080), guide: rgb(0xC0C0C0), brace_bg: rgb(0xFFFF99),
            smart_bg: rgb(0xCCFFCC), mark_bg: rgb(0xC0FFFF), bookmark: rgb(0x000080), fold: rgb(0x000000),
            scroll_bg: rgb(0xDFDFDF), scroll_fg: rgb(0xC0C0C0), scroll_bevel: true,
            diff_add: rgb(0xC0FFC0), diff_del: rgb(0xFAD7D7), diff_chg: rgb(0xFFFF80), diff_word: rgb(0xFFFF00), ..base
        },
    };
    Palette { spell: rgb(s.bad), ..p }
}

/// Farben der Oberfläche um das Schreibfeld.
pub fn chrome(t: ThemeId) -> Chrome {
    let c = |window, menu, text, text_dim, tab_inactive, tab_active, tab_text, accent, line, hover, hover_line| Chrome {
        window: rgb(window),
        menu: rgb(menu),
        text: rgb(text),
        text_dim: rgb(text_dim),
        tab_inactive: rgb(tab_inactive),
        tab_active: rgb(tab_active),
        tab_text: rgb(tab_text),
        accent: rgb(accent),
        line: rgb(line),
        hover: rgb(hover),
        hover_line: rgb(hover_line),
        hover_text: rgb(text),
        panel: rgb(window),
    };
    match t {
        // Glas: Leisten ohne eigene Füllung, darunter liegt der Verlauf (`glass_background`).
        ThemeId::GlassLight => Chrome {
            panel: Color32::TRANSPARENT,
            ..c(0xE9EEF6, 0xF6F8FC, 0x1D1D1F, 0x5C5C62, 0xDDE3EC, 0xFFFFFF, 0x3A3A3C, 0x007AFF, 0xC9D1DD, 0xDCE9FD, 0x7FB2FF)
        },
        ThemeId::GlassDark => Chrome {
            panel: Color32::TRANSPARENT,
            ..c(0x1F2230, 0x262A38, 0xF5F5F7, 0xA1A1A8, 0x2A2E3D, GLASS_DARK_BG, 0xC7C7CC, 0x0A84FF, 0x3A3F52, 0x2D3E5E, 0x2F6BC4)
        },
        ThemeId::Light => c(0xF3F3F3, 0xF7F7F7, 0x202020, 0x505050, 0xE2E2E2, 0xFFFFFF, 0x505050, 0x2F6FDB, 0xC4C4C4, 0xDCE8F8, 0x8FB4EA),
        ThemeId::Dark => c(0x2D2D30, 0x2D2D30, 0xE0E0E0, 0xA0A0A0, 0x3C3C40, 0x1F1F1F, 0xB0B0B0, 0x4C9AFF, 0x555558, 0x3E4A58, 0x5080B0),
        ThemeId::SolarizedLight => c(0xEEE8D5, 0xEEE8D5, 0x586E75, 0x839496, 0xDDD6C1, 0xFDF6E3, 0x657B83, 0xB58900, 0xC9C2AD, 0xE0DCC8, 0x93A1A1),
        ThemeId::SolarizedDark => c(0x073642, 0x073642, 0x93A1A1, 0x839496, 0x0A3F4C, 0x002B36, 0x839496, 0xB58900, 0x1D4F5C, 0x0E4B5A, 0x268BD2),
        ThemeId::Nord => c(0x3B4252, 0x3B4252, 0xECEFF4, 0xD8DEE9, 0x434C5E, 0x2E3440, 0xD8DEE9, 0x88C0D0, 0x4C566A, 0x4C566A, 0x88C0D0),
        ThemeId::Monokai => c(0x1E1F1C, 0x1E1F1C, 0xF8F8F2, 0xA0A090, 0x34352F, 0x272822, 0xC0C0B0, 0xF92672, 0x45463F, 0x3E3D32, 0xA6E22E),
        ThemeId::Sepia => c(0xE8DDC2, 0xEBE1C8, 0x433422, 0x6B5A40, 0xD6C8A6, 0xF4ECD8, 0x5A4A32, 0xB5762B, 0xBFAF8C, 0xDCCDA8, 0xB5762B),
        ThemeId::HighContrast => c(0x000000, 0x000000, 0xFFFFFF, 0xFFFF00, 0x202020, 0x000000, 0xFFFFFF, 0x00FFFF, 0xFFFFFF, 0x0000C0, 0x00FFFF),
        ThemeId::Win98 => Chrome {
            hover_text: Color32::WHITE,
            ..c(0xC0C0C0, 0xC0C0C0, 0x000000, 0x404040, 0xC0C0C0, 0xC0C0C0, 0x000000, 0x000080, 0x808080, 0x000080, 0x000080)
        },
    }
}

/// Hintergrund des Schreibfelds in „Glas dunkel“.
const GLASS_DARK_BG: u32 = 0x1C1E26;

/// Fensterhintergrund in Glas: weicher Verlauf über vier Ecken (oben kühl, unten leicht warm).
pub fn glass_background(p: &Painter, r: Rect, dark: bool) {
    let [tl, tr, br, bl] = if dark {
        [rgb(0x1B2233), rgb(0x22203A), rgb(0x1E1A28), rgb(0x181C28)]
    } else {
        [rgb(0xE4ECF8), rgb(0xEEE8F8), rgb(0xF6F0F4), rgb(0xECF2F6)]
    };
    let mut m = egui::Mesh::default();
    for (pt, c) in [(r.left_top(), tl), (r.right_top(), tr), (r.right_bottom(), br), (r.left_bottom(), bl)] {
        m.colored_vertex(pt, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

/// Schwebende Glasfläche: Schatten, halbdurchsichtige Füllung, helle Lichtkante oben.
/// Nur über dem Verlauf verwenden, nie über lesbarem Inhalt.
pub fn glass_shapes(r: Rect, radius: f32, dark: bool) -> Vec<egui::Shape> {
    let shadow = egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(if dark { 70 } else { 22 }) };
    let fill = if dark { Color32::from_white_alpha(14) } else { Color32::from_white_alpha(150) };
    let edge = if dark { Color32::from_white_alpha(30) } else { Color32::from_black_alpha(18) };
    // Lichtkante: kurze helle Linie oben, an den Ecken ausgespart.
    let hl = Color32::from_white_alpha(if dark { 40 } else { 230 });
    let y = r.top() + 1.0;
    vec![
        shadow.as_shape(r, radius).into(),
        egui::Shape::Rect(egui::epaint::RectShape::new(r, radius, fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside)),
        egui::Shape::line_segment([pos2(r.left() + radius, y), pos2(r.right() - radius, y)], Stroke::new(1.0_f32, hl)),
    ]
}

/// Titel eines Dialogfensters; im klassischen Look weiß und fett auf der blauen Leiste.
pub fn window_title(t: ThemeId, text: &str) -> egui::RichText {
    let r = egui::RichText::new(text);
    if t.retro() { r.color(Color32::WHITE).strong() } else { r }
}

// Die Grautöne der klassischen 3D-Kanten.
pub const W98_WHITE: Color32 = rgb(0xFFFFFF);
pub const W98_LIGHT: Color32 = rgb(0xDFDFDF);
pub const W98_SHADOW: Color32 = rgb(0x808080);
pub const W98_DARK: Color32 = rgb(0x000000);

fn edges(p: &Painter, r: Rect, tl: Color32, br: Color32) {
    let s = |c| Stroke::new(1.0_f32, c);
    // Halbe Pixel, damit die Linien scharf auf dem Raster liegen.
    let (l, t, rr, bb) = (r.min.x + 0.5, r.min.y + 0.5, r.max.x - 0.5, r.max.y - 0.5);
    p.line_segment([pos2(l, bb), pos2(l, t)], s(tl));
    p.line_segment([pos2(l, t), pos2(rr, t)], s(tl));
    p.line_segment([pos2(rr, t), pos2(rr, bb)], s(br));
    p.line_segment([pos2(l, bb), pos2(rr + 0.5, bb)], s(br));
}

/// Zweifache Kante wie bei Knöpfen (erhaben) oder Eingabefeldern (vertieft).
pub fn bevel(p: &Painter, r: Rect, raised: bool) {
    if raised {
        edges(p, r, W98_WHITE, W98_DARK);
        edges(p, r.shrink(1.0), W98_LIGHT, W98_SHADOW);
    } else {
        edges(p, r, W98_SHADOW, W98_WHITE);
        edges(p, r.shrink(1.0), W98_DARK, W98_LIGHT);
    }
}

/// Einfache Kante wie bei Werkzeugknöpfen und Feldern der Statuszeile.
pub fn bevel_thin(p: &Painter, r: Rect, raised: bool) {
    if raised {
        edges(p, r, W98_WHITE, W98_SHADOW);
    } else {
        edges(p, r, W98_SHADOW, W98_WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_a_key_and_readable_text() {
        for t in ThemeId::ALL {
            assert_eq!(ThemeId::from_key(t.key()), Some(t));
            let s = syntax(t);
            let lum = |c: u32| ((c >> 16) & 255) * 3 + ((c >> 8) & 255) * 6 + (c & 255);
            let diff = lum(s.fg).abs_diff(lum(s.bg));
            assert!(diff > 1000, "{t:?}: Text hebt sich nicht vom Hintergrund ab");
            assert_eq!(t.is_dark(), lum(s.bg) < lum(s.fg), "{t:?}: hell/dunkel passt nicht");
        }
    }

    #[test]
    fn csv_palette_contrast() {
        let hex = |c: Color32| (u32::from(c.r()) << 16) | (u32::from(c.g()) << 8) | u32::from(c.b());
        for t in ThemeId::ALL {
            let bg = hex(palette(t).bg);
            let cols = csv_columns(t);
            assert_eq!(cols.len(), 6, "{t:?}");
            for (i, c) in cols.iter().enumerate() {
                let k = contrast(hex(*c), bg);
                assert!(k >= 4.5, "{t:?} Spalte {i}: {:06X} hat nur {k:.2}", hex(*c));
            }
            for (i, a) in cols.iter().enumerate() {
                assert!(cols[i + 1..].iter().all(|b| b != a), "{t:?}: Farbe {i} doppelt");
            }
            let d = hex(csv_delim(t));
            assert!(contrast(d, bg) >= 4.5, "{t:?}: Trennzeichen {d:06X} schlecht lesbar");
        }
    }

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
            let k = contrast(hex(p.spell), hex(p.bg));
            assert!(k >= 3.0, "{t:?}: Wellenlinie {:06X} hat nur {k:.2}", hex(p.spell));
            // Syntaxfarben bleiben auf den Vergleichsfarben lesbar: mindestens 3, höchstens aber
            // 85 % dessen, was sie auf dem normalen Hintergrund haben (Kommentare in Solarized
            // liegen dort schon unter 3).
            let s = syntax(t);
            for (what, sc) in [("comment", s.comment), ("bad", s.bad)] {
                let need = 3.0_f32.min(0.85 * contrast(sc, hex(p.bg)));
                for (name, c) in [("add", p.diff_add), ("del", p.diff_del), ("chg", p.diff_chg), ("word", p.diff_word)] {
                    let k = contrast(sc, hex(c));
                    assert!(k >= need, "{t:?} {what} auf {name}: {k:.2} < {need:.2}");
                }
            }
        }
    }
}

/// Relative Helligkeit nach WCAG.
fn luminance(c: u32) -> f32 {
    let lin = |v: u32| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin((c >> 16) & 0xFF) + 0.7152 * lin((c >> 8) & 0xFF) + 0.0722 * lin(c & 0xFF)
}

/// Kontrastverhältnis zweier Farben nach WCAG (1 bis 21).
pub fn contrast(a: u32, b: u32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Alle drei Kanäle um 10 % abdunkeln, bis die Farbe auf Weiß gut lesbar ist.
fn darken_for_paper(mut c: u32) -> u32 {
    while contrast(c, 0xFFFFFF) < 4.5 && c != 0 {
        let ch = |shift: u32| (((c >> shift) & 0xFF) as f32 * 0.9) as u32;
        c = (ch(16) << 16) | (ch(8) << 8) | ch(0);
    }
    c
}

/// Farben für den Druck auf weißem Papier, unabhängig vom Bildschirmdesign.
/// mono: Schwarzweißdruck, alles schwarz, Kommentare grau.
pub fn paper_syntax(mono: bool) -> Syntax {
    if mono {
        return Syntax {
            fg: 0, bg: 0xFFFFFF, comment: 0x666666, string: 0, number: 0, keyword: 0,
            typ: 0, pre: 0, op: 0, func: 0, bad: 0, attr: 0, inserted: 0,
        };
    }
    let l = syntax(ThemeId::Light);
    let d = darken_for_paper;
    Syntax {
        fg: 0, bg: 0xFFFFFF, comment: d(l.comment), string: d(l.string), number: d(l.number),
        keyword: d(l.keyword), typ: d(l.typ), pre: d(l.pre), op: d(l.op), func: d(l.func),
        bad: d(l.bad), attr: d(l.attr), inserted: d(l.inserted),
    }
}
