// Auch im Entwicklungsbau als Fensterprogramm: kein Konsolenfenster vor dem Editor.
#![cfg_attr(not(test), windows_subsystem = "windows")]
// Quillpad – © 2026 R. Trunk – GNU GPL v3 oder neuer (siehe LICENSE)

mod app;
mod codec;
mod commands;
mod csv;
mod diff;
mod doc;
mod editor;
mod fileio;
mod format;
mod highlight;
mod i18n;
mod icons;
mod instance;
mod keymap;
mod print;
mod search;
mod settings;
mod spell;
#[cfg(test)]
mod tests;
mod textops;
mod theme;
mod ui_chrome;
mod ui_find;
mod ui_panels;
mod ui_preview;
mod ui_print;
mod ui_table;
mod update;

use std::path::PathBuf;

/// Startoptionen. --screenshot und --state dienen der automatischen Prüfung.
#[derive(Default)]
struct Args {
    screenshot: Option<PathBuf>,
    state: Option<String>,
    /// Nach einem Update gestartet: PID der alten Instanz, auf deren Ende gewartet wird.
    after_update: Option<u32>,
    files: Vec<PathBuf>,
}

fn parse_args() -> Args {
    let mut a = Args::default();
    let mut it = std::env::args_os().skip(1);
    while let Some(x) = it.next() {
        match x.to_str() {
            Some("--screenshot") => a.screenshot = it.next().map(PathBuf::from),
            Some("--state") => a.state = it.next().and_then(|s| s.into_string().ok()),
            Some(update::install::AFTER_UPDATE_FLAG) => {
                a.after_update = it.next().and_then(|s| s.to_str().and_then(|s| s.parse().ok()));
            }
            _ => a.files.push(PathBuf::from(x)),
        }
    }
    a
}

/// Programmsymbol (Notizblatt mit Feder), dasselbe wie in der exe und im Installer.
fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/quillpad.png")).unwrap_or_default()
}

fn main() -> eframe::Result {
    let args = parse_args();
    let screenshot_mode = args.screenshot.is_some();
    // Die alte Instanz beendet sich gerade und darf die Dateien nicht mehr bekommen.
    if let Some(pid) = args.after_update {
        update::install::wait_for_exit(pid, std::time::Duration::from_secs(10));
    }
    // Erst nach dem Warten: vorher hält die alte Instanz die .old-Datei noch offen.
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        update::install::remove_leftover(&exe);
    }
    let storage = if screenshot_mode { None } else { settings::Storage::default_location() };
    if let (Some(st), None) = (&storage, args.after_update) {
        if instance::try_forward(st, &args.files) {
            return Ok(());
        }
    }
    // Das Setup eines früheren Updates liegt nach der Installation noch im Temp-Ordner.
    // Erst hier aufräumen: Ein zweiter Start, der nur weiterreicht, darf einem laufenden
    // Fenster die bereitgestellte Update-Datei nicht wegnehmen.
    #[cfg(windows)]
    if !screenshot_mode {
        update::download::clean_work_dir();
    }
    let loaded = storage.as_ref().map(|s| s.load_settings()).unwrap_or_default();
    i18n::set_lang(loaded.language.unwrap_or_else(i18n::system_lang));
    let size = if screenshot_mode { None } else { loaded.window }.unwrap_or([1000.0, 700.0]);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([420.0, 260.0])
            .with_title("Quillpad")
            // Unter Linux ordnet der Desktop das Fenster damit quillpad.desktop zu.
            .with_app_id("quillpad")
            .with_icon(std::sync::Arc::new(window_icon()))
            .with_drag_and_drop(true),
        // Unter Wayland (z. B. Hyprland) bekommt ein verdecktes Fenster, etwa auf einem anderen
        // Arbeitsbereich, keine Bildsignale mehr. Mit VSync blockiert dann das Zeichnen, das
        // Programm beantwortet die Pings des Compositors nicht und gilt als „nicht reagierend“.
        // Quillpad zeichnet ohnehin nur bei Bedarf neu, VSync bringt hier nichts.
        vsync: !cfg!(target_os = "linux"),
        ..Default::default()
    };
    eframe::run_native(
        "Quillpad",
        options,
        Box::new(move |cc| {
            let inbox = storage.as_ref().and_then(|st| instance::listen(st, cc.egui_ctx.clone()));
            let mut a = app::App::new(cc.egui_ctx.clone(), storage, loaded, args.files);
            a.inbox = inbox;
            a.shot = args.screenshot.map(app::Shot::new);
            if let Some(state) = args.state {
                a.apply_test_state(&state);
            }
            Ok(Box::new(a))
        }),
    )
}
