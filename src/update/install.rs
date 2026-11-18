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

/// Benennt eine Datei um; als Funktionszeiger, damit Tests ein Scheitern erzwingen können.
type Rename = fn(&Path, &Path) -> std::io::Result<()>;

/// Warum die Installation gescheitert ist.
#[derive(Debug, PartialEq)]
pub enum InstallError {
    /// Nichts verändert bzw. alles zurückgeholt: die bisherige Version liegt am alten Platz.
    Failed(String),
    /// Kopieren und Zurückbenennen sind gescheitert: Die bisherige Version liegt unter `old`,
    /// die neue noch unter `staged`; am Programmpfad liegt keine Datei.
    RollbackFailed { error: String, restore_error: String, old: PathBuf, staged: PathBuf },
}

pub fn apply(p: &Prepared, spawn: Spawn) -> Result<(), InstallError> {
    apply_with(p, spawn, |from, to| std::fs::rename(from, to))
}

fn apply_with(p: &Prepared, spawn: Spawn, rename: Rename) -> Result<(), InstallError> {
    let failed = |e: std::io::Error| InstallError::Failed(e.to_string());
    match p.kind {
        InstallKind::Installer { all_users } => spawn(&p.staged, &setup_args(all_users)).map_err(failed),
        InstallKind::Portable => {
            let old = old_path(&p.target);
            let _ = std::fs::remove_file(&old);
            // Eine laufende exe lässt sich unter Windows umbenennen, aber nicht überschreiben.
            rename(&p.target, &old).map_err(failed)?;
            // Kopieren statt Umbenennen: die Quelle kann auf einem anderen Laufwerk liegen.
            if let Err(e) = std::fs::copy(&p.staged, &p.target) {
                let _ = std::fs::remove_file(&p.target);
                // Klappt auch das Zurückbenennen nicht, muss der Nutzer wissen, wo beide Dateien liegen.
                return Err(match rename(&old, &p.target) {
                    Ok(()) => failed(e),
                    Err(re) => InstallError::RollbackFailed {
                        error: e.to_string(),
                        restore_error: re.to_string(),
                        old,
                        staged: p.staged.clone(),
                    },
                });
            }
            let _ = std::fs::remove_file(&p.staged);
            // Die neue Version liegt schon; scheitert nur der Start, startet der Nutzer von Hand.
            let _ = spawn(&p.target, &restart_args());
            Ok(())
        }
        InstallKind::Linux => {
            rename(&p.staged, &p.target).map_err(failed)?;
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
        assert!(matches!(apply(&p, fake_spawn), Err(InstallError::Failed(_))));
        assert_eq!(std::fs::read(&target).unwrap(), b"alt");
        assert!(!old_path(&target).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_rollback_keeps_both_files_and_says_where() {
        thread_local!(static RENAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        // Erstes Umbenennen (exe → .old) klappt, das Zurückbenennen scheitert.
        fn rename_once(from: &Path, to: &Path) -> std::io::Result<()> {
            let n = RENAMES.with(|c| {
                c.set(c.get() + 1);
                c.get()
            });
            if n == 1 {
                std::fs::rename(from, to)
            } else {
                Err(std::io::Error::other("gesperrt"))
            }
        }
        let d = temp("rollback");
        let target = d.join("quillpad.exe");
        std::fs::write(&target, b"alt").unwrap();
        let staged = d.join("fehlt.exe");
        let p = Prepared { kind: InstallKind::Portable, target: target.clone(), staged: staged.clone() };
        match apply_with(&p, fake_spawn, rename_once) {
            Err(InstallError::RollbackFailed { restore_error, old, staged: s, .. }) => {
                assert_eq!(restore_error, "gesperrt");
                assert_eq!(old, old_path(&target));
                assert_eq!(s, staged);
            }
            other => panic!("RollbackFailed erwartet: {other:?}"),
        }
        assert_eq!(std::fs::read(old_path(&target)).unwrap(), b"alt", "bisherige Version als .old");
        assert!(calls_for(&target).is_empty());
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
