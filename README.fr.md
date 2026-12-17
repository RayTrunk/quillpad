# Quillpad

[English](README.md) · [Deutsch](README.de.md) · **Français**

Un éditeur de texte rapide pour Windows et Linux, écrit en Rust avec [egui](https://github.com/emilk/egui).

**Site web :** https://raytrunk.github.io/quillpad/

![Quillpad](docs/screenshots/fr-main.png)

## Fonctionnalités

- Onglets, vue partagée avec défilement synchronisé, sessions qui conservent le texte non enregistré
- Coloration syntaxique pour plus de 100 langages, plan, vue d’ensemble et dossier de projet
- Barre de recherche avec compteur en direct, expressions régulières et séquences d’échappement ; rechercher et remplacer dans les fichiers
- Curseurs multiples, sélection en bloc, signets, repli, outils de lignes, suites de nombres
- Les encodages (UTF-8, UTF-16, ANSI et d’autres jeux de caractères) et les fins de ligne sont conservés à l’enregistrement
- Impression directement depuis l’application avec aperçu, coloration syntaxique sur papier blanc, numéros de ligne, en-tête et pied de page
- Les fichiers CSV et TSV s’ouvrent sous forme de tableau : modifier les cellules, insérer, supprimer et déplacer des lignes et des colonnes, filtrer et trier ; le séparateur et la ligne d’en-tête sont détectés automatiquement, et le fichier reste inchangé en dehors des champs modifiés
- Rouvrir les onglets fermés avec Ctrl+Maj+T, position du curseur comprise
- Mettre en forme et vérifier JSON et XML ; encoder et décoder du texte en Base64, URL et HTML
- Comparer deux fichiers côte à côte, avec différences surlignées, changements au niveau des mots et saut d’une différence à l’autre ; aperçu Markdown à côté de l’éditeur
- Correcteur orthographique avec soulignements ondulés pour l’allemand, l’anglais et le français, suggestions dans le menu contextuel et liste de mots personnelle ; d’autres langues s’importent comme dictionnaire Thunderbird
- Raccourcis clavier personnalisables et enregistrement automatique
- Neuf thèmes de couleurs, dont Solarized, Nord, Monokai, Sépia, Contraste élevé et un style Windows 98
- Interface en anglais, allemand et français (suit la langue du système)
- Avis lorsqu’une nouvelle version est disponible (désactivable)

![Fichier CSV affiché en tableau](docs/screenshots/fr-csv.png)

![Comparaison de deux fichiers](docs/screenshots/fr-compare.png)

![Correcteur orthographique](docs/screenshots/fr-spell.png)

![Thèmes](docs/screenshots/fr-themes.png)

## Dictionnaires

Le correcteur orthographique utilise des dictionnaires Hunspell fournis avec Quillpad. L’origine, la version et la
licence de chacun figurent dans `assets/dictionaries/<langue>/SOURCE.md`, à côté des textes de licence :

- Allemand (de-DE) : igerman98 / frami, GNU GPL version 2 ou 3 (la version 3 est utilisée)
- Anglais (en-US) : SCOWL, licence SCOWL permissive avec les mentions BSD et WordNet
- Français (fr-FR) : Grammalecte / dicollecte, Mozilla Public License 2.0

Les trois proviennent du dépôt des dictionnaires de LibreOffice. D’autres langues s’ajoutent par
Document, Langue de l’orthographe, Importer un dictionnaire (un `.xpi` Thunderbird ou une paire `.aff` et `.dic`).

## Télécharger et installer

Les programmes prêts à l’emploi se trouvent dans les [Releases](https://github.com/RayTrunk/quillpad/releases).

- **Windows :** `quillpad-<version>-windows-x64-setup.exe` installe Quillpad sans droits d’administrateur
  (au choix pour tous les utilisateurs), avec une entrée dans le menu Démarrer, « Ouvrir avec » pour les
  fichiers texte et, si vous le souhaitez, « Modifier avec Quillpad » dans le menu contextuel.
  Pour ne rien installer, utilisez le fichier `.exe` seul.
- **Linux :** décompressez `quillpad-<version>-linux-x64.tar.gz` puis lancez `./install.sh` ; Quillpad
  apparaît alors dans le menu des applications et dans « Ouvrir avec ». Détails dans `LISEZMOI-LINUX.txt`.

Les programmes ne sont pas signés ; Windows SmartScreen demande donc une confirmation au premier lancement.

## Compiler soi-même

Installez Rust depuis [rustup.rs](https://rustup.rs), puis :

```
cargo build --release
```

Le programme se trouve ensuite dans `target/release/`. Les tests se lancent avec `cargo test`.
Pour créer l’installateur Windows, exécutez `ISCC packaging\windows\quillpad.iss` avec
[Inno Setup](https://jrsoftware.org/isinfo.php) après la compilation.

Les traductions se trouvent dans `locales/<langue>/*.toml` ; un test vérifie que toutes les langues ont les mêmes clés.

## Licence

© 2026 R. Trunk

Quillpad est un logiciel libre : vous pouvez le redistribuer et/ou le modifier selon les termes de la
[licence publique générale GNU](LICENSE), version 3 ou (à votre choix) toute version ultérieure.
Quillpad est distribué sans aucune garantie.
