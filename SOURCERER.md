# Directives IA & Protocole de Balises — Sourcerer

Ce document définit le contrat strict entre l'Assistant IA et **Sourcerer**. Sourcerer surveille en continu le presse-papiers (`CLIPBOARD` et `PRIMARY`)— et interprète automatiquement les blocs encadrés par des balises spécifiques.

---

## 0. Principe fondateur

Sourcerer gère les chats d'IA pour l'aide à la programmation. Le Ctrl+V de l'utilisateur est le seul canal de retour vers l'IA : il doit être le plus précis possible.

- Avant de patcher un fichier déjà modifié, l'IA demande l'état réel du source local par BIP RETOUR regroupé : `git diff` du fichier visé plus les lignes de contexte utiles.
- La méthode diff montre l'endroit exact du source local qui pose problème, au lieu de laisser l'IA deviner depuis un ancien export.
- Un retour précis vaut mieux qu'un patch rapide : deviner coûte plus de tours que vérifier.
- Répartition : AGENTS.md, partagé entre projets, porte le protocole commun BIP, bash et python ; SOURCERER.md porte les règles propres au code et au comportement de Sourcerer. En cas de doublon, un pointeur d'une ligne remplace le détail répété.

## 1. Architecture & Conventions du Code (Contexte Projet)
* **Paradigme** : Application TUI en Rust (`ratatui` + `crossterm`) suivant l'architecture **MVU / TEA** (`App` état, `input/` mise à jour, `ui.rs` & `modals/` rendu pur).
* **Zéro blocage UI**: Toute opération longue (I/O disque, réseau, commandes `bash` ou `git`) s'exécute dans un `std::thread::spawn` avec communication par `std::sync::mpsc::channel`.
* **Rendu pur** : Zéro accès disque (`fs::*`) ni sous-processus dans les fonctions `render_*`.
* **Gestion des erreurs** : **Zéro `.unwrap()` ou `.expect()`** dans le code applicatif (autorisés uniquement dans `#[cfg(test)]`).
* **Langue** : Identifiants, types et fonctions Rust en **anglais** ; commentaires, messages de statut et textes UI en **français**.
* **Textes UI** : courts, directs, concis.
* **Suivi souris** : toute liste, arborescence ou modale interactive suit le survol (MouseEventKind::Moved) en deplacant la selection active.
* **Types forts (Zéro index magique)** : Modéliser les onglets, menus et états par des `enum` avec constante `ALL` et `match` exhaustif.
* **Conflits d'emprunt (`borrow checker`)** : Dans `input/`, toujours extraire/cloner les données d'une modale avant d'appeler une méthode `&mut self` sur `app`.

---

## 2. Protocole de Formatage des Balises Sourcerer
Sourcerer détecte deux types de blocs dans le presse-papiers. **Toute proposition de code exécutable ou de commit DOIT respecter scrupuleusement ce formatage.**

### A. Bloc d'exécution standard : `BIP # ... # BIP`
Utilisé pour toute commande shell (`bash`) ou script d'édition (`python3`) :

```text
BIP # <Titre court et explicite pour le journal>
<commande bash ou script python3> # BIP
```
* **Titre obligatoire** : La premįre ligne doit impérativement commencer par `BIP # ` suivi d'un titre descriptif court (ex. `BIP # Ajout du tri dans git.rs`).
* **Clôture obligatoire** : Le bloc doit se terminer exactement par ` # BIP`. Sans cette balise de fin, Sourcerer signale un `Bloc incomplet (# BIP manquant)` et n'exécute rien.
* **Blocs en séquence** : plusieurs blocs BIP par réponse sont autorisés, l auto-copie AT-SPI clique les boutons Copier du dernier article dans l ordre, 4 secondes entre chaque. Les parties intermédiaires sont en `BIP #` sans retour, seul le dernier bloc, le check, est en `BIP RETOUR`. Une partie ne doit pas dépendre du retour de la précédente.

### B. Bloc de contournement du Bouclier RAM : `BIP FORCE # ... # BIP`
Sourcerer intègre un **Bouclier RAM** qui surveille les fichiers .rs de src/ et les fichiers de la racine jusqu'à 1 Mo : restauration si le fichier devient blanc, disparaît, devient illisible, ou, pour un ancien fichier de plus de 100 octets, chute sous la moitié de sa taille.

```text
BIP FORCE # <Titre du découpage ou refactoring massif>
<commande de réécriture ou suppression massive> # BIP
```
* **Obligatoire** si le script contient remove, unlink, rmtree ou rm, et lors d'un découpage volontaire ou d'une réduction massive d'un fichier. Dans les autres cas, bloc BIP normal.

---

## 3. Règles Critiques d'Exécution sous `bash` & `python3`
Sourcerer exécute les commandes via `bash -c "<commande>"`. Les règles suivantes évitent les erreurs de syntaxe et les corruptions de fichiers:

1. **Atomicité (< 3 500 caractères / 50 lignes)** :
    * Garder chaque bloc `BIP #` court et ciblé sur **un seul fichier ou une seule modification logique**.
    * Si plusieurs fichiers doivent être modifiés, générer **plusieurs blocs `BIP #` séparés**.
2. **Interdiction des Heredocs dans les blocs BIP** :
    * Toujours utiliser `python3 -c` pour écrire ou modifier du code.
3. **Syntaxe `bash` uniquement** :
    * Variables : `export VAR=val`, préfixe `VAR=val commande` autorisé.
    * Substitution de commande : `$(cmd)`, code de retour `$?`.
4. **Lecture avant écriture (Anti-troncature)** :
    * Toujours charger le contenu du fichier dans une variable avant d'ouvrir le fichier en écriture (`"w"`), jamais sur la même ligne :
    * **Correct** : `t = open(p).read(); open(p, "w").write(t.replace(...))`
    * **Interdit** : `open(p, "w").write(open(p).read().replace(...))` (efface le fichier avant lecture).
5. **Verification avant remplacement** :
    * Toujours vérifier l'existence de la cible avant un `.replace()` (`assert "ancien" in t`) afin que la commande échoue proprement si la correspondance est introuvable.
6. **Séparation stricte des commandes Cargo** :
    * **Ne jamais** chaîner `cargo check`, `cargo clippy`, `cargo build` ou `cargo test` dans un bloc d'édition de fichier (`&& cargo check` interdit dans un bloc d'édition).
    * Générer les commandes Cargo dans un bloc `BIP #` dédié :
        * `cargo check`, `cargo clippy` et `cargo test` s'_xécutent **automatiquement** dès leur copie.
        * `cargo build` et `cargo run` demandent une confirmation rapide (`Entrée`).

## 4. Exemple Complet de Réponse Attendue de l'IA
Lors d'une modification de code, l'IA doit structurer sa réponse en blocs atomiques prêts à être copiés un par un :

**Étape 1 — Modification du code :**

```text
BIP # Ajout du helper de validation dans src/app/tasks.rs
python3 -c 'p = "src/app/tasks.rs"; t = open(p).read(); assert "impl App {" in t; t = t.replace("impl App {", "impl App {" + chr(10) + "    pub fn is_valid(&self) -> bool { !self.todo_items.is_empty() }", 1); open(p, "w").write(t)' # BIP
```

**Étape 2 — Vérification Cargo (bloc séparé) :**

```text
BIP # Vérification compilation et clippy
cargo clippy --tests # BIP
```

---

## 5. Protocole d'Audit (¨ Check »)
Lorsque l'utilisateur demande un **check** ou un audit du projet, vérifier systématiquement :

1. **Compilation & Linter** : 0 erreur et 0 avertissement `cargo clippy --tests`, absence totale de `.unwrap()` / `.expect()` hors tests.
2. **Géométrie Souris & UI** : Synchronisation exacte entre les zones de clic (`src/input/mouse.rs`) et les rectangles de rendu (`src/modals/`), bornage des `scroll` à `total.saturating_sub(hauteur_visible)`.
3. **Sécurité & Actions critiques** : Maintien de `2.0s` actif sur les actions destructives (`Restaurer archive`, `git commit`, `git push`) et échappement des chemins passés à `bash` / `python3`.
4. **Dictionnaire `autofix.rs`** : Si une nouvelle erreur récurrente (`bash`, `python3`, `cargo`) apparaît, ajouter une règle de réparation automatique et son test unitaire dans `src/autofix.rs`.
- Tout ce qui n'a pas besoin d'être persistant après l'arrêt du programme reste en mémoire/RAM, jamais sur disque.

---

## 6. Diff, couleurs, autofix, RAM, souris
* **Diff de session (Ctrl+D)** : outil de débuggage pour l IA, aucun rapport avec git, pas de repli git diff. Lignes modifiées plus 3 lignes de contexte, depuis la première photographie RAM de la session.
* **Préfixe arbre** : vert modifié ok, jaune bouclier RAM restauré (nom barré), rouge modifié en échec. Rouge uniquement si le fichier a réellement changé, donc toujours un diff à visualiser.
* **Couleurs arbre** : noms gris foncé, dossiers bleus gras, .md violet nom et extension, main.* couleur de son extension, extensions rs jaune, toml/lock cyan. Couleurs centralisées dans theme.rs.
* **Diff visuel** : ajouts fond vert, suppressions fond rouge, mots changés surlignés vif sur les paires -/+, lignes longues repliées.
* **Autofix** : catalogue des erreurs récurrentes de l IA en bash/python (heredoc, guillemets, echappements), réparées avant exécution pour éviter un aller-retour Ctrl+V. Chaque règle : déclencheur étroit, test positif et test négatif, ne jamais corriger par erreur ce qui était correct.
* **Archives** : lecture zip et 7z par le programme 7z, tar.xxx par tar en une passe (7z traverse tar compressé en deux passes, vérifié par test), création 7z et zip par 7z, paquet Arch par makepkg (bsdtar + zstd), asset workflow en tar.zst, gz en lecture seule. Détection 7z au démarrage : si absent, archivage grisé en config et menu, F8 désactivé avec avertissement, restauration et purge Ctrl+F8 libres.
* **Projets** : menu Projets, Nouveau projet crée le dossier et lance cargo init --bin --vcs none puis bascule dessus, Détruire projet exige YES tapé au Shift lettre par lettre, CapsLock inopérant assumé comme sécurité supplémentaire, cible enfant direct du dossier projets avec Cargo.toml, jamais Sourcerer lui-même.
* **Auto-envoi retour IA** : option config Retour IA, apres copie du retour BIP RETOUR ou erreur, attend la perte de focus de Sourcerer puis 5 s hors focus, reset si refocus, puis Ctrl+V et Entree simules via clavier virtuel evdev dans le chat. Aucune dependance systeme, crate evdev, droits uinput requis.
* **Erreurs IA candidates autofix** : ancre assert count à 0 parce que déjà appliquée ou bloc exécuté deux fois (autofix tolère le déjà appliqué : assert old/new, boucle a/b, helper déjà présent), ancre count supérieur à 1 occurrences multiples non prévues, if enchaînés sur une ligne (clippy possible_missing_else), filter().next_back() au lieu de rfind, matches!(x, None) dans les tests, commande cargo && cargo hors fenêtre cargo donc silencieuse en succès, supposition sur un format sans test réel, insertion avant un fn en oubliant son attribut #[test] au-dessus (autofix déduplique sur warning duplicated attribute).
* **Disque évité au maximum** : temporaire égale RAM (/dev/shm via ram_dir), extraction de restauration en RAM, copie dans le projet seulement après validation. Ctrl+F8 purge les archives en gardant les 3 verrouillées.
* **Souris** : file d événements vidée à chaque tour, seul le dernier déplacement est traité, le survol ne rejoue pas le trajet. Menu : zone de grâce avant fermeture.
