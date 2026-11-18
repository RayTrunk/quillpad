//! Updater: fragt bei GitHub das neueste Release ab und vergleicht es mit der eigenen Version.
//! Ist eine neuere da, bietet das Update-Fenster an, sie zu installieren: `kind` erkennt die
//! Installationsart und wählt die Release-Datei, `download` lädt sie im Hintergrund und prüft sie
//! gegen SHA256SUMS.txt, `install` ersetzt beim Schließen von Quillpad die Programmdatei (oder
//! startet das Setup) und startet die neue Version. Geht das nicht, bleibt die Download-Seite.

pub mod download;
pub mod install;
pub mod kind;

use serde::Deserialize;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

/// Repository auf GitHub, dessen Releases geprüft werden.
pub const REPO: &str = "RayTrunk/quillpad";
pub const REPO_URL: &str = "https://github.com/RayTrunk/quillpad";
pub const SITE_URL: &str = "https://raytrunk.github.io/quillpad/";
/// Automatisch wird höchstens einmal in diesem Abstand gesucht.
pub const AUTO_INTERVAL_SECS: i64 = 24 * 60 * 60;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub notes: String,
    pub assets: Vec<Asset>,
}

/// Eine Datei, die an einem Release hängt.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// Name der Prüfsummen-Datei im Release.
pub const SUMS_NAME: &str = "SHA256SUMS.txt";

/// Welche Release-Datei zu dieser Installation passt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Platform {
    WindowsSetup,
    WindowsPortable,
    Linux,
}

/// Dateiname im Release, z. B. "quillpad-0.11.0-windows-x64-setup.exe".
pub fn asset_name(version: &str, p: Platform) -> String {
    let suffix = match p {
        Platform::WindowsSetup => "windows-x64-setup.exe",
        Platform::WindowsPortable => "windows-x64.exe",
        Platform::Linux => "linux-x64.tar.gz",
    };
    format!("quillpad-{version}-{suffix}")
}

pub fn find_asset<'a>(r: &'a Release, name: &str) -> Option<&'a Asset> {
    r.assets.iter().find(|a| a.name == name)
}

/// Sucht in einer SHA256SUMS-Datei ("<hex> *<name>" oder "<hex>  <name>") den Eintrag zu `name`.
pub fn expected_sha256(sums: &str, name: &str) -> Option<[u8; 32]> {
    sums.lines().find_map(|line| {
        let (hex, rest) = line.trim().split_once(char::is_whitespace)?;
        if rest.trim().trim_start_matches('*') != name || hex.len() != 64 {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        Some(out)
    })
}

pub fn sha256_file(p: &std::path::Path) -> std::io::Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(p)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize().into())
}

pub enum Outcome {
    Newer(Release),
    UpToDate,
    Failed(String),
}

/// "v1.2.3", "1.2" oder "1.2.3-beta" → (1, 2, 3). Zusätze hinter - oder + zählen nicht.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let core = s.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut next = |required: bool| match parts.next() {
        Some(p) => p.parse::<u64>().ok(),
        None if !required => Some(0),
        None => None,
    };
    let v = (next(true)?, next(false)?, next(false)?);
    parts.next().is_none().then_some(v)
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    matches!((parse_version(remote), parse_version(local)), (Some(r), Some(l)) if r > l)
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[cfg(test)]
fn parse_release(json: &str) -> Result<Release, String> {
    let r: ApiRelease = serde_json::from_str(json).map_err(|e| crate::t!("update_msg.unreadable", error = e))?;
    Ok(release_from_api(r))
}

fn release_from_api(r: ApiRelease) -> Release {
    Release {
        version: r.tag_name.trim_start_matches(['v', 'V']).to_string(),
        url: r.html_url,
        notes: r.body.unwrap_or_default(),
        assets: r
            .assets
            .into_iter()
            .map(|a| Asset { name: a.name, url: a.browser_download_url, size: a.size })
            .collect(),
    }
}

/// Adresse der Release-Abfrage; `QUILLPAD_UPDATE_API` ersetzt sie (für Tests).
fn api_url() -> String {
    std::env::var("QUILLPAD_UPDATE_API")
        .unwrap_or_else(|_| format!("https://api.github.com/repos/{REPO}/releases/latest"))
}

fn fetch_latest() -> Result<Release, String> {
    let url = api_url();
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
    let response = agent
        .get(&url)
        .set("User-Agent", "Quillpad-Update-Check")
        .set("Accept", "application/vnd.github+json")
        .call();
    let r: ApiRelease = match response {
        Ok(r) => r.into_json().map_err(|e| crate::t!("update_msg.unreadable", error = e))?,
        Err(ureq::Error::Status(404, _)) => return Err(crate::t!("update_msg.no_release")),
        Err(ureq::Error::Status(code, _)) => return Err(crate::t!("update_msg.http_error", code = code)),
        Err(e) => return Err(crate::t!("update_msg.no_connection", error = e)),
    };
    Ok(release_from_api(r))
}

/// Fragt im Hintergrund nach; das Fenster wird neu gezeichnet, sobald die Antwort da ist.
pub fn check_in_background(ctx: egui::Context) -> Receiver<Outcome> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let outcome = match fetch_latest() {
            Ok(r) if is_newer(&r.version, VERSION) => Outcome::Newer(r),
            Ok(_) => Outcome::UpToDate,
            Err(e) => Outcome::Failed(e),
        };
        let _ = tx.send(outcome);
        ctx.request_repaint();
    });
    rx
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_and_compared_by_number() {
        assert_eq!(parse_version("v0.9.0"), Some((0, 9, 0)));
        assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("1.0.0-beta.1"), Some((1, 0, 0)));
        assert_eq!(parse_version("eins"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(is_newer("v0.10.0", "0.9.0"), "10 ist größer als 9, nicht kleiner");
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("v0.9.0", "0.9.0"));
        assert!(!is_newer("0.8.5", "0.9.0"));
        assert!(!is_newer("kaputt", "0.9.0"));
    }

    #[test]
    fn asset_names_follow_the_release_files() {
        assert_eq!(asset_name("0.11.0", Platform::WindowsSetup), "quillpad-0.11.0-windows-x64-setup.exe");
        assert_eq!(asset_name("0.11.0", Platform::WindowsPortable), "quillpad-0.11.0-windows-x64.exe");
        assert_eq!(asset_name("0.11.0", Platform::Linux), "quillpad-0.11.0-linux-x64.tar.gz");
    }

    #[test]
    fn checksum_lines_in_both_sha256sum_formats() {
        let a = "ab".repeat(32);
        let b = "CD".repeat(32); // Großbuchstaben
        let sums = format!("{a} *quillpad-0.11.0-windows-x64.exe\r\n{b}  quillpad-0.11.0-linux-x64.tar.gz\r\n");
        assert_eq!(expected_sha256(&sums, "quillpad-0.11.0-windows-x64.exe"), Some([0xab; 32]));
        assert_eq!(expected_sha256(&sums, "quillpad-0.11.0-linux-x64.tar.gz"), Some([0xcd; 32]));
        assert_eq!(expected_sha256(&sums, "quillpad-0.11.0-windows-x64-setup.exe"), None);
        assert_eq!(expected_sha256(&sums, "windows-x64.exe"), None, "nur der ganze Name");
        assert_eq!(expected_sha256("zu-kurz *x.exe", "x.exe"), None);
    }

    #[test]
    fn release_json_with_assets_is_read() {
        let json = r#"{"tag_name":"v0.11.0","html_url":"https://github.com/RayTrunk/quillpad/releases/tag/v0.11.0",
          "body":"x","assets":[{"name":"SHA256SUMS.txt","browser_download_url":"https://e/s","size":300}]}"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.version, "0.11.0");
        assert_eq!(find_asset(&r, SUMS_NAME).unwrap().url, "https://e/s");
        assert!(find_asset(&r, "fehlt.exe").is_none());
    }

    #[test]
    fn file_checksum() {
        let p = std::env::temp_dir().join(format!("quillpad-sha-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap()[..4], [0xba, 0x78, 0x16, 0xbf]); // SHA-256("abc")
        std::fs::remove_file(p).unwrap();
    }

    /// Fragt wirklich bei GitHub nach. Nur auf Wunsch: cargo test -- --ignored live_release
    #[test]
    #[ignore]
    fn live_release_can_be_read() {
        let r = fetch_latest().expect("Release lesbar");
        println!("neuestes Release: {} ({})", r.version, r.url);
        assert!(parse_version(&r.version).is_some(), "Versionsnummer lesbar: {}", r.version);
        assert!(r.url.starts_with(REPO_URL), "{}", r.url);
    }
}
