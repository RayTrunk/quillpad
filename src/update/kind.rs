//! Installationsart erkennen (Setup, portabel, Linux) und daraus den Update-Plan bilden.

use super::{asset_name, find_asset, Asset, Platform, Release, SUMS_NAME};
use std::path::{Path, PathBuf};

/// Wie diese Kopie von Quillpad auf den Rechner gekommen ist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InstallKind {
    Installer { all_users: bool },
    /// Entsteht nur unter Windows (exe ohne Setup-Eintrag).
    #[cfg_attr(not(windows), allow(dead_code))]
    Portable,
    Linux,
}

/// Warum keine Selbstaktualisierung möglich ist (dann: Hinweis bzw. Download-Seite).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fallback {
    MissingAsset,
    NotWritable,
    /// Entsteht nur unter Linux (Programmdatei gehört root).
    #[cfg_attr(not(unix), allow(dead_code))]
    PackageManaged,
}

/// Registry-Zweig, in dem der Setup-Eintrag steht.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub kind: InstallKind,
    /// Windows: die laufende exe; Linux: die aufgelöste Programmdatei.
    pub target: PathBuf,
    pub version: String,
    pub asset: Asset,
    pub sums: Asset,
}

/// Pfad zum Vergleich: ohne abschließenden Trenner, ohne Groß/Klein-Unterschied.
#[cfg(any(windows, test))]
fn normalized(p: &Path) -> String {
    p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase()
}

/// Legt im Ordner eine Probedatei an und löscht sie wieder.
fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".quillpad-write-test-{}", std::process::id()));
    let ok = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Setup-Eintrag (HKLM zuerst, dann HKCU) zählt nur, wenn er auf den Ordner der exe zeigt.
#[cfg(any(windows, test))]
pub fn detect_windows(
    exe: &Path,
    reg: &dyn Fn(Hive) -> Option<PathBuf>,
) -> Result<InstallKind, Fallback> {
    let dir = exe.parent().ok_or(Fallback::NotWritable)?;
    for hive in [Hive::LocalMachine, Hive::CurrentUser] {
        if reg(hive).is_some_and(|loc| normalized(&loc) == normalized(dir)) {
            return Ok(InstallKind::Installer { all_users: hive == Hive::LocalMachine });
        }
    }
    if dir_writable(dir) {
        Ok(InstallKind::Portable)
    } else {
        Err(Fallback::NotWritable)
    }
}

/// Liest `InstallLocation` des Setup-Eintrags aus der Registry.
#[cfg(windows)]
pub fn registry_install_location(h: Hive) -> Option<PathBuf> {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ,
    };
    let root = match h {
        Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        Hive::CurrentUser => HKEY_CURRENT_USER,
    };
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C3E5A12-4B8D-4F2A-9E61-2D5C8B7A9F30}_is1");
    let value = w!("InstallLocation");
    // Erst die Größe in Bytes erfragen, dann lesen.
    let mut bytes = 0u32;
    // SAFETY: Zeiger zeigen auf lebende lokale Werte; `buf` hat `bytes` Bytes Platz.
    unsafe {
        if RegGetValueW(root, key, value, RRF_RT_REG_SZ, None, None, Some(&mut bytes)).is_err()
            || bytes == 0
        {
            return None;
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        if RegGetValueW(
            root,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .is_err()
        {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

/// Löst Symlinks auf und prüft, ob wir die Datei und ihren Ordner selbst ersetzen dürfen.
#[cfg(unix)]
pub fn check_linux_target(exe: &Path) -> Result<PathBuf, Fallback> {
    use std::os::unix::fs::MetadataExt;
    let real = exe.canonicalize().map_err(|_| Fallback::NotWritable)?;
    let owner = std::fs::metadata(&real).map_err(|_| Fallback::NotWritable)?.uid();
    // SAFETY: getuid hat keine Voraussetzungen und kann nicht fehlschlagen.
    if owner != unsafe { libc::getuid() } {
        return Err(if owner == 0 { Fallback::PackageManaged } else { Fallback::NotWritable });
    }
    let dir = real.parent().ok_or(Fallback::NotWritable)?;
    if dir_writable(dir) {
        Ok(real)
    } else {
        Err(Fallback::NotWritable)
    }
}

/// Wählt die passende Release-Datei samt Prüfsummen; fehlt eine davon: Download-Seite.
pub fn plan_for(r: &Release, kind: InstallKind, target: PathBuf) -> Result<Plan, Fallback> {
    let platform = match kind {
        InstallKind::Installer { .. } => Platform::WindowsSetup,
        InstallKind::Portable => Platform::WindowsPortable,
        InstallKind::Linux => Platform::Linux,
    };
    let asset = find_asset(r, &asset_name(&r.version, platform)).ok_or(Fallback::MissingAsset)?;
    let sums = find_asset(r, SUMS_NAME).ok_or(Fallback::MissingAsset)?;
    Ok(Plan { kind, target, version: r.version.clone(), asset: asset.clone(), sums: sums.clone() })
}

/// Plan für die laufende Installation (echte exe, echte Registry).
pub fn plan(r: &Release) -> Result<Plan, Fallback> {
    let exe = std::env::current_exe().map_err(|_| Fallback::NotWritable)?;
    #[cfg(windows)]
    {
        let kind = detect_windows(&exe, &registry_install_location)?;
        plan_for(r, kind, exe)
    }
    #[cfg(unix)]
    {
        let target = check_linux_target(&exe)?;
        plan_for(r, InstallKind::Linux, target)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (r, exe);
        Err(Fallback::NotWritable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::SUMS_NAME;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("quillpad-kind-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn asset(name: &str) -> Asset {
        Asset { name: name.to_string(), url: format!("https://example.invalid/{name}"), size: 1 }
    }

    fn sample_release() -> Release {
        Release {
            version: "0.11.0".to_string(),
            url: "https://example.invalid/release".to_string(),
            notes: String::new(),
            assets: vec![asset("quillpad-0.11.0-windows-x64-setup.exe"), asset(SUMS_NAME)],
        }
    }

    #[test]
    fn registry_entry_for_this_folder_means_installer() {
        let dir = temp_dir("Jürgen Müller Tools");
        let exe = dir.join("quillpad.exe");
        let with_slash = PathBuf::from(format!("{}\\", dir.display()));
        let hklm = |h: Hive| matches!(h, Hive::LocalMachine).then(|| with_slash.clone());
        assert_eq!(detect_windows(&exe, &hklm), Ok(InstallKind::Installer { all_users: true }));
        let hkcu = |h: Hive| matches!(h, Hive::CurrentUser).then(|| dir.clone());
        assert_eq!(detect_windows(&exe, &hkcu), Ok(InstallKind::Installer { all_users: false }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn both_hives_for_this_folder_prefer_all_users() {
        let dir = temp_dir("beide-hives");
        let exe = dir.join("quillpad.exe");
        let both = |_: Hive| Some(dir.clone());
        assert_eq!(detect_windows(&exe, &both), Ok(InstallKind::Installer { all_users: true }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn foreign_or_missing_registry_entry_means_portable() {
        let dir = temp_dir("portabel");
        let other = |_: Hive| Some(PathBuf::from(r"C:\Program Files\Quillpad"));
        assert_eq!(detect_windows(&dir.join("quillpad.exe"), &other), Ok(InstallKind::Portable));
        assert_eq!(detect_windows(&dir.join("quillpad.exe"), &|_| None), Ok(InstallKind::Portable));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_files_fall_back_to_download_page() {
        let mut r = sample_release();
        assert!(plan_for(&r, InstallKind::Installer { all_users: false }, "x".into()).is_ok());
        assert_eq!(plan_for(&r, InstallKind::Portable, "x".into()).unwrap_err(), Fallback::MissingAsset);
        r.assets.retain(|a| a.name != SUMS_NAME);
        assert_eq!(
            plan_for(&r, InstallKind::Installer { all_users: false }, "x".into()).unwrap_err(),
            Fallback::MissingAsset
        );
    }

    #[cfg(unix)]
    #[test]
    fn linux_target_resolves_symlinks_and_checks_owner() {
        // Eigene Datei im Temp-Ordner plus Symlink darauf: Ergebnis ist die echte Datei.
        let dir = temp_dir("linux");
        let real = dir.join("quillpad-linux");
        std::fs::write(&real, b"x").unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(check_linux_target(&link), Ok(real.canonicalize().unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
        // Systemdatei gehört root: Paketverwaltung.
        assert_eq!(check_linux_target(Path::new("/bin/sh")).unwrap_err(), Fallback::PackageManaged);
    }
}
