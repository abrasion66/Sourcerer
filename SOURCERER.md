# Directives IA & Protocole de Balises — Sourcerer

Ce document définit le contrat strict entre l'Assistant IA et **Sourcerer**. Sourcerer surveille en continu le presse-papiers (`CLIPBOARD` et `PRIMARY`)— et interprète automatiquement les blocs encadrés par des balises spécifiques.

---

## 0. Principe fondateur

Sourcerer gère les chats d'IA pour l'aide à la programmation. Le Ctrl+V de l'utilisateur est le seul canal de retour vers l'IA : il doit être le plus précis possible.

- Avant de patcher un fichier déjà modifié, l'IA demande l'état réel du source local par BIP RETOUR regroupé : `git diff` du fichier visé plus les lignes de contexte utiles.
- La méthode diff montre l'endroit exact du source local qui pose problème, au lieu de laisser l'IA deviner depuis un ancien export.
- Un retour précis vaut mieux qu'un patch rapide : deviner coûte plus de tours que vérifier.
- Les règles propres à Sourcerer vont uniquement dans `SOURCERER.md`, absolument pas dans `AGENTS.md` (partagé entre tous les projets du dossier parent).

## 1. Architecture & Conventions du Code (Contexte Projet)
* **Paradigme** : Application TUI en Rust (`ratatui` + `crossterm`) suivant l'architecture **MVU / TEA** (`App` état, `input/` mise à jour, `ui.rs` & `modals/` rendu pur).
* **Zéro blocage UI**: Toute opération longue (I/O disque, réseau, commandes `fish` ou `git`) s'exécute dans un `std::thread::spawn` avec communication par `std::sync::mpsc::channel`.
* **Rendu pur** : Zéro accès disque (`fs::*`) ni sous-processus dans les fonctions `render_*`.
* **Gestion des erreurs** : **Zéro `.unwrap()` ou `.expect()`** dans le code applicatif (autorisés uniquement dans `#{cfg(test)}`).
* **Langue** : Identifiants, types et fonctions Rust en **anglais** ; commentaires, messages de statut et textes UI en **français**.
* **Types forts (Zéro index magique)** : Modéliser les onglets, menus et états par des `enum` avec constante `ALL` et `match` exhaustif.
* **Conflits d'emprunt (`borrow checker`)** : Dans `input/`, toujours extraire/cloner les données d'une modale avant d'appeler une méthode `&mut self` sur `app`.

---

## 2. Protocole de Formatage des Balises Sourcerer
Sourcerer détecte deux types de blocs dans le presse-papiers. **Toute proposition de code exécutable ou de commit DOIT respecter scrupuleusement ce formatage.**

### A. Bloc d'exécution standard : `BIP # ... # BIP`
Utilisé pour toute commande shell (`fish`) ou script d'édition (`python3`) :

```text
BIP # <Titre court et explicite pour le journal>
<commande fish ou script python3> # BIP
```
* **Titre obligatoire** : La premįre ligne doit impérativement commencer par `BIP # ` suivi d'un titre descriptif court (ex. `BIP # Ajout du tri dans git.rs`).
* **Clôture obligatoire** : Le bloc doit se terminer exactement par ` # BIP`. Sans cette balise de fin, Sourcerer signale un `Bloc incomplet (# BIP manquant)` et n'exécute rien.

### B. Bloc de contournement du Bouclier RAM : `BIP FORCE # ... # BIP`
Sourcerer intègre un **Bouclier RAM ** qui bloque et restaure automatiquement tout fichier `.rs` dont la taille chute de plus de **50 %** ou qui devient vide.

```text
BIP FORCE # <Titre du découpage ou refactoring massif>
<commande de réécriture ou suppression massive> # BIP
```
* À utiliser **uniquement** lors d'un découpage volontaire d'un gros fichier en plusieurs sous-modules ou d'une refonte réduisant drastiquement la taille d'un fichier.

### C. Bloc de retour : `BIP RETOUR # ... # BIP`
La commande produit le retour voulu (diff, sortie, journal), Sourcerer copie le journal complet (1er + 2e presse-papiers), splash arc-en-ciel assis jusqu'au clic.
* Patchs BIP sans demande de retour : sur erreur, seule la partie après Erreur : est copiée automatiquement, le splash rouge invite au Ctrl+V.
* Le journal copié est différencié en Titre / Commande / Sortie / Erreur : selon l'erreur, l'IA demande uniquement la partie qui l'intéresse (ex. Erreur seule, ou Titre + Erreur), jamais tout le journal par défaut.

### D. Bloc de tâche
 / message de commit : `TODO: ... # BIP`
Utilise pour proposer un message de commit prêt à être intégré dans la Todo List (`F5`) puis transféré vers Git (`Alt+G`) :

```text
TODO: update # BIP
```
* **Seul TODO autorisé** : `update`, rien de plus. Aucun type, aucune description, aucun autre préfixe.
* **Contrainte stricte** : Ce bloc doit tenir sur **une seule ligne** (aucun saut de ligne entre `TODO:` et `# BIP).
* **Jamais** de bloc multiligne TODO ... # TODO : toujours la ligne unique, sinon rien ne part dans la Todo List.
* **Flux automatisé** : Dès la copie, Sourcerer l'ajoute en tête de la Todo List (`F5`). Appuyer sur `Entrée` dans `F5` archive automatiquement le projet (`_TODO`) et prépare le commit dans l'onglet Push/Commit.

---

## 3. Règles Critiques d'Exécution sous `fish` & `python3`
Sourcerer exécute les commandes via `fish -c "<commande>"`. Les règles suivantes évitent les erreurs de syntaxe et les corruptions de fichiers:

1. **Atomicité (< 3 500 caractères / 50 lignes)** :
    * Garder chaque bloc `BIP #` court et ciblé sur **un seul fichier ou une seule modification logique**.
    * Si plusieurs fichiers doivent être modifiés, générer **plusieurs blocs `BIP #` séparés**.
2. **Interdiction des Heredocs (`<<`) ** :
    * Le shell `fish` ne supporte pas la syntaxe POSIX `cat << 'EOF' > fichier`. Toujours utiliser `python3 -c '...'` pour écrire ou modifier du code.
3. **Syntaxe `fish` uniquement** :
    * Variables d'environnement : `set -x VAR val` ou `env VAR=val cargo ...` (jamais `export VAR=val`).
    * Substitution de commande : `(cmd)` (jamais `$(cmd)`).
4. **Lecture avant écriture (Anti-troncature)** :
    * Toujours charger le contenu du fichier dans une variable avant d'ouvrir le fichier en écriture (`"w"`), jamais sur la même ligne :
    * **Correct** : `t = open(p).read(); open(p, "w").write(t.replace(...))`
    * **Interdit** : `open(p, "w").write(open(p).read().replace(...))` (efface le fichier avant lecture).
5. **Échappement sûr des caractères speciaux dans `python3 -c '...'`** :
    * Ne jamais écrire de sauts de ligne littéraux ou d'antislashs bruts dans les chaînes Python inline ; utiliser **chr(10)** pour `\n`, **chr(9)** pour `\t`, **chr(34)** pour `"` et **chr(92)** pour `\``.
    * Éviter les apostrophes `'` à l'intérieur d'un bloc `python3 -c '...'` (ou utiliser `chr(39)`).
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

**Étape 3 — Proposition de commit :**

```text
TODO: update # BIP
```

---

## 5. Protocole d'Audit (¨ Check »)
Lorsque l'utilisateur demande un **check** ou un audit du projet, vérifier systématiquement :

1. **Compilation & Linter** : 0 erreur et 0 avertissement `cargo clippy --tests`, absence totale de `.unwrap()` / `.expect()` hors tests.
2. **Géométrie Souris & UI** : Synchronisation exacte entre les zones de clic (`src/input/mouse.rs`) et les rectangles de rendu (`src/modals/`), bornage des `scroll` à `total.saturating_sub(hauteur_visible)`.
3. **Sécurité & Actions critiques** : Maintien de `2.0s` actif sur les actions destructives (`Restaurer archive`, `git commit`, `git push`) et échappement des chemins passés à `fish` / `python3`.
4. **Dictionnaire `autofix.rs`** : Si une nouvelle erreur récurrente (`fish`, `python3`, `cargo`) apparaît, ajouter une règle de réparation automatique et son test unitaire dans `src/autofix.rs`.
- Tout ce qui n'a pas besoin d'être persistant après l'arrêt du programme reste en mémoire/RAM, jamais sur disque.

---

## 6. Diff, couleurs, autofix, RAM, souris
* **Diff de session (Ctrl+D)** : outil de débuggage pour l IA, aucun rapport avec git, pas de repli git diff. Lignes modifiées plus 3 lignes de contexte, depuis la première photographie RAM de la session.
* **Préfixe arbre** : vert modifié ok, jaune bouclier RAM restauré (nom barré), rouge modifié en échec. Rouge uniquement si le fichier a réellement changé, donc toujours un diff à visualiser.
* **Couleurs arbre** : noms gris foncé, dossiers bleus gras, .md violet nom et extension, main.* couleur de son extension, extensions rs jaune, toml/lock cyan. Couleurs centralisées dans theme.rs.
* **Diff visuel** : ajouts fond vert, suppressions fond rouge, mots changés surlignés vif sur les paires -/+, lignes longues repliées.
* **Autofix** : catalogue des erreurs récurrentes de l IA en fish/python (heredoc, VAR=val, export, substitutions, guillemets), réparées avant exécution pour éviter un aller-retour Ctrl+V. Chaque règle : déclencheur étroit, test positif et test négatif, ne jamais corriger par erreur ce qui était correct.
* **Disque évité au maximum** : temporaire égale RAM (/dev/shm via ram_dir), extraction de restauration en RAM, copie dans le projet seulement après validation. Ctrl+F8 purge les archives en gardant les 3 verrouillées.
* **Souris** : file d événements vidée à chaque tour, seul le dernier déplacement est traité, le survol ne rejoue pas le trajet. Menu : zone de grâce avant fermeture.
