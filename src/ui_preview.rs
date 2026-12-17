//! Markdown-Vorschau in der rechten Hälfte. Gezeigt wird immer das aktive Dokument von
//! Bereich 0; der Text wird nur bei geänderter Fassung neu geholt. Bilder kommen nur als
//! lokale Dateien aus dem Ordnerbaum des Dokuments (`LocalImageLoader`); einen Lader für das
//! Netz oder beliebige Dateien gibt es nicht.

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
    let too_big = doc.large || doc.text.len_bytes() > PREVIEW_MAX_BYTES;
    if too_big || !is_markdown(doc) {
        let msg = if too_big { crate::t!("md.large") } else { crate::t!("md.not_markdown") };
        child.colored_label(c.text_dim, msg);
        // Keine Kopie des Texts behalten (und keine anlegen).
        pv.text = None;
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
    *app.md_image_root.lock() = doc.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf());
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

/// Größere Texte (in Bytes) zeigt die Vorschau nicht: sie wird in jedem Bild neu aufgebaut.
pub const PREVIEW_MAX_BYTES: usize = 2 * 1024 * 1024;

/// Größte Bilddatei, die die Vorschau liest.
pub const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

/// Pfad ohne Dateisystemzugriff zusammenfassen: nur lokale, absolute Pfade (unter Windows mit
/// Laufwerksbuchstaben), `.`/`..` aufgelöst. UNC-Freigaben, `\\?\`/`\\.\`-Geräte, relative und
/// wurzellose Pfade sowie (unter Windows) Datenströme mit `:` gibt es nicht.
fn local_path(s: &str) -> Option<std::path::PathBuf> {
    use std::path::{Component, Path, PathBuf};
    let mut comps = Path::new(s).components();
    let mut out = PathBuf::new();
    #[cfg(windows)]
    {
        use std::path::Prefix;
        match comps.next()? {
            Component::Prefix(p) if matches!(p.kind(), Prefix::Disk(_)) => out.push(p.as_os_str()),
            _ => return None,
        }
    }
    if comps.next()? != Component::RootDir {
        return None;
    }
    out.push(std::path::MAIN_SEPARATOR_STR);
    for c in comps {
        match c {
            Component::Normal(n) => {
                if cfg!(windows) && n.to_string_lossy().contains(':') {
                    return None;
                }
                out.push(n);
            }
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Prefix(_) | Component::RootDir => return None,
        }
    }
    Some(out)
}

/// Ordner eines Dokuments als Wurzel für Bilder (ohne `\\?\` vor einem Laufwerk).
fn image_root(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let s = dir.to_string_lossy();
    local_path(s.strip_prefix(r"\\?\").unwrap_or(&s))
}

/// Die Datei hinter einer `file://`-Adresse, wenn die Vorschau sie lesen darf: lokal, im
/// Ordnerbaum von `root` (auch nach dem Auflösen von Verknüpfungen), eine gewöhnliche Datei und
/// höchstens `MAX_IMAGE_BYTES` groß. Vor dem ersten Dateizugriff ist schon geklärt, dass der Pfad
/// lokal ist und im Ordner liegt.
pub fn image_path(uri: &str, root: &std::path::Path) -> Option<std::path::PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // `file:///C:/…` unter Windows, `file:///home/…` sonst.
    let rest = if cfg!(windows) { rest.strip_prefix('/').unwrap_or(rest) } else { rest };
    let path = local_path(rest)?;
    let root = image_root(root)?;
    if !path.starts_with(&root) || path == root {
        return None;
    }
    let real = std::fs::canonicalize(&path).ok()?;
    if !real.starts_with(std::fs::canonicalize(&root).ok()?) {
        return None;
    }
    let meta = std::fs::metadata(&real).ok()?;
    (meta.is_file() && meta.len() <= MAX_IMAGE_BYTES).then_some(real)
}

/// Liest höchstens `MAX_IMAGE_BYTES`; wächst die Datei inzwischen darüber, gilt sie als zu groß.
fn read_image(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_IMAGE_BYTES).then_some(bytes)
}

type ImageEntry = (std::path::PathBuf, std::task::Poll<Result<std::sync::Arc<[u8]>, String>>);

/// Einziger Lader für Bilddateien: `file://` aus dem Ordner des Dokuments in der Vorschau, alles
/// andere (Netz, Freigaben, Geräte, zu große Dateien) bleibt ungeladen und egui zeigt den Platzhalter.
pub struct LocalImageLoader {
    /// Ordner des Dokuments, das die Vorschau gerade zeigt.
    pub root: std::sync::Arc<egui::mutex::Mutex<Option<std::path::PathBuf>>>,
    cache: std::sync::Arc<egui::mutex::Mutex<std::collections::HashMap<String, ImageEntry>>>,
}

impl LocalImageLoader {
    pub const ID: &'static str = egui::generate_loader_id!(LocalImageLoader);

    pub fn new(root: std::sync::Arc<egui::mutex::Mutex<Option<std::path::PathBuf>>>) -> Self {
        LocalImageLoader { root, cache: Default::default() }
    }
}

impl egui::load::BytesLoader for LocalImageLoader {
    fn id(&self) -> &str {
        Self::ID
    }

    fn load(&self, ctx: &egui::Context, uri: &str) -> egui::load::BytesLoadResult {
        use egui::load::{Bytes, BytesPoll, LoadError};
        use std::task::Poll;
        if !uri.starts_with("file://") {
            return Err(LoadError::NotSupported);
        }
        let Some(root) = self.root.lock().clone() else {
            return Err(LoadError::Loading("no document folder".into()));
        };
        let mut cache = self.cache.lock();
        match cache.get(uri) {
            Some((r, Poll::Ready(Ok(bytes)))) if *r == root => {
                return Ok(BytesPoll::Ready { size: None, bytes: Bytes::Shared(bytes.clone()), mime: None })
            }
            Some((r, Poll::Ready(Err(e)))) if *r == root => return Err(LoadError::Loading(e.clone())),
            Some((r, Poll::Pending)) if *r == root => return Ok(BytesPoll::Pending { size: None }),
            _ => {}
        }
        cache.insert(uri.to_owned(), (root.clone(), Poll::Pending));
        drop(cache);
        let (ctx, cache, uri) = (ctx.clone(), self.cache.clone(), uri.to_owned());
        let spawned = std::thread::Builder::new().name("md-image".into()).spawn(move || {
            let result = image_path(&uri, &root)
                .and_then(|p| read_image(&p))
                .map(std::sync::Arc::<[u8]>::from)
                .ok_or_else(|| "image not loaded".to_owned());
            cache.lock().insert(uri, (root, Poll::Ready(result)));
            ctx.request_repaint();
        });
        if spawned.is_err() {
            return Err(LoadError::Loading("image not loaded".into()));
        }
        Ok(BytesPoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().remove(uri);
    }

    fn forget_all(&self) {
        self.cache.lock().clear();
    }

    fn byte_size(&self) -> usize {
        self.cache.lock().values().map(|(_, e)| if let std::task::Poll::Ready(Ok(b)) = e { b.len() } else { 0 }).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quillpad-mdimg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bilder")).unwrap();
        d
    }

    /// `file://`-Adresse wie aus `base_uri` plus relativem Link.
    fn uri_in(root: &Path, rel: &str) -> String {
        let dir = root.to_string_lossy().replace('\\', "/");
        let lead = if dir.starts_with('/') { "" } else { "/" };
        format!("file://{lead}{dir}/{rel}")
    }

    #[test]
    fn relative_image_inside_the_folder_is_accepted() {
        let d = dir("ok");
        std::fs::write(d.join("a.png"), b"png").unwrap();
        std::fs::write(d.join("bilder").join("b.png"), b"png").unwrap();
        assert!(image_path(&uri_in(&d, "a.png"), &d).is_some());
        assert!(image_path(&uri_in(&d, "bilder/b.png"), &d).is_some());
        assert!(image_path(&uri_in(&d, "./bilder/../a.png"), &d).is_some());
        assert_eq!(read_image(&image_path(&uri_in(&d, "a.png"), &d).unwrap()).unwrap(), b"png");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unc_and_device_paths_are_refused_without_touching_them() {
        let d = dir("unc");
        for uri in [
            r"file://\\host\share\a.png",
            r"file://\host\share\a.png",
            "file:////host/share/a.png",
            "file://host/share/a.png",
            r"file:///\\?\C:\a.png",
            r"file:///\\.\PhysicalDrive0",
            r"file://\\?\UNC\host\share\a.png",
            "file:///./a.png",
            "file://a.png",
            "http://example.invalid/a.png",
        ] {
            assert_eq!(image_path(uri, &d), None, "{uri}");
        }
        // Auch ein Dokument im Ordner selbst verweist nicht über eine Freigabe hinaus.
        assert_eq!(image_path(r"file://\\host\share\a.png", Path::new(r"\\host\share")), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn non_files_are_refused() {
        let d = dir("nofile");
        std::fs::create_dir_all(d.join("ordner.png")).unwrap();
        assert_eq!(image_path(&uri_in(&d, "ordner.png"), &d), None, "Ordner");
        assert_eq!(image_path(&uri_in(&d, "fehlt.png"), &d), None, "fehlt");
        assert_eq!(image_path(&uri_in(&d, ""), &d), None, "der Ordner selbst");
        #[cfg(unix)]
        assert_eq!(image_path("file:///dev/zero", Path::new("/dev")), None, "Gerät");
        #[cfg(windows)]
        assert_eq!(image_path(&uri_in(&d, "a.png:strom"), &d), None, "Datenstrom");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn oversized_images_are_refused() {
        let d = dir("big");
        let f = std::fs::File::create(d.join("gross.png")).unwrap();
        f.set_len(MAX_IMAGE_BYTES + 1).unwrap();
        drop(f);
        std::fs::File::create(d.join("grenze.png")).unwrap().set_len(MAX_IMAGE_BYTES).unwrap();
        assert_eq!(image_path(&uri_in(&d, "gross.png"), &d), None);
        assert!(image_path(&uri_in(&d, "grenze.png"), &d).is_some());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn files_outside_the_document_folder_are_refused() {
        let d = dir("aussen");
        // Gleicher Anfang wie `d`: zählt trotzdem nicht als Unterordner.
        let other = d.with_file_name(format!("{}-nachbar", d.file_name().unwrap().to_string_lossy()));
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("x.png"), b"png").unwrap();
        let inner = d.join("bilder");
        // Nachbarordner absolut und über `..` aus dem Unterordner heraus.
        assert_eq!(image_path(&uri_in(&other, "x.png"), &inner), None);
        let name = other.file_name().unwrap().to_string_lossy();
        assert_eq!(image_path(&uri_in(&inner, &format!("../../{name}/x.png")), &inner), None);
        assert_eq!(image_path(&uri_in(&d, &format!("../{name}/x.png")), &d), None);
        assert_eq!(image_path(&uri_in(&other, "x.png"), &d), None);
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::remove_dir_all(&other).unwrap();
    }
}
