; Installer für Quillpad (Inno Setup 6).
; Bauen:  cargo build --release
;         ISCC packaging\windows\quillpad.iss
; Die Version wird aus der fertigen exe gelesen; der Installer landet in target\installer.

#define AppExe "..\..\target\release\quillpad.exe"
#define AppVersion GetStringFileInfo(AppExe, "ProductVersion")
#if AppVersion == ""
  #error Version nicht lesbar - zuerst "cargo build --release" ausführen.
#endif

; Dateiendungen für „Öffnen mit“ und die Standard-Apps-Einstellungen.
#dim Exts[60] {"txt", "text", "md", "markdown", "log", "ini", "cfg", "conf", "properties", "env", "json", "jsonc", "xml", "yaml", "yml", "toml", "csv", "tsv", "rs", "py", "pyw", "js", "mjs", "ts", "jsx", "tsx", "c", "h", "cpp", "hpp", "cc", "cs", "java", "kt", "go", "rb", "php", "lua", "pl", "swift", "sql", "sh", "bash", "ps1", "psm1", "psd1", "bat", "cmd", "vbs", "html", "htm", "css", "scss", "less", "svg", "gitignore", "gitattributes", "editorconfig", "diff", "patch"}
#define I

[Setup]
AppId={{7C3E5A12-4B8D-4F2A-9E61-2D5C8B7A9F30}
AppName=Quillpad
AppVersion={#AppVersion}
AppVerName=Quillpad {#AppVersion}
AppPublisher=R. Trunk
AppCopyright=© 2026 R. Trunk
AppPublisherURL=https://github.com/RayTrunk/quillpad
AppSupportURL=https://github.com/RayTrunk/quillpad/issues
AppUpdatesURL=https://github.com/RayTrunk/quillpad/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\Quillpad
DisableProgramGroupPage=yes
; Sprachauswahl nur zeigen, wenn Windows keine der drei Sprachen verwendet.
ShowLanguageDialog=auto
; Standard: nur für den aktuellen Benutzer, ohne Administratorrechte. Im Dialog wählbar: alle Benutzer.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\target\installer
OutputBaseFilename=quillpad-{#AppVersion}-windows-x64-setup
SetupIconFile=..\..\assets\quillpad.ico
; Lizenz wird im Assistenten angezeigt (GNU GPL v3).
LicenseFile=..\..\LICENSE
UninstallDisplayIcon={app}\quillpad.exe
UninstallDisplayName=Quillpad
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ChangesAssociations=yes
; Ein laufendes Quillpad wird vor dem Aktualisieren geschlossen.
CloseApplications=yes
RestartApplications=no

[Languages]
; Der Assistent folgt der Sprache von Windows; Englisch ist der Rückfall.
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[CustomMessages]
en.Integration=Windows integration:
de.Integration=Einbindung in Windows:
fr.Integration=Intégration à Windows :
en.OpenWith=Offer Quillpad under “Open with” for text files
de.OpenWith=Unter „Öffnen mit“ für Textdateien anbieten
fr.OpenWith=Proposer Quillpad dans « Ouvrir avec » pour les fichiers texte
en.ContextMenu=Add “Edit with Quillpad” to the context menu of all files
de.ContextMenu=Eintrag „Mit Quillpad bearbeiten“ im Kontextmenü aller Dateien
fr.ContextMenu=Ajouter « Modifier avec Quillpad » au menu contextuel de tous les fichiers
en.DefaultTxt=Make Quillpad the default for .txt (Windows will ask you to confirm)
de.DefaultTxt=Quillpad als Standard für .txt wählen (Windows fragt danach selbst nach)
fr.DefaultTxt=Définir Quillpad par défaut pour .txt (Windows vous demandera de confirmer)
en.EditWith=Edit with Quillpad
de.EditWith=Mit Quillpad bearbeiten
fr.EditWith=Modifier avec Quillpad
en.TextFile=Text file (Quillpad)
de.TextFile=Textdatei (Quillpad)
fr.TextFile=Fichier texte (Quillpad)
en.AppDescription=Fast text editor with tabs, syntax colours and a search bar
de.AppDescription=Schneller Texteditor mit Tabs, Syntaxfarben und Suchleiste
fr.AppDescription=Éditeur de texte rapide avec onglets, coloration syntaxique et barre de recherche
en.ShortcutComment=Fast text editor
de.ShortcutComment=Schneller Texteditor
fr.ShortcutComment=Éditeur de texte rapide
en.OpenDefaultApps=Open Default apps to choose Quillpad for .txt
de.OpenDefaultApps=Standard-Apps öffnen, um Quillpad für .txt zu wählen
fr.OpenDefaultApps=Ouvrir les applications par défaut pour choisir Quillpad pour .txt
en.DeleteSettings=Also delete Quillpad’s settings, session and backup copies?
de.DeleteSettings=Sollen auch die Einstellungen, die Sitzung und die Sicherungskopien von Quillpad gelöscht werden?
fr.DeleteSettings=Supprimer aussi les paramètres, la session et les copies de sauvegarde de Quillpad ?

[Tasks]
Name: "openwith"; Description: "{cm:OpenWith}"; GroupDescription: "{cm:Integration}"
Name: "contextmenu"; Description: "{cm:ContextMenu}"; GroupDescription: "{cm:Integration}"
Name: "defaulttxt"; Description: "{cm:DefaultTxt}"; GroupDescription: "{cm:Integration}"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\de-DE\COPYING"; DestDir: "{app}\dictionaries\de-DE"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\de-DE\SOURCE.md"; DestDir: "{app}\dictionaries\de-DE"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\en-US\LICENSE.txt"; DestDir: "{app}\dictionaries\en-US"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\en-US\SOURCE.md"; DestDir: "{app}\dictionaries\en-US"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\fr-FR\MPL-2.0.txt"; DestDir: "{app}\dictionaries\fr-FR"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\fr-FR\LICENSE.txt"; DestDir: "{app}\dictionaries\fr-FR"; Flags: ignoreversion
Source: "..\..\assets\dictionaries\fr-FR\SOURCE.md"; DestDir: "{app}\dictionaries\fr-FR"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Quillpad"; Filename: "{app}\quillpad.exe"; Comment: "{cm:ShortcutComment}"
Name: "{autodesktop}\Quillpad"; Filename: "{app}\quillpad.exe"; Tasks: desktopicon

[Registry]
; Programm bei Windows bekannt machen
Root: HKA; Subkey: "Software\Classes\Applications\quillpad.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Quillpad"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\quillpad.exe\DefaultIcon"; ValueType: string; ValueData: "{app}\quillpad.exe,0"
Root: HKA; Subkey: "Software\Classes\Applications\quillpad.exe\shell\open\command"; ValueType: string; ValueData: """{app}\quillpad.exe"" ""%1"""
; Dateityp, unter dem Quillpad Textdateien öffnet
Root: HKA; Subkey: "Software\Classes\Quillpad.Textdatei"; ValueType: string; ValueData: "{cm:TextFile}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Quillpad.Textdatei\DefaultIcon"; ValueType: string; ValueData: "{app}\quillpad.exe,0"
Root: HKA; Subkey: "Software\Classes\Quillpad.Textdatei\shell\open\command"; ValueType: string; ValueData: """{app}\quillpad.exe"" ""%1"""
; Fähigkeiten für die Einstellungen „Standard-Apps“
Root: HKA; Subkey: "Software\Quillpad"; Flags: uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Quillpad\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Quillpad"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Quillpad\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:AppDescription}"
Root: HKA; Subkey: "Software\Quillpad\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\quillpad.exe,0"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Quillpad"; ValueData: "Software\Quillpad\Capabilities"; Flags: uninsdeletevalue
; Kontextmenü „Mit Quillpad bearbeiten“
Root: HKA; Subkey: "Software\Classes\*\shell\Quillpad"; ValueType: string; ValueData: "{cm:EditWith}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\*\shell\Quillpad"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\quillpad.exe,0"; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\*\shell\Quillpad\command"; ValueType: string; ValueData: """{app}\quillpad.exe"" ""%1"""; Tasks: contextmenu
; Je Dateiendung: „Öffnen mit“ und Eintrag in den Fähigkeiten
#sub EmitExt
Root: HKA; Subkey: "Software\Classes\.{#Exts[I]}\OpenWithProgids"; ValueType: string; ValueName: "Quillpad.Textdatei"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\quillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".{#Exts[I]}"; ValueData: ""; Tasks: openwith
Root: HKA; Subkey: "Software\Quillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".{#Exts[I]}"; ValueData: "Quillpad.Textdatei"
#endsub
#for {I = 0; I < DimOf(Exts); I++} EmitExt

[Run]
; Windows erlaubt Programmen nicht, sich selbst zum Standard zu machen: die Einstellungen öffnen.
Filename: "ms-settings:defaultapps?registeredAppUser=Quillpad"; Description: "{cm:OpenDefaultApps}"; Flags: shellexec postinstall skipifsilent; Tasks: defaulttxt; Check: not IsAdminInstallMode
Filename: "ms-settings:defaultapps?registeredAppMachine=Quillpad"; Description: "{cm:OpenDefaultApps}"; Flags: shellexec postinstall skipifsilent; Tasks: defaulttxt; Check: IsAdminInstallMode
Filename: "{app}\quillpad.exe"; Description: "{cm:LaunchProgram,Quillpad}"; Flags: nowait postinstall skipifsilent
; Nach einem Update-Lauf (Schalter /QUILLPADUPDATE) Quillpad wieder starten, auch im stillen Modus.
Filename: "{app}\quillpad.exe"; Flags: nowait runasoriginaluser; Check: IsUpdateRun

[Code]
// Wahr, wenn der Installer vom automatischen Update mit /QUILLPADUPDATE gestartet wurde.
function IsUpdateRun: Boolean;
begin
  Result := Pos('/QUILLPADUPDATE', UpperCase(GetCmdTail)) > 0;
end;

// Beim Deinstallieren fragen, ob auch Einstellungen, Sitzung und Sicherungen weg sollen.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Dir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    Dir := ExpandConstant('{userappdata}\Quillpad');
    if DirExists(Dir) and not UninstallSilent then
      if MsgBox(CustomMessage('DeleteSettings') + #13#10#13#10 + Dir,
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(Dir, True, True, True);
  end;
end;
