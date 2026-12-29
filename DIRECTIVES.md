# Directives de Développement & IA — Sourcerer (Rust / Ratatui)

## 1. Architecture Modulaire (`src/`)
- **Paradigme** : `ratatui` + `crossterm` (architecture TEA / MVU : `App` état, `input/` mise à jour, `ui.rs` / `modals/` rendu pur).
- **Terminal** : Initialiser avec `ratatui::init()` et restaurer avec `ratatui::restore()` (y compris via panic hook).
- **Zéro blocage UI** : Toute opération longue (I/O, réseau, scan, commandes externes) tourne dans un `std::thread::spawn` avec retour via `std::sync::mpsc::channel`, et `crossterm::event::poll` à `50ms`.
- **Découpage des modules** :
  - `src/main.rs` : Point d entrée, boucle principale (`run`), notifications sonores et redémarrage (`self_exec_sourcerer`).
  - `src/app/` (`mod.rs`, `tasks.rs`, `executor.rs`, `archive.rs`, `cargo_runner.rs`) : État applicatif (`App`), arborescence, export `source.txt`, archivage `.7z|.zip`, bouclier RAM et persistance.
  - `src/clipboard.rs` : Surveillance `CLIPBOARD` et `PRIMARY` (`wl-paste` / `wl-copy` + `arboard`), déduplication et `config.toml`.
  - `src/input/` (`mod.rs`, `mouse.rs`, `keyboard.rs`, `key_modals.rs`) : Événements souris et clavier.
  - `src/ui.rs` & `src/modals/` (`mod.rs`, `dev_tools.rs`, `project_ops.rs`) : Barre supérieure, coloration syntaxique et fenêtres modales.
  - `src/git.rs`, `src/crates_upd.rs`, `src/estimation.rs`, `src/reverse.rs`, `src/theme.rs`, `src/autofix.rs` : Modules métier spécialisés.

## 2. Qualité du Code Rust & Conventions UI
- **Gestion d erreurs** : Zéro `.unwrap()` ou `.expect()` dans le code applicatif (hors tests).
- **Langue, Thème & Coloration** : Identifiants Rust en **anglais** ; commentaires et textes UI en **français** ; styles centralisés dans `theme.rs` ; coloration syntaxique dans `ui.rs` via `SyntaxKind` (`Rust`, `Cargo`, `Toml`, `Markdown`).
- **Navigation & Ergonomie** : Gérer flèches, `Tab`, `Enter`, `Esc`, `q` / `Ctrl+X` pour quitter, et afficher les raccourcis actifs dans la barre inférieure.

## 3. Règles des Commandes Générées pour Sourcerer
1. **Encapsulation et titre obligatoire** : Commencer par `BIP # <Titre court du journal>` + saut de ligne, puis le code, et terminer par ` # BIP`.
2. **Atomicité** : Garder chaque bloc court (< 1 350 caractères) et sans heredoc `<<` sous `fish`.
3. **Séparation Cargo** : Ne jamais mélanger `cargo` dans une commande d édition de fichier (`cargo check`, `cargo clippy` et `cargo test` s exécutent automatiquement sans confirmation).
4. **Échappements sûrs sous `fish`** : Utiliser `chr(92)`, `chr(9)` et `chr(10)` dans les scripts Python inline.
5. **Lecture avant écriture** : Toujours lire dans une variable (`t = open(p).read()`) avant `open(p, "w")`.
6. **Bouclier RAM (< 50 %)** : Ne jamais réduire la taille d un fichier de plus de 50 % en une seule commande ; si un découpage massif est volontaire, encapsuler avec `BIP FORCE # <Titre>`.
7. **Balise Todo / Commit Git** : Proposer les commits dans un bloc dédié sous la forme `TODO: <message de commit> # BIP` (`Entrée` dans `F5` transfère vers Git Commit + archive `_TODO`).
8. **Persistance isolée par projet** : Journaux (`cmd_logs_<projet>.tsv`), Todos (`todo_<projet>.log`) et Commits (`commits_<projet>.log`) isolés par projet dans `~/.cache/sourcerer/` ; seul `config.toml` est partagé.
9. **Dictionnaire `autofix.rs`** : Enrichir `src/autofix.rs` et ses tests unitaires à chaque nouvelle erreur récurrente (`fish`, `python3`, `cargo`).

## 4. Protocole d Audit (« Check »)
Lorsqu un **check** est demandé, vérifier systématiquement :
- **Syntaxe & Typage** : Validité Rust, 0 avertissement `cargo clippy --tests` et absence de `.unwrap()` / `.expect()`.
- **Cohérence UI, Coloration & Géométrie Souris** : Concordance raccourcis/événements, coloration syntaxique adaptée par extension (`SyntaxKind`) et alignement dynamique des zones de clic (`mouse.rs`) via des helpers partagés avec le rendu (`modals/`).
- **Rendu Pur (Zéro I/O par frame)** : Aucun accès disque (`fs::*`) ni sous-processus dans les fonctions `render_*` ; mettre en cache dans `App`.
- **Sécurité Shell & Chemins** : Échapper espaces et apostrophes sur tout chemin transmis à `fish` / `python3`.
- **Doublons, Code mort & Complexité** : Aucune fonction redondante, variable inutilisée, boucle imbriquée inutile ou opération bloquante sur le thread UI.
- **Tests & Persistance** : Présence de tests unitaires sur les parseurs/règles `autofix` et isolation par projet des caches/logs.

- **Onglets & Menus typés (Zéro index magique)** : Représenter les onglets et catégories par un `enum` avec constante `ALL` et `match` exhaustif (jamais par `usize` hardcodé) afin que tout réordonnancement reste sans effet de bord.
- **Zéro conflit d'emprunt (`borrow checker`)** : Dans `input/`, extraire ou cloner l'état de la modale (`let Some(...) = app.modal.clone()`) avant d'appeler des méthodes `&mut self` sur `app`.
- **Bornage uniforme du défilement (`scroll`)** : Toujours borner les offsets de défilement à `total.saturating_sub(hauteur_visible)` pour caler la fin des listes et textes en bas de fenêtre sans espace vide.
- **Bouton sécurisé (Maintien 2s)** : Toute action destructive ou irréversible (`Restaurer archive`, `git commit`, `git push`) exige un maintien de `2.0s` avec jauge de progression visuelle et annulation immédiate au relâchement (`KeyEventKind::Release`).
- **Export RAM léger (`Ctrl+E` / `Ctrl+D`)** : Exporter les sources (`source.txt`) et diffs de session (`diff.txt`) dans `/dev/shm/` via URI fichier (`write_file_uri`), et garder la copie des sorties Cargo (`[c]`) sans diff massif.
