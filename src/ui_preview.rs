//! Markdown-Vorschau in der rechten Hälfte. Gezeigt wird immer das aktive Dokument von
//! Bereich 0; der Text wird nur bei geänderter Fassung neu geholt. Bilder kommen nur als
//! lokale Dateien relativ zum Dokumentordner (es ist kein Lader für das Netz installiert).

use crate::app::App;
use crate::doc::{DocId, Document};
use crate::theme;
use crate::ui_chrome::{chrome, VIEW_STRIP_H};
use egui::{pos2, vec2, Align2, FontId, Rect, ScrollArea, Stroke, StrokeKind, Ui, UiBuilder};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

#[derive(Default)]
pub struct Preview {
    pub cache: CommonMarkCache,
    text: Option<(DocId, u64, String)>,
    content_h: f32,
    /// Letzte Zeile oben links, damit nur eine Änderung dort die Vorschau mitnimmt.
    last_top: Option<f64>,
}

pub fn is_markdown(doc: &Document) -> bool {
    doc.hl.language.as_deref() == Some("Markdown")
}

/// Ist das aktive Dokument von Bereich 0 (das, was die Vorschau zeigt) Markdown?
pub fn pane0_is_markdown(app: &App) -> bool {
    let p = &app.panes[0];
    p.tabs.get(p.active.min(p.tabs.len().saturating_sub(1))).and_then(|v| app.docs.get(&v.doc)).is_some_and(is_markdown)
}

/// Ordner des Dokuments als `file://`-Adresse mit Schrägstrich am Ende.
fn base_uri(doc: &Document) -> Option<String> {
    let dir = doc.path.as_ref()?.parent()?.to_string_lossy().replace('\\', "/");
    let dir = dir.trim_start_matches("//?/");
    let lead = if dir.starts_with('/') { "" } else { "/" };
    Some(format!("file://{lead}{}/", dir.trim_end_matches('/')))
}

pub fn draw_preview(app: &mut App, ui: &mut Ui, rect: Rect) {
    let theme_id = app.settings.theme;
    let c = chrome(theme_id);
    let pal = app.palette();
    let strip = Rect::from_min_size(rect.min, vec2(rect.width(), VIEW_STRIP_H));
    let outer = Rect::from_min_max(pos2(rect.left(), rect.top() + VIEW_STRIP_H), rect.max);
    let inner = if theme_id.retro() {
        theme::bevel(ui.painter(), outer, false);
        outer.shrink(2.0)
    } else {
        ui.painter().rect_stroke(outer, 0.0, Stroke::new(1.0_f32, c.line), StrokeKind::Inside);
        outer.shrink(1.0)
    };
    ui.painter().rect_filled(inner, 0.0, pal.bg);

    let Some(mut pv) = app.md_preview.take() else { return };
    let view = app.panes[0].tabs.get(app.panes[0].active.min(app.panes[0].tabs.len().saturating_sub(1)));
    let doc = view.and_then(|v| app.docs.get(&v.doc).map(|d| (v, d)));
    let Some((view, doc)) = doc else {
        app.md_preview = Some(pv);
        return;
    };
    ui.painter().text(
        pos2(strip.left() + 8.0, strip.center().y),
        Align2::LEFT_CENTER,
        crate::t!("md.title", name = doc.name()),
        FontId::proportional(13.0),
        c.text_dim,
    );

    let mut child = ui.new_child(UiBuilder::new().max_rect(inner.shrink(6.0)).id_salt("md_preview_body"));
    if doc.large || !is_markdown(doc) {
        let msg = if doc.large { crate::t!("md.large") } else { crate::t!("md.not_markdown") };
        child.colored_label(c.text_dim, msg);
        app.md_preview = Some(pv);
        return;
    }
    let mut reset_scroll = false;
    if !matches!(&pv.text, Some((id, rev, _)) if *id == doc.id && *rev == doc.rev) {
        if !matches!(&pv.text, Some((id, _, _)) if *id == doc.id) {
            // Anderes Dokument: Scrollstand nicht mitnehmen.
            pv.last_top = None;
            pv.content_h = 0.0;
            reset_scroll = true;
        }
        pv.text = Some((doc.id, doc.rev, doc.full_text()));
    }
    // Mitscrollen anteilig: Zeile oben links geteilt durch die größte erlaubte.
    let mut offset = None;
    if app.metrics.is_some() && pv.last_top != Some(view.top_row) {
        let line_h = app.metrics.as_ref().map_or(16.0, |m| m.line_h);
        let rows_fit = ((rect.height() - VIEW_STRIP_H) / line_h).floor().max(1.0) as f64;
        let max_top = (view.map.total_rows(doc) as f64 - rows_fit).max(0.0);
        let frac = if max_top > 0.0 { (view.top_row / max_top).clamp(0.0, 1.0) } else { 0.0 };
        if pv.last_top.is_some() {
            offset = Some((frac as f32 * (pv.content_h - inner.height()).max(0.0)).max(0.0));
        }
        pv.last_top = Some(view.top_row);
    }
    let mut viewer = CommonMarkViewer::new();
    if let Some(uri) = base_uri(doc) {
        viewer = viewer.default_implicit_uri_scheme(uri);
    }
    child.visuals_mut().override_text_color = Some(pal.fg);
    let mut area = ScrollArea::vertical().id_salt("md_preview").auto_shrink([false, false]);
    if reset_scroll {
        offset = Some(0.0);
    }
    if let Some(y) = offset {
        area = area.vertical_scroll_offset(y);
    }
    let text = pv.text.as_ref().map_or("", |t| t.2.as_str());
    let out = area.show(&mut child, |ui| {
        viewer.show(ui, &mut pv.cache, text);
    });
    pv.content_h = out.content_size.y;
    app.md_preview = Some(pv);
}
