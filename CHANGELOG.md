# Changelog

## Non publié

### Ajouté
- Auto-envoi du retour IA dans le chat via evdev, securise par le focus
- Nouveau projet dans le menu Projets : cargo init et bascule directe
- Saisie majuscules au Shift corrigée, confirmation YES de destruction incluse
- Détection 7zip : archivage grisé et F8 désactivé si le programme est absent, avertissement en config
- Zip créé et lu par 7z, tar.xxx par tar, asset workflow en tar.zst, gz en lecture seule
- Aide : section Archives, formats lus et cas 7zip absent
- TODO update permanent sur le projet sourcerer
- Patch archive : tar et zip à côté de Cargo.toml, extraction 7z en RAM, récap Écraser/Créer/A jour/Ambigu/Introuvable/Refusé avant application
- Déclenchement du patch par navigation sur l archive, F9, Entrée ou double-clic, même récap dans tous les cas
- F9 cycle entre les archives présentes et déplace la sélection sur celle traitée
- Aperçu du contenu des archives en arbre, comme le treeview
- Balayage lumineux sur le nom des archives tar et zip, extension comprise
- Jauge de progression dans le splash pour tous les boutons sécurisés : patch, annulation de commande, restauration, commit, push
- Navigation PageUp/PageDown et Début/Fin dans le treeview

### Corrigé
- Double-clic sur une archive n ouvre plus l archiveur par défaut via MIME, récap interne à la place
- Dossier parent unique retiré seulement s il retombe sur le projet, src/ n est plus confondu avec un emballage
- Splash honnête quand le patch n applique rien
- Flèches de navigation libres pendant le récap patch, bouger annule le plan en attente
- Jauges locales des fenêtres annulation et git retirées, doublon avec le splash

### Modifié
- A JOUR en vert dans le récap patch, fichiers déjà identiques sautés à l application

### Connu, non corrigé
- Restauration interrompue par coupure de courant : projet à moitié recopié

## 0.2.0 — 2026-12-31

### Ajouté
- Compilation en RAM : target partagé dans /dev/shm, disque épargné
- Archive compressée en RAM, copiée sur disque une fois finie
- Bouton sécurisé pour annuler une commande en cours
- Mémoire du choix dans le menu package, persistée en config
- Ménage des résidus RAM au démarrage après pkill
- Splash sur archives, destruction, TODO et commits sauvegardés
- Balise de relance pour réexécuter une commande cargo

### Corrigé
- Entrée ne confirme plus arrêt de makepkg, maintien 2s exigé
- Annulation tue tout le groupe de processus et nettoie la RAM
- Quitter refusé pendant une tâche qui écrit en fond
- Modal crates ne se rouvre plus tout seul après fermeture
- Picker de démarrage au clavier seul, souris retirée
- Doublon assertions géométrie retiré

### Modifié
- Écriture persistance atomique et seulement si changement
- Aide F1 : section Sécurité et RAM

<!-- test diamant racine -->
