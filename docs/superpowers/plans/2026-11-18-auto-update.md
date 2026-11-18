# Auto-Update Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Im Update-Fenster lädt „Jetzt aktualisieren“ die passende Release-Datei, prüft sie gegen
`SHA256SUMS.txt`, beendet Quillpad über den normalen Schließen-Ablauf, installiert und startet neu.

**Architecture:** `src/update.rs` wird zum Ordner `src/update/` mit vier Teilen: Release-Daten und
Prüfsummen (`mod.rs`), Erkennen der Installationsart (`kind.rs`), Download und Bereitstellen im
Hintergrund (`download.rs`), Ersetzen und Neustart (`install.rs`). Die App hält einen laufenden
Download-Auftrag und ein „ausstehendes Update“; installiert wird erst in dem Moment, in dem der
Schließen-Ablauf das Fenster wirklich schließt.

**Tech Stack:** Rust, eframe/egui 0.31, ureq 2, sha2 (schon vorhanden), unter Unix neu `flate2`,
`tar`, `libc`; unter Windows zusätzliche Features des `windows`-Crates; Inno Setup 6.

**Spec:** `docs/superpowers/specs/2026-11-18-auto-update-design.md`

## Global Constraints

- Kommentare im Stil des Projekts (deutsch); jeder neue Text dreisprachig in
  `locales/{en,de,fr}/…toml`, Zugriff über `t!(…)`.
- Release-Dateinamen exakt: `quillpad-X.Y.Z-windows-x64-setup.exe`, `quillpad-X.Y.Z-windows-x64.exe`,
  `quillpad-X.Y.Z-linux-x64.tar.gz`, `SHA256SUMS.txt`; im tar.gz `quillpad-X.Y.Z/quillpad-linux`.
  X.Y.Z = Tag ohne führendes `v`.
- `SHA256SUMS.txt` im Format von `sha256sum`: `<hex> *<name>` oder `<hex>  <name>`.
- Nie eine Datei installieren, deren SHA-256 fehlt oder nicht passt.
- Download: Weiterleitungen erlaubt, Verbindungs-Timeout 10 s, Obergrenze 200 MB.
- Installer-Lauf: `/SILENT /SUPPRESSMSGBOXES /NORESTART`, dazu `/ALLUSERS` oder `/CURRENTUSER` und
  `/QUILLPADUPDATE`; kein `/CLOSEAPPLICATIONS`.
- Portable/Linux: neue Version mit `--after-update <pid>` starten.
- Registry-Schlüssel
  `Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C3E5A12-4B8D-4F2A-9E61-2D5C8B7A9F30}_is1`,
  Wert `InstallLocation`, unter HKLM (→ alle Benutzer) und HKCU (→ Einzelbenutzer).
- Umgebungsvariable `QUILLPAD_UPDATE_API` ersetzt die URL der Release-Abfrage (nur für Tests).
- Schließen beim Update wie beim normalen Schließen: mit „Sitzung merken“ sichern; ohne die
  Speichern-Abfrage, deren Abbrechen auch das Update abbricht.
- Paketinstallation unter Linux (Datei gehört root): Hinweis auf Paketverwaltung bzw. neues
  .deb/.rpm statt Selbstaktualisierung.
- 0 Compiler-Warnungen unter Windows und Linux; alle bestehenden Tests bleiben grün.
- Commits mit Autor neomode / `186974450+RayTrunk@users.noreply.github.com`, Abschluss
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Nichts pushen.

## Review Focus

1. Verbindung bricht mitten im Download ab → Fehlermeldung, keine halbe Datei bleibt liegen,
   erneuter Versuch möglich (Test in Task 3).
2. Nutzer drückt Esc oder schließt das Update-Fenster während des Downloads → Auftrag wird
   abgebrochen, später installiert nichts „heimlich“ (Test in Task 6).
3. Von einem früheren Update liegt noch `quillpad.exe.old` im Ordner → Austausch klappt trotzdem
   (Test in Task 4).
4. Programmordner mit Leerzeichen und Umlauten (`C:\Users\Jürgen Müller\Tools`) → Pfade gehen als
   einzelne Argumente an den Prozessstart, nicht als Shell-Text (Tests in Task 2 und 4).
5. `SHA256SUMS.txt` mit Großbuchstaben-Hex oder CRLF-Zeilenenden → wird trotzdem erkannt
   (Test in Task 1).

---

### Task 1: Release-Daten, Dateiwahl und Prüfsummen

**Files:**
- Move: `src/update.rs` → `src/update/mod.rs` (Inhalt bleibt, wird erweitert)

**Interfaces:**
- Produces:
  - `pub struct Asset { pub name: String, pub url: String, pub size: u64 }` (Clone, Debug, PartialEq)
  - `Release` bekommt `pub assets: Vec<Asset>` (aus `assets[].name`, `assets[].browser_download_url`, `assets[].size`)
  - `pub const SUMS_NAME: &str = "SHA256SUMS.txt";`
  - `pub enum Platform { WindowsSetup, WindowsPortable, Linux }` (Clone, Copy, Debug, PartialEq)
  - `pub fn asset_name(version: &str, p: Platform) -> String`
  - `pub fn find_asset<'a>(r: &'a Release, name: &str) -> Option<&'a Asset>`
  - `pub fn expected_sha256(sums: &str, name: &str) -> Option<[u8; 32]>`
  - `pub fn sha256_file(p: &std::path::Path) -> std::io::Result<[u8; 32]>`
  - `fn parse_release(json: &str) -> Result<Release, String>` (aus `fetch_latest` herausgezogen)
  - `fn api_url() -> String`: `QUILLPAD_UPDATE_API`, sonst `https://api.github.com/repos/{REPO}/releases/latest`

- [ ] **Step 1: Datei verschieben** (`git mv src/update.rs src/update/mod.rs`); `cargo test update` unverändert grün.

- [ ] **Step 2: Failing tests in `src/update/mod.rs`**

```rust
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
```

- [ ] **Step 3: `cargo test update` → FAIL** (Funktionen fehlen).
- [ ] **Step 4: Implementieren.** `assets` mit `#[serde(default)]`. Hex-Vergleich ohne
  Groß/Klein-Unterschied; Zeile am ersten Leerraum trennen, Rest trimmen, führendes `*` entfernen.
- [ ] **Step 5: `cargo test` grün, `cargo build` ohne Warnungen.** Bis Task 6 noch ungenutzte
  Teile bekommen `#[allow(dead_code)]` am jeweiligen Modul; Task 6 entfernt sie.
- [ ] **Step 6: Commit** `Update: Release-Dateien und SHA256SUMS lesen`

---

### Task 2: Installationsart erkennen und Plan bilden

**Files:**
- Create: `src/update/kind.rs`
- Modify: `Cargo.toml` (Windows-Features `Win32_System_Registry`, `Win32_System_Threading`;
  `[target.'cfg(unix)'.dependencies] libc = "0.2"`)

**Interfaces:**
- Consumes: `Release`, `Asset`, `Platform`, `asset_name`, `find_asset`, `SUMS_NAME` (Task 1)
- Produces:
  - `pub enum InstallKind { Installer { all_users: bool }, Portable, Linux }` (Clone, Copy, Debug, PartialEq)
  - `pub enum Fallback { MissingAsset, NotWritable, PackageManaged }` (Clone, Copy, Debug, PartialEq)
  - `pub enum Hive { LocalMachine, CurrentUser }`
  - `pub struct Plan { pub kind: InstallKind, pub target: PathBuf, pub version: String, pub asset: Asset, pub sums: Asset }` (Clone, Debug)
  - `pub fn detect_windows(exe: &Path, reg: &dyn Fn(Hive) -> Option<PathBuf>) -> Result<InstallKind, Fallback>`
  - `#[cfg(windows)] pub fn registry_install_location(h: Hive) -> Option<PathBuf>`
  - `#[cfg(unix)] pub fn check_linux_target(exe: &Path) -> Result<PathBuf, Fallback>`
  - `pub fn plan_for(r: &Release, kind: InstallKind, target: PathBuf) -> Result<Plan, Fallback>`
  - `pub fn plan(r: &Release) -> Result<Plan, Fallback>` (echte `current_exe`, echte Registry)

Regeln:
- `detect_windows`: HKLM zuerst, dann HKCU. Ein Eintrag zählt nur, wenn `InstallLocation` (ohne
  abschließenden `\`, ohne Groß/Klein-Unterschied) gleich dem Ordner der exe ist →
  `Installer { all_users: hive == LocalMachine }`. Sonst portabel; ist der Ordner nicht
  beschreibbar (Probedatei anlegen und löschen) → `Err(NotWritable)`.
- `check_linux_target`: `canonicalize`; Besitzer ≠ `libc::getuid()` → `PackageManaged`, wenn der
  Besitzer root (0) ist, sonst `NotWritable`; Ordner nicht beschreibbar → `NotWritable`.
- `plan_for`: Plattform aus `kind`; fehlt die Datei oder `SHA256SUMS.txt` → `MissingAsset`.

- [ ] **Step 1: Failing tests in `src/update/kind.rs`**

```rust
#[test]
fn registry_entry_for_this_folder_means_installer() {
    let dir = temp_dir("Jürgen Müller Tools"); // eindeutiger, angelegter Ordner
    let exe = dir.join("quillpad.exe");
    let with_slash = PathBuf::from(format!("{}\\", dir.display()));
    let hklm = |h: Hive| matches!(h, Hive::LocalMachine).then(|| with_slash.clone());
    assert_eq!(detect_windows(&exe, &hklm), Ok(InstallKind::Installer { all_users: true }));
    let hkcu = |h: Hive| matches!(h, Hive::CurrentUser).then(|| dir.clone());
    assert_eq!(detect_windows(&exe, &hkcu), Ok(InstallKind::Installer { all_users: false }));
}

#[test]
fn foreign_or_missing_registry_entry_means_portable() {
    let dir = temp_dir("portabel");
    let other = |_: Hive| Some(PathBuf::from(r"C:\Program Files\Quillpad"));
    assert_eq!(detect_windows(&dir.join("quillpad.exe"), &other), Ok(InstallKind::Portable));
    assert_eq!(detect_windows(&dir.join("quillpad.exe"), &|_| None), Ok(InstallKind::Portable));
}

#[test]
fn missing_files_fall_back_to_download_page() {
    // Release 0.11.0 mit Assets quillpad-0.11.0-windows-x64-setup.exe und SHA256SUMS.txt
    let mut r = sample_release();
    assert!(plan_for(&r, InstallKind::Installer { all_users: false }, "x".into()).is_ok());
    assert_eq!(plan_for(&r, InstallKind::Portable, "x".into()).unwrap_err(), Fallback::MissingAsset);
    r.assets.retain(|a| a.name != SUMS_NAME);
    assert_eq!(plan_for(&r, InstallKind::Installer { all_users: false }, "x".into()).unwrap_err(), Fallback::MissingAsset);
}

#[cfg(unix)]
#[test]
fn linux_target_resolves_symlinks_and_checks_owner() {
    // Eigene Datei im Temp-Ordner plus Symlink darauf → Ok(echte Datei).
    assert_eq!(check_linux_target(Path::new("/bin/sh")).unwrap_err(), Fallback::PackageManaged);
}
```

- [ ] **Step 2: `cargo test update::kind` → FAIL.**
- [ ] **Step 3: Implementieren** (Registry über `RegGetValueW` mit `RRF_RT_REG_SZ`).
- [ ] **Step 4: `cargo test` grün; in WSL grün:**
  `MSYS_NO_PATHCONV=1 wsl.exe --exec bash -lc 'set -eo pipefail; . ~/.cargo/env; cd ~/quillpad-build && git fetch -q origin <branch> && git checkout -q --detach FETCH_HEAD && cargo test update::'`
- [ ] **Step 5: Commit** `Update: Installationsart erkennen`

---

### Task 3: Download, Prüfung und Bereitstellen

**Files:**
- Create: `src/update/download.rs`
- Modify: `Cargo.toml` (`[target.'cfg(unix)'.dependencies] flate2 = "1"`, `tar = "0.4"`; dieselben
  zwei unter `[dev-dependencies]`, damit das Entpacken auch unter Windows getestet wird)

**Interfaces:**
- Consumes: `Plan`, `InstallKind` (Task 2), `expected_sha256`, `sha256_file` (Task 1)
- Produces:
  - `pub const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;`
  - `pub struct Progress { pub done: AtomicU64, pub total: AtomicU64, pub verifying: AtomicBool, pub cancel: AtomicBool }` (Default)
  - `pub struct Prepared { pub kind: InstallKind, pub target: PathBuf, pub staged: PathBuf }` (Debug)
  - `pub enum JobError { Cancelled, Download(String), TooLarge, Checksum, Extract(String) }` (Debug, PartialEq)
  - `pub struct Job { pub progress: Arc<Progress>, pub rx: Receiver<Result<Prepared, JobError>> }`
  - `pub fn download_to(url: &str, dest: &Path, progress: &Progress) -> Result<(), JobError>`
  - `pub fn prepare(plan: &Plan, work_dir: &Path, progress: &Progress) -> Result<Prepared, JobError>`
  - `pub fn work_dir(plan: &Plan) -> PathBuf` (Windows: `%TEMP%\quillpad-update`; Linux: Ordner des Ziels)
  - `pub fn start(plan: Plan, ctx: egui::Context) -> Job` (Thread; `request_repaint` bei Fortschritt und am Ende)
  - `#[cfg(any(unix, test))] pub fn extract_linux_binary(tar_gz: &Path, version: &str, dest: &Path) -> Result<(), JobError>`

Regeln für `prepare`: `SHA256SUMS.txt` in den Speicher laden (ebenfalls höchstens `MAX_DOWNLOAD`),
Datei nach `work_dir/<asset.name>.part` laden, prüfen, bei Erfolg in `<asset.name>` umbenennen.
Bei jedem Fehler bleibt nichts Eigenes im `work_dir` zurück. Linux: danach
`quillpad-X.Y.Z/quillpad-linux` nach `work_dir/.quillpad-update-new` entpacken, Rechte 755,
tar.gz löschen; `staged` ist die entpackte Datei. `Content-Length` > Grenze → sofort `TooLarge`;
beim Lesen ebenso. `cancel` wird zwischen den Lese-Blöcken geprüft. Agent: `timeout_connect` 10 s,
`timeout_read` 30 s, `User-Agent: Quillpad-Update`.

- [ ] **Step 1: Failing tests** mit einem kleinen HTTP-Server im Test (`TcpListener` auf
  127.0.0.1:0, ein Thread, antwortet je Pfad mit fest vorgegebenem Körper; Pfad `/broken` meldet
  `Content-Length: 1000`, schickt 10 Bytes und schließt; Pfad `/huge` meldet `MAX_DOWNLOAD + 1`).

```rust
#[test] fn downloads_and_verifies()
// /sums mit korrekter Zeile, /file mit b"neue exe"; prepare (Portable) → Ok,
// staged-Inhalt == b"neue exe", keine .part-Datei übrig.
#[test] fn wrong_checksum_leaves_nothing_behind()
// falsches Hex → Err(JobError::Checksum); work_dir leer.
#[test] fn missing_line_is_a_checksum_error()
// Name fehlt in sums → Err(JobError::Checksum).
#[test] fn broken_connection_is_reported_and_cleaned_up()
// /broken → Err(JobError::Download(_)); work_dir leer; zweiter Versuch mit /file klappt.
#[test] fn too_large_is_refused()
// /huge → Err(JobError::TooLarge), ohne den Körper zu lesen.
#[test] fn cancel_stops_the_download()
// progress.cancel vorher gesetzt → Err(JobError::Cancelled); work_dir leer.
#[test] fn linux_binary_is_extracted_from_the_archive()
// tar.gz mit quillpad-0.11.0/quillpad-linux (b"elf") und quillpad-0.11.0/README-LINUX.txt;
// extract_linux_binary(.., "0.11.0", dest) → dest == b"elf"; unter unix Modus & 0o777 == 0o755.
// Archiv ohne diese Datei → Err(JobError::Extract(_)).
```

- [ ] **Step 2: `cargo test update::download` → FAIL.**
- [ ] **Step 3: Implementieren.**
- [ ] **Step 4: `cargo test` grün, WSL-Test wie in Task 2 grün.**
- [ ] **Step 5: Commit** `Update: Download mit SHA-Prüfung`

---

### Task 4: Ersetzen, Neustart und `--after-update`

**Files:**
- Create: `src/update/install.rs`
- Modify: `src/main.rs` (Argument `--after-update <pid>`)

**Interfaces:**
- Consumes: `Prepared`, `InstallKind`
- Produces:
  - `pub type Spawn = fn(&Path, &[OsString]) -> std::io::Result<()>;`
  - `pub fn spawn_detached(prog: &Path, args: &[OsString]) -> std::io::Result<()>` (`std::process::Command`, kein Shell-Text)
  - `pub const SETUP_FLAG: &str = "/QUILLPADUPDATE";`
  - `pub const AFTER_UPDATE_FLAG: &str = "--after-update";`
  - `pub fn setup_args(all_users: bool) -> Vec<OsString>`
  - `pub fn old_path(exe: &Path) -> PathBuf` (`quillpad.exe` → `quillpad.exe.old`)
  - `pub fn apply(p: &Prepared, spawn: Spawn) -> Result<(), String>`
  - `pub fn remove_leftover(exe: &Path)` (löscht `old_path(exe)`, Fehler egal)
  - `pub fn wait_for_exit(pid: u32, timeout: Duration)` (Windows: `OpenProcess(SYNCHRONIZE)` + `WaitForSingleObject`; Linux: `/proc/<pid>` alle 50 ms prüfen)

Regeln für `apply`:
- `Installer`: `spawn(staged, setup_args(all_users))`; Argumente in der Reihenfolge `/SILENT`,
  `/SUPPRESSMSGBOXES`, `/NORESTART`, `/ALLUSERS` bzw. `/CURRENTUSER`, `/QUILLPADUPDATE`.
  Spawn-Fehler → `Err`.
- `Portable`: vorhandene `.old` löschen; `target` → `old_path(target)` umbenennen; `staged` nach
  `target` kopieren (anderes Laufwerk möglich); schlägt das Kopieren fehl → `.old` zurück, `Err`.
  Danach staged löschen und `spawn(target, ["--after-update", <eigene pid>])`.
- `Linux`: `rename(staged, target)`; Fehler → `Err`, Ziel unverändert. Danach Spawn wie portabel.
- Portable/Linux: Schlägt nur der Spawn fehl, liegt die neue Version schon → `Ok` (Nutzer startet von Hand).

`main.rs`: `--after-update <pid>` → `wait_for_exit(pid, 10 s)` und `instance::try_forward`
überspringen. Bei jedem Start `remove_leftover(current_exe)` (nur Windows).

- [ ] **Step 1: Failing tests** (`Spawn`-Attrappe schreibt Programm und Argumente in ein
  `static Mutex<Vec<(PathBuf, Vec<OsString>)>>`).

```rust
#[test] fn installer_gets_silent_switches() {
    assert_eq!(setup_args(true), ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/ALLUSERS", "/QUILLPADUPDATE"].map(OsString::from));
    assert_eq!(setup_args(false)[3], OsString::from("/CURRENTUSER"));
}
#[test] fn portable_swap_in_folder_with_spaces_and_leftover()
// Ordner "Jürgen Müller Tools" mit quillpad.exe (b"alt") und quillpad.exe.old (b"uralt"),
// staged (b"neu") in anderem Ordner. apply → Ok; quillpad.exe == b"neu"; quillpad.exe.old == b"alt";
// Attrappe bekam genau (target, ["--after-update", <pid>]).
#[test] fn failed_copy_restores_the_old_file()
// staged fehlt → Err; quillpad.exe == b"alt"; keine .old übrig.
#[test] fn linux_swap_renames_over_target()
// Kind Linux, staged und target im selben Ordner → target == b"neu", staged weg.
#[test] fn wait_for_exit_returns_for_dead_pid()
// Kindprozess starten und warten, bis er endet; wait_for_exit(pid, 5 s) kehrt in < 1 s zurück.
```

- [ ] **Step 2: `cargo test update::install` → FAIL.**
- [ ] **Step 3: Implementieren** (inkl. `main.rs`).
- [ ] **Step 4: `cargo test` grün, WSL-Test grün.**
- [ ] **Step 5: Commit** `Update: Programmdatei tauschen und neu starten`

---

### Task 5: Installer startet Quillpad nach einem Update-Lauf neu

**Files:**
- Modify: `packaging/windows/quillpad.iss`

- [ ] **Step 1:** In `[Code]` `function IsUpdateRun: Boolean;` → `Pos('/QUILLPADUPDATE', UpperCase(GetCmdTail)) > 0`.
- [ ] **Step 2:** In `[Run]` zusätzlich
  `Filename: "{app}\quillpad.exe"; Flags: nowait runasoriginaluser; Check: IsUpdateRun`
  (ohne `postinstall`, damit es auch im stillen Lauf greift; `runasoriginaluser`, damit Quillpad
  nach einer Adminabfrage nicht mit Adminrechten läuft). Die bestehenden Einträge bleiben;
  `CloseApplications=yes` bleibt als Schutz, falls der alte Prozess noch nicht ganz beendet ist.
- [ ] **Step 3:** `cargo build --release` und `"$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" //Q packaging/windows/quillpad.iss` → baut ohne Fehler.
- [ ] **Step 4: Commit** `Installer: Neustart nach automatischem Update`

---

### Task 6: Update-Fenster, Fortschritt und Schließen-Ablauf

**Files:**
- Modify: `src/app.rs` (Felder, `poll_update`, Close-Handler um Zeile 1739, `confirm_close_answer`)
- Modify: `src/ui_panels.rs` (`Dialog::Update` um Zeile 509)
- Modify: `locales/{en,de,fr}/panels.toml` (`[update]`), `locales/{en,de,fr}/app.toml` (`[update_msg]`)
- Test: `src/tests.rs`

**Interfaces:**
- Consumes: `plan` (Task 2), `start`, `Job`, `Prepared`, `JobError` (Task 3), `apply`, `Spawn`, `spawn_detached` (Task 4)
- Produces (App):
  - `Dialog::Update { release, auto, plan: Result<Plan, Fallback> }` – `plan` wird beim Öffnen einmal berechnet
  - `pub update_job: Option<Job>`, `pub pending_update: Option<Prepared>`, `pub update_spawn: Spawn` (Standard `spawn_detached`)
  - `pub fn install_pending_update(&mut self) -> Result<(), String>`

Verhalten:
- Fenster: Hauptknopf „Jetzt aktualisieren“ nur bei `Ok(plan)`; sonst Hinweistext zum `Fallback`.
  „Zur Download-Seite“ und „Später“ bleiben. Während eines Auftrags: Fortschritt (`downloading`,
  MB mit einer Nachkommastelle) bzw. `verifying`, Knopf „Abbrechen“. Esc, „Später“ oder
  „Abbrechen“ setzen `progress.cancel` und verwerfen den Auftrag.
- `poll_update`: Auftrag fertig mit `Ok(prepared)` → `pending_update = Some`, Dialog zu,
  `ViewportCommand::Close`. `Err(Cancelled)` → still. Andere Fehler → Meldung
  (`update_msg.checksum`, `download_failed`, `too_large`, `extract_failed`).
- Close-Handler: In dem Moment, in dem das Schließen wirklich durchgeht (Zweig mit
  `save_session`, Zweig ohne Änderungen, und der Durchlauf mit `close_confirmed` aus
  `process_closing`), wird `install_pending_update` aufgerufen – nach `save_session`. `Err` →
  `CancelClose`, `close_confirmed = false`, Meldung `update_msg.install_failed`; Quillpad läuft weiter.
- `confirm_close_answer`: Überall, wo `exit_after_close = false` gesetzt wird (Abbrechen,
  Speichern fehlgeschlagen), auch `pending_update = None` und die bereitgestellte Datei löschen.

Texte `[update]` in panels.toml:

| Schlüssel | en | de | fr |
|---|---|---|---|
| install_now | Update now | Jetzt aktualisieren | Mettre à jour maintenant |
| downloading | Downloading … {done} of {total} MB | Lade herunter … {done} von {total} MB | Téléchargement … {done} sur {total} Mo |
| verifying | Checking the file … | Prüfe die Datei … | Vérification du fichier … |
| cancel | Cancel | Abbrechen | Annuler |
| fallback_missing | This release has no file for automatic installation. Please use the download page. | Für dieses Release gibt es keine Datei zur automatischen Installation. Bitte nutze die Download-Seite. | Cette version ne contient pas de fichier pour l'installation automatique. Veuillez utiliser la page de téléchargement. |
| fallback_not_writable | Quillpad cannot replace its program file in this folder. Please use the download page. | Quillpad kann seine Programmdatei in diesem Ordner nicht ersetzen. Bitte nutze die Download-Seite. | Quillpad ne peut pas remplacer son fichier programme dans ce dossier. Veuillez utiliser la page de téléchargement. |
| fallback_package | Quillpad was installed by your package manager. Please update it there, or install the new .deb or .rpm from the download page. | Quillpad wurde über die Paketverwaltung installiert. Bitte aktualisiere es dort oder installiere das neue .deb bzw. .rpm von der Download-Seite. | Quillpad a été installé par le gestionnaire de paquets. Mettez-le à jour depuis celui-ci ou installez le nouveau .deb ou .rpm depuis la page de téléchargement. |

Texte `[update_msg]` in app.toml:

| Schlüssel | en | de | fr |
|---|---|---|---|
| checksum | The downloaded file does not match its checksum. Nothing was changed. | Die heruntergeladene Datei passt nicht zu ihrer Prüfsumme. Es wurde nichts verändert. | Le fichier téléchargé ne correspond pas à sa somme de contrôle. Rien n'a été modifié. |
| download_failed | The download failed: {error} | Der Download ist fehlgeschlagen: {error} | Le téléchargement a échoué : {error} |
| too_large | The update file is unusually large and was not downloaded. | Die Update-Datei ist ungewöhnlich groß und wurde nicht geladen. | Le fichier de mise à jour est anormalement volumineux et n'a pas été téléchargé. |
| extract_failed | The update package could not be unpacked: {error} | Das Update-Paket ließ sich nicht entpacken: {error} | Le paquet de mise à jour n'a pas pu être décompressé : {error} |
| install_failed | Installing the update failed: {error}. The previous version stays in place. | Das Update ließ sich nicht installieren: {error}. Die bisherige Version bleibt erhalten. | L'installation de la mise à jour a échoué : {error}. La version précédente est conservée. |

- [ ] **Step 1: Failing tests in `src/tests.rs`.** Rig bekommt `fn close_window(&mut self)`: ein
  Bild mit `RawInput.viewports[ViewportId::ROOT].events = vec![ViewportEvent::Close]`. Prepared mit
  `InstallKind::Linux`, staged/target in einem Temp-Ordner; `update_spawn` = Attrappe, die Aufrufe zählt.

```rust
#[test] fn update_installs_when_the_window_really_closes()
// remember_session = true (Storage im Temp-Ordner), pending_update gesetzt, close_window()
// → target hat neuen Inhalt, Attrappe 1× aufgerufen, pending_update == None.
#[test] fn cancelling_the_save_prompt_cancels_the_update()
// remember_session = false, ein geändertes Dokument, pending_update gesetzt, close_window()
// → Dialog ConfirmClose; confirm_close_answer(id, None) → pending_update == None,
//   target unverändert, staged gelöscht, Attrappe nie aufgerufen.
#[test] fn failed_install_keeps_quillpad_open()
// staged fehlt → nach close_window(): close_confirmed == false, Dialog Message mit install_failed-Text.
#[test] fn escape_during_download_cancels_the_job()
// update_job mit eigenem Progress, Dialog::Update offen, Esc → progress.cancel == true, update_job == None.
#[test] fn update_dialog_shows_package_hint()
// Dialog::Update mit plan Err(PackageManaged) → kein Knopf „Jetzt aktualisieren“,
// Text mit „Paketverwaltung“ sichtbar.
```

- [ ] **Step 2: `cargo test` → neue Tests FAIL.**
- [ ] **Step 3: Implementieren**, `#[allow(dead_code)]` aus Task 1–4 entfernen.
- [ ] **Step 4: `cargo test` grün; `cargo build` ohne Warnungen; WSL `cargo build` ohne Warnungen.**
- [ ] **Step 5: Screenshot-Zustand** `update` in `apply_test_state` (Dialog mit Beispiel-Release 9.9.9
  und `plan = Ok`), Bild auf Deutsch prüfen:
  `target/debug/quillpad.exe --screenshot <scratchpad>/update.png --state "lang=de,theme=dark,update"`.
- [ ] **Step 6: Commit** `Update: Jetzt aktualisieren im Update-Fenster`

---

### Task 7: Durchlauf von Hand mit lokalem Testserver

**Files:**
- Create: `docs/update-test.md`

- [ ] **Step 1:** Kurze Anleitung: Ordner mit `latest.json` (Tag `v9.9.9`, `browser_download_url`
  auf `http://127.0.0.1:8000/…`), den gebauten Dateien unter den Namen der Version 9.9.9 und einer
  passenden `SHA256SUMS.txt`; `python -m http.server 8000`; Quillpad mit
  `QUILLPAD_UPDATE_API=http://127.0.0.1:8000/latest.json` starten, „Nach Updates suchen“.
- [ ] **Step 2: Portable Windows** durchspielen: Update läuft, neue exe startet, Sitzung ist wieder
  da, `.old` ist beim nächsten Start weg. Mit falscher Prüfsumme: Meldung, nichts verändert.
- [ ] **Step 3: Installer Windows** (Einzelbenutzer): Setup läuft still, Quillpad startet neu, unter
  „Apps“ steht die neue Version. Durch den Nutzer: „für alle Benutzer“ mit Adminabfrage, auch Ablehnen.
- [ ] **Step 4: Linux** durch den Nutzer auf echtem Linux (WSL hat keine Grafik).
- [ ] **Step 5: Commit** `Update: Anleitung für den Test von Hand`
