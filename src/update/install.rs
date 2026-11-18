//! Ersetzen der Programmdatei und Neustart. Beim Installer startet das Setup selbst; bei
//! portabler Datei und unter Linux wird die laufende Datei getauscht und die neue Version mit
//! `--after-update <pid>` gestartet.

use super::download::Prepared;
use super::kind::InstallKind;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Startet ein Programm; als Funktionszeiger, damit Tests eine Attrappe einsetzen können.
pub type Spawn = fn(&Path, &[OsString]) -> std::io::Result<()>;

/// Kennzeichen für das Setup: Aufruf kommt vom Updater (siehe Installer-Skript).
pub const SETUP_FLAG: &str = "/QUILLPADUPDATE";
/// Startargument der neuen Version: auf das Ende der alten warten.
pub const AFTER_UPDATE_FLAG: &str = "--after-update";

pub fn spawn_detached(prog: &Path, args: &[OsString]) -> std::io::Result<()> {
    // Kein Shell-Text: Programm und Argumente gehen einzeln an den Prozess. Auf das Kind wird
    // nicht gewartet.
    std::process::Command::new(prog).args(args).spawn().map(|_| ())
}

/// Schalter für das Setup; im Skript dient `/QUILLPADUPDATE` als Erkennung des Updater-Aufrufs.
pub fn setup_args(all_users: bool) -> Vec<OsString> {
    let scope = if all_users { "/ALLUSERS" } else { "/CURRENTUSER" };
    ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", scope, SETUP_FLAG].map(OsString::from).to_vec()
}

/// `quillpad.exe` → `quillpad.exe.old`.
pub fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

fn restart_args() -> Vec<OsString> {
    vec![OsString::from(AFTER_UPDATE_FLAG), OsString::from(std::process::id().to_string())]
}

pub fn apply(p: &Prepared, spawn: Spawn) -> Result<(), String> {
    match p.kind {
        InstallKind::Installer { all_users } => {
            spawn(&p.staged, &setup_args(all_users)).map_err(|e| e.to_string())
        }
        InstallKind::Portable => {
            let old = old_path(&p.target);
            let _ = std::fs::remove_file(&old);
            // Eine laufende exe lässt sich unter Windows umbenennen, aber nicht überschreiben.
            std::fs::rename(&p.target, &old).map_err(|e| e.to_string())?;
            // Kopieren statt Umbenennen: die Quelle kann auf einem anderen Laufwerk liegen.
            if let Err(e) = std::fs::copy(&p.staged, &p.target) {
                let _ = std::fs::remove_file(&p.target);
                // Klappt auch das Zurückbenennen nicht, muss der Nutzer wissen, wo das Programm liegt.
                return Err(match std::fs::rename(&old, &p.target) {
                    Ok(()) => e.to_string(),
                    Err(re) => crate::t!(
                        "update_msg.restore_failed",
                        error = e,
                        restore_error = re,
                        old = old.display()
                    ),
                });
            }
            let _ = std::fs::remove_file(&p.staged);
            // Die neue Version liegt schon; scheitert nur der Start, startet der Nutzer von Hand.
            let _ = spawn(&p.target, &restart_args());
            Ok(())
        }
        InstallKind::Linux => {
            std::fs::rename(&p.staged, &p.target).map_err(|e| e.to_string())?;
            let _ = spawn(&p.target, &restart_args());
            Ok(())
        }
    }
}

/// Löscht die beim letzten Update übrig gebliebene `.old`-Datei; Fehler sind egal. Nur unter
/// Windows entsteht sie (portabel).
#[cfg(any(windows, test))]
pub fn remove_leftover(exe: &Path) {
    let _ = std::fs::remove_file(old_path(exe));
}

/// Wartet höchstens `timeout`, bis der Prozess `pid` beendet ist. Ist er schon weg
/// (oder nicht zu öffnen), kehrt die Funktion sofort zurück.
#[cfg(windows)]
pub fn wait_for_exit(pid: u32, timeout: Duration) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    // SAFETY: Handle wird nur hier geöffnet, gewartet und wieder geschlossen.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return };
        WaitForSingleObject(h, timeout.as_millis().min(u32::MAX as u128 - 1) as u32);
        let _ = CloseHandle(h);
    }
}

#[cfg(not(windows))]
pub fn wait_for_exit(pid: u32, timeout: Duration) {
    let proc_dir = PathBuf::from(format!("/proc/{pid}"));
    let start = std::time::Instant::now();
    while proc_dir.exists() && start.elapsed() < timeout {
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Instant;

    static CALLS: Mutex<Vec<(PathBuf, Vec<OsString>)>> = Mutex::new(Vec::new());

    fn fake_spawn(prog: &Path, args: &[OsString]) -> std::io::Result<()> {
        CALLS.lock().unwrap().push((prog.to_path_buf(), args.to_vec()));
        Ok(())
    }

    fn calls_for(prog: &Path) -> Vec<Vec<OsString>> {
        CALLS.lock().unwrap().iter().filter(|(p, _)| p == prog).map(|(_, a)| a.clone()).collect()
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quillpad-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn installer_gets_silent_switches() {
        assert_eq!(
            setup_args(true),
            ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/ALLUSERS", "/QUILLPADUPDATE"]
                .map(OsString::from)
        );
        assert_eq!(setup_args(false)[3], OsString::from("/CURRENTUSER"));
    }

    #[test]
    fn installer_apply_spawns_setup() {
        let d = temp("setup");
        let staged = d.join("setup.exe");
        let p = Prepared {
            kind: InstallKind::Installer { all_users: false },
            target: d.join("quillpad.exe"),
            staged: staged.clone(),
        };
        apply(&p, fake_spawn).unwrap();
        assert_eq!(calls_for(&staged), vec![setup_args(false)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn old_path_appends_old() {
        assert_eq!(old_path(Path::new("C:/x/quillpad.exe")), PathBuf::from("C:/x/quillpad.exe.old"));
    }

    #[test]
    fn portable_swap_in_folder_with_spaces_and_leftover() {
        let d = temp("portable");
        let dir = d.join("Jürgen Müller Tools");
        let other = d.join("tmp");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let target = dir.join("quillpad.exe");
        std::fs::write(&target, b"alt").unwrap();
        std::fs::write(old_path(&target), b"uralt").unwrap();
        let staged = other.join("new.exe");
        std::fs::write(&staged, b"neu").unwrap();
        let p = Prepared { kind: InstallKind::Portable, target: target.clone(), staged: staged.clone() };
        apply(&p, fake_spawn).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"neu");
        assert_eq!(std::fs::read(old_path(&target)).unwrap(), b"alt");
        assert!(!staged.exists());
        let want = vec![OsString::from("--after-update"), OsString::from(std::process::id().to_string())];
        assert_eq!(calls_for(&target), vec![want]);
        remove_leftover(&target);
        assert!(!old_path(&target).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_copy_restores_the_old_file() {
        let d = temp("failcopy");
        let target = d.join("quillpad.exe");
        std::fs::write(&target, b"alt").unwrap();
        let p = Prepared { kind: InstallKind::Portable, target: target.clone(), staged: d.join("fehlt.exe") };
        assert!(apply(&p, fake_spawn).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"alt");
        assert!(!old_path(&target).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn linux_swap_renames_over_target() {
        let d = temp("linux");
        let target = d.join("quillpad-linux");
        let staged = d.join(".quillpad-update-new");
        std::fs::write(&target, b"alt").unwrap();
        std::fs::write(&staged, b"neu").unwrap();
        let p = Prepared { kind: InstallKind::Linux, target: target.clone(), staged: staged.clone() };
        apply(&p, fake_spawn).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"neu");
        assert!(!staged.exists());
        assert_eq!(calls_for(&target).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn wait_for_exit_returns_for_dead_pid() {
        #[cfg(windows)]
        let mut child = std::process::Command::new("cmd").args(["/C", "exit", "0"]).spawn().unwrap();
        #[cfg(unix)]
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        let t = Instant::now();
        wait_for_exit(pid, Duration::from_secs(5));
        assert!(t.elapsed() < Duration::from_secs(1));
    }
}
