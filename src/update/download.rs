//! Download der Release-Datei, Prüfung gegen SHA256SUMS.txt und Bereitstellen (unter Linux
//! zusätzlich Entpacken). Installiert wird hier nichts; bei jedem Fehler bleibt nichts zurück.

use super::kind::{InstallKind, Plan};
use super::{expected_sha256, sha256_file};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

/// Obergrenze für jeden Download (Release-Datei und Prüfsummen).
pub const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;

/// Name der entpackten neuen Programmdatei unter Linux (im Ordner des Ziels).
const NEW_BINARY: &str = ".quillpad-update-new";

/// Fortschritt für die Anzeige; `cancel` setzt die Oberfläche.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub verifying: AtomicBool,
    pub cancel: AtomicBool,
}

/// Fertig geprüfte Datei, bereit zum Installieren.
#[derive(Debug)]
pub struct Prepared {
    pub kind: InstallKind,
    pub target: PathBuf,
    pub staged: PathBuf,
}

#[derive(Debug, PartialEq)]
pub enum JobError {
    Cancelled,
    Download(String),
    TooLarge,
    Checksum,
    Extract(String),
}

/// Laufender Hintergrundauftrag: Fortschritt zum Anzeigen, Ergebnis über `rx`.
pub struct Job {
    pub progress: Arc<Progress>,
    pub rx: Receiver<Result<Prepared, JobError>>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent("Quillpad-Update")
        .build()
}

/// Lädt `url` in `out`. Prüft Abbruch zwischen den Blöcken und die Obergrenze.
fn fetch(
    url: &str,
    cancel: &AtomicBool,
    progress: Option<&Progress>,
    tick: &dyn Fn(),
    out: &mut dyn Write,
) -> Result<(), JobError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(JobError::Cancelled);
    }
    let resp = agent().get(url).call().map_err(|e| match e {
        ureq::Error::Status(code, _) => JobError::Download(format!("HTTP {code}")),
        other => JobError::Download(other.to_string()),
    })?;
    let declared = resp.header("Content-Length").and_then(|v| v.trim().parse::<u64>().ok());
    if declared.is_some_and(|n| n > MAX_DOWNLOAD) {
        return Err(JobError::TooLarge);
    }
    if let Some(p) = progress {
        p.total.store(declared.unwrap_or(0), Ordering::SeqCst);
        p.done.store(0, Ordering::SeqCst);
    }
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut written: u64 = 0;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(JobError::Cancelled);
        }
        let n = reader.read(&mut buf).map_err(|e| JobError::Download(e.to_string()))?;
        if n == 0 {
            break;
        }
        written += n as u64;
        if written > MAX_DOWNLOAD {
            return Err(JobError::TooLarge);
        }
        out.write_all(&buf[..n]).map_err(|e| JobError::Download(e.to_string()))?;
        if let Some(p) = progress {
            p.done.store(written, Ordering::SeqCst);
        }
        tick();
    }
    if declared.is_some_and(|n| n != written) {
        return Err(JobError::Download(crate::t!("update_msg.connection_closed")));
    }
    Ok(())
}

/// Lädt `url` nach `dest`. Bei einem Fehler wird die Zieldatei wieder gelöscht.
fn download_file(url: &str, dest: &Path, progress: &Progress, tick: &dyn Fn()) -> Result<(), JobError> {
    let result = (|| {
        let mut f = std::fs::File::create(dest).map_err(|e| JobError::Download(e.to_string()))?;
        fetch(url, &progress.cancel, Some(progress), tick, &mut f)?;
        f.flush().map_err(|e| JobError::Download(e.to_string()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

/// Ordner für die heruntergeladene Datei: Windows im Temp-Ordner, Linux neben dem Ziel
/// (gleiches Dateisystem, damit das Ersetzen per Umbenennen klappt).
pub fn work_dir(plan: &Plan) -> PathBuf {
    match plan.kind {
        InstallKind::Linux => plan
            .target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir),
        _ => windows_work_dir(),
    }
}

/// Arbeitsordner für Setup und portable exe (immer derselbe Unterordner im Temp-Ordner).
fn windows_work_dir() -> PathBuf {
    std::env::temp_dir().join("quillpad-update")
}

/// Räumt beim Start den Windows-Arbeitsordner auf (das Setup bleibt nach dem Installieren liegen).
/// Best effort; angefasst wird nur der Inhalt dieses einen Ordners.
#[cfg(windows)]
pub fn clean_work_dir() {
    clear_dir_contents(&windows_work_dir());
}

/// Löscht alles *in* `dir` (nicht den Ordner selbst); Fehler werden ignoriert.
#[cfg(any(windows, test))]
fn clear_dir_contents(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let _ = if is_dir { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

/// Lädt Prüfsummen und Datei, prüft die SHA-256 und stellt die Datei bereit (ohne Neuzeichnen;
/// das Programm nutzt `start`).
#[cfg(test)]
pub fn prepare(plan: &Plan, work_dir: &Path, progress: &Progress) -> Result<Prepared, JobError> {
    prepare_with(plan, work_dir, progress, &|| {})
}

fn prepare_with(
    plan: &Plan,
    work_dir: &Path,
    progress: &Progress,
    tick: &dyn Fn(),
) -> Result<Prepared, JobError> {
    std::fs::create_dir_all(work_dir).map_err(|e| JobError::Download(e.to_string()))?;
    let part = work_dir.join(format!("{}.part", plan.asset.name));
    let fin = work_dir.join(&plan.asset.name);
    let new_bin = work_dir.join(NEW_BINARY);
    let result = run(plan, &part, &fin, &new_bin, progress, tick);
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::remove_file(&new_bin);
        // Die Release-Datei nur dort löschen, wo der Ordner uns gehört (nicht unter Linux).
        if plan.kind != InstallKind::Linux {
            let _ = std::fs::remove_file(&fin);
        }
    }
    result
}

fn run(
    plan: &Plan,
    part: &Path,
    fin: &Path,
    new_bin: &Path,
    progress: &Progress,
    tick: &dyn Fn(),
) -> Result<Prepared, JobError> {
    progress.verifying.store(false, Ordering::SeqCst);
    // Prüfsummen zuerst: fehlt die Zeile, wird die große Datei gar nicht erst geladen.
    let mut sums = Vec::new();
    fetch(&plan.sums.url, &progress.cancel, None, tick, &mut sums)?;
    let sums = String::from_utf8_lossy(&sums);
    let expected = expected_sha256(&sums, &plan.asset.name).ok_or(JobError::Checksum)?;

    download_file(&plan.asset.url, part, progress, tick)?;

    if progress.cancel.load(Ordering::SeqCst) {
        return Err(JobError::Cancelled);
    }
    progress.verifying.store(true, Ordering::SeqCst);
    tick();
    let actual = sha256_file(part).map_err(|e| JobError::Download(e.to_string()));
    progress.verifying.store(false, Ordering::SeqCst);
    if actual? != expected {
        return Err(JobError::Checksum);
    }

    let staged = if plan.kind == InstallKind::Linux {
        // Der Ordner gehört dem Programm: dort nur `.part` und die neue Datei anfassen,
        // nie den Release-Dateinamen (könnte eine selbst abgelegte Datei sein).
        unpack(part, &plan.version, new_bin)?;
        let _ = std::fs::remove_file(part);
        new_bin.to_path_buf()
    } else {
        // Windows: eigener Ordner im Temp-Verzeichnis.
        let _ = std::fs::remove_file(fin);
        std::fs::rename(part, fin).map_err(|e| JobError::Download(e.to_string()))?;
        fin.to_path_buf()
    };
    Ok(Prepared { kind: plan.kind, target: plan.target.clone(), staged })
}

#[cfg(any(unix, test))]
fn unpack(tar_gz: &Path, version: &str, dest: &Path) -> Result<(), JobError> {
    extract_linux_binary(tar_gz, version, dest)
}

// Ein Linux-Plan kommt auf anderen Systemen nicht vor.
#[cfg(not(any(unix, test)))]
fn unpack(_: &Path, _: &str, _: &Path) -> Result<(), JobError> {
    Err(JobError::Extract(crate::t!("update_msg.linux_only")))
}

/// Holt `quillpad-<version>/quillpad-linux` aus dem tar.gz nach `dest` (Rechte 755).
#[cfg(any(unix, test))]
pub fn extract_linux_binary(tar_gz: &Path, version: &str, dest: &Path) -> Result<(), JobError> {
    let result = extract_inner(tar_gz, version, dest);
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

#[cfg(any(unix, test))]
fn extract_inner(tar_gz: &Path, version: &str, dest: &Path) -> Result<(), JobError> {
    let err = |e: std::io::Error| JobError::Extract(e.to_string());
    let wanted = PathBuf::from(format!("quillpad-{version}/quillpad-linux"));
    let file = std::fs::File::open(tar_gz).map_err(err)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in archive.entries().map_err(err)? {
        let entry = entry.map_err(err)?;
        if entry.path().map_err(err)?.as_ref() != wanted.as_path() {
            continue;
        }
        // Nur eine gewöhnliche, nicht leere Datei (kein Symlink, kein leerer Eintrag).
        if !entry.header().entry_type().is_file() || entry.header().size().unwrap_or(0) == 0 {
            return Err(JobError::Extract(crate::t!("update_msg.invalid_in_archive", file = wanted.display())));
        }
        let mut out = std::fs::File::create(dest).map_err(err)?;
        std::io::copy(&mut entry.take(MAX_DOWNLOAD), &mut out).map_err(err)?;
        out.flush().map_err(err)?;
        drop(out);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755)).map_err(err)?;
        }
        return Ok(());
    }
    Err(JobError::Extract(crate::t!("update_msg.missing_in_archive", file = wanted.display())))
}

/// Startet Download und Prüfung in einem Thread; die Oberfläche wird bei Fortschritt und
/// am Ende neu gezeichnet.
pub fn start(plan: Plan, ctx: egui::Context) -> Job {
    let progress = Arc::new(Progress::default());
    let (tx, rx) = channel();
    let p = progress.clone();
    std::thread::spawn(move || {
        let dir = work_dir(&plan);
        let c = ctx.clone();
        let result = prepare_with(&plan, &dir, &p, &move || c.request_repaint());
        // Niemand wartet mehr (abgebrochen): die fertige Datei nicht liegen lassen.
        if let Err(std::sync::mpsc::SendError(Ok(prepared))) = tx.send(result) {
            let _ = std::fs::remove_file(&prepared.staged);
        }
        ctx.request_repaint();
    });
    Job { progress, rx }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::kind::{InstallKind, Plan};
    use crate::update::Asset;
    use sha2::{Digest, Sha256};
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// Kleiner HTTP-Server: antwortet je Pfad mit fest vorgegebenem Körper.
    fn serve(routes: HashMap<&'static str, Vec<u8>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                match path.as_str() {
                    "/broken" => {
                        let _ = s.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n0123456789",
                        );
                    }
                    "/huge" => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            MAX_DOWNLOAD + 1
                        );
                        let _ = s.write_all(head.as_bytes());
                    }
                    p => match routes.get(p) {
                        Some(body) => {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.write_all(body);
                        }
                        None => {
                            let _ = s.write_all(
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                    },
                }
            }
        });
        format!("http://{addr}")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("qp-dl-{}-{n}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn hex(data: &[u8]) -> String {
        Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn plan(base: &str, file_path: &str, name: &str) -> Plan {
        Plan {
            kind: InstallKind::Portable,
            target: PathBuf::from("quillpad.exe"),
            version: "0.11.0".into(),
            asset: Asset { name: name.into(), url: format!("{base}{file_path}"), size: 0 },
            sums: Asset { name: "SHA256SUMS.txt".into(), url: format!("{base}/sums"), size: 0 },
        }
    }

    fn is_empty(d: &Path) -> bool {
        std::fs::read_dir(d).unwrap().next().is_none()
    }

    const NAME: &str = "quillpad-0.11.0-windows-x64.exe";

    #[test]
    fn downloads_and_verifies() {
        let body = b"neue exe".to_vec();
        let sums = format!("{} *{NAME}\n", hex(&body));
        let base = serve(HashMap::from([("/sums", sums.into_bytes()), ("/file", body)]));
        let dir = temp_dir("ok");
        let p = Progress::default();
        let r = prepare(&plan(&base, "/file", NAME), &dir, &p).unwrap();
        assert_eq!(std::fs::read(&r.staged).unwrap(), b"neue exe");
        assert_eq!(r.kind, InstallKind::Portable);
        assert!(!dir.join(format!("{NAME}.part")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_checksum_leaves_nothing_behind() {
        let sums = format!("{} *{NAME}\n", "0".repeat(64));
        let base = serve(HashMap::from([
            ("/sums", sums.into_bytes()),
            ("/file", b"neue exe".to_vec()),
        ]));
        let dir = temp_dir("bad");
        let r = prepare(&plan(&base, "/file", NAME), &dir, &Progress::default());
        assert_eq!(r.unwrap_err(), JobError::Checksum);
        assert!(is_empty(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_line_is_a_checksum_error() {
        let sums = format!("{} *other.exe\n", "0".repeat(64));
        let base = serve(HashMap::from([
            ("/sums", sums.into_bytes()),
            ("/file", b"neue exe".to_vec()),
        ]));
        let dir = temp_dir("miss");
        let r = prepare(&plan(&base, "/file", NAME), &dir, &Progress::default());
        assert_eq!(r.unwrap_err(), JobError::Checksum);
        assert!(is_empty(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_connection_is_reported_and_cleaned_up() {
        let body = b"neue exe".to_vec();
        let sums = format!("{} *{NAME}\n", hex(&body));
        let base = serve(HashMap::from([("/sums", sums.into_bytes()), ("/file", body)]));
        let dir = temp_dir("broken");
        let r = prepare(&plan(&base, "/broken", NAME), &dir, &Progress::default());
        assert!(matches!(r, Err(JobError::Download(_))), "{r:?}");
        assert!(is_empty(&dir));
        let r = prepare(&plan(&base, "/file", NAME), &dir, &Progress::default());
        assert!(r.is_ok(), "{r:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn too_large_is_refused() {
        let body = b"neue exe".to_vec();
        let sums = format!("{} *{NAME}\n", hex(&body));
        let base = serve(HashMap::from([("/sums", sums.into_bytes())]));
        let dir = temp_dir("huge");
        let r = prepare(&plan(&base, "/huge", NAME), &dir, &Progress::default());
        assert_eq!(r.unwrap_err(), JobError::TooLarge);
        assert!(is_empty(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_stops_the_download() {
        let body = b"neue exe".to_vec();
        let sums = format!("{} *{NAME}\n", hex(&body));
        let base = serve(HashMap::from([("/sums", sums.into_bytes()), ("/file", body)]));
        let dir = temp_dir("cancel");
        let p = Progress::default();
        p.cancel.store(true, Ordering::SeqCst);
        let r = prepare(&plan(&base, "/file", NAME), &dir, &p);
        assert_eq!(r.unwrap_err(), JobError::Cancelled);
        assert!(is_empty(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn make_tar_gz(path: &Path, files: &[(&str, &[u8])]) {
        let enc = flate2::write::GzEncoder::new(
            std::fs::File::create(path).unwrap(),
            flate2::Compression::default(),
        );
        let mut b = tar::Builder::new(enc);
        for (name, data) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, name, *data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn own_release_file_name_in_linux_folder_is_never_touched() {
        let name = "quillpad-0.11.0-linux-x64.tar.gz";
        let dir = temp_dir("linux-own");
        let src = dir.join("src.tar.gz");
        make_tar_gz(&src, &[("quillpad-0.11.0/quillpad-linux", b"elf")]);
        let body = std::fs::read(&src).unwrap();
        let _ = std::fs::remove_file(&src);
        let user_file = dir.join(name);
        std::fs::write(&user_file, b"vom Benutzer").unwrap();

        let mut bad = plan("", "", name);
        bad.kind = InstallKind::Linux;
        let sums = format!("{} *{name}\n", "0".repeat(64));
        let base = serve(HashMap::from([
            ("/sums", sums.into_bytes()),
            ("/file", body.clone()),
        ]));
        bad = Plan {
            asset: Asset { name: name.into(), url: format!("{base}/file"), size: 0 },
            sums: Asset { name: "SHA256SUMS.txt".into(), url: format!("{base}/sums"), size: 0 },
            ..bad
        };
        let r = prepare(&bad, &dir, &Progress::default());
        assert_eq!(r.unwrap_err(), JobError::Checksum);
        assert_eq!(std::fs::read(&user_file).unwrap(), b"vom Benutzer");

        let sums = format!("{} *{name}\n", hex(&body));
        let base = serve(HashMap::from([("/sums", sums.into_bytes()), ("/file", body)]));
        let good = Plan {
            asset: Asset { name: name.into(), url: format!("{base}/file"), size: 0 },
            sums: Asset { name: "SHA256SUMS.txt".into(), url: format!("{base}/sums"), size: 0 },
            ..bad
        };
        let r = prepare(&good, &dir, &Progress::default()).unwrap();
        assert_eq!(std::fs::read(&r.staged).unwrap(), b"elf");
        assert_eq!(std::fs::read(&user_file).unwrap(), b"vom Benutzer");
        assert!(!dir.join(format!("{name}.part")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn linux_binary_is_extracted_from_the_archive() {
        let dir = temp_dir("tar");
        let tgz = dir.join("a.tar.gz");
        make_tar_gz(
            &tgz,
            &[
                ("quillpad-0.11.0/quillpad-linux", b"elf"),
                ("quillpad-0.11.0/README-LINUX.txt", b"readme"),
            ],
        );
        let dest = dir.join("neu");
        extract_linux_binary(&tgz, "0.11.0", &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"elf");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }

        let tgz2 = dir.join("b.tar.gz");
        make_tar_gz(&tgz2, &[("quillpad-0.11.0/README-LINUX.txt", b"readme")]);
        let dest2 = dir.join("neu2");
        let r = extract_linux_binary(&tgz2, "0.11.0", &dest2);
        assert!(matches!(r, Err(JobError::Extract(_))), "{r:?}");
        assert!(!dest2.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn symlink_or_empty_archive_entry_is_rejected() {
        let dir = temp_dir("tar-bad");
        // Leerer Eintrag unter dem gesuchten Namen.
        let empty = dir.join("leer.tar.gz");
        make_tar_gz(&empty, &[("quillpad-0.11.0/quillpad-linux", b"")]);
        let dest = dir.join("neu");
        let r = extract_linux_binary(&empty, "0.11.0", &dest);
        assert!(matches!(r, Err(JobError::Extract(_))), "{r:?}");
        assert!(!dest.exists());
        // Symlink unter dem gesuchten Namen.
        let link = dir.join("link.tar.gz");
        let enc = flate2::write::GzEncoder::new(std::fs::File::create(&link).unwrap(), flate2::Compression::default());
        let mut b = tar::Builder::new(enc);
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Symlink);
        h.set_size(0);
        h.set_mode(0o777);
        h.set_cksum();
        b.append_link(&mut h, "quillpad-0.11.0/quillpad-linux", "/etc/passwd").unwrap();
        b.into_inner().unwrap().finish().unwrap();
        let dest2 = dir.join("neu2");
        let r = extract_linux_binary(&link, "0.11.0", &dest2);
        assert!(matches!(r, Err(JobError::Extract(_))), "{r:?}");
        assert!(!dest2.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clearing_the_work_dir_only_removes_its_contents() {
        let dir = temp_dir("aufraeumen");
        let work = dir.join("quillpad-update");
        std::fs::create_dir_all(work.join("unter")).unwrap();
        std::fs::write(work.join("quillpad-0.11.0-windows-x64-setup.exe"), b"x").unwrap();
        std::fs::write(work.join("unter").join("a"), b"x").unwrap();
        let fremd = dir.join("fremd.txt");
        std::fs::write(&fremd, b"x").unwrap();
        clear_dir_contents(&work);
        assert!(work.is_dir());
        assert_eq!(std::fs::read_dir(&work).unwrap().count(), 0);
        assert!(fremd.exists(), "Nachbarn bleiben unberührt");
        clear_dir_contents(&dir.join("gibt-es-nicht"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
