# Convention build.md

Un fichier build.md a la racine de chaque projet declare ses builds.
Sourcerer les affiche dans le menu makepkg, apres un separateur,
sous ses profils generes.

## Format

    # Builds

    ## nom-de-la-variante
    > Description affichee dans le menu
    workflow: release.yml
    commande en syntaxe fish

- ## nom : entree du menu
- > description : affichee a cote du nom, jamais executee
- workflow: fichier.yml : workflow 【entity-GitHub¦canonical_name=GitHub】 associe, pour le suivi CI
- le reste : commande executee telle quelle, syntaxe fish
  (env VAR=val commande, jamais VAR=val commande)

## Exemples

SparkMPV, generic et v3 :

    ## generic
    > Paquet Arch generique
    makepkg -f

    ## v3
    > Paquet Arch x86-64-v3
    workflow: release.yml
    env SPARK_V3=1 makepkg -f

Projet Linux et Windows :

    ## linux
    > Binaire Linux generique
    cargo build --release

    ## windows
    > Binaire Windows generique
    cargo build --release --target x86_64-pc-windows-gnu

## Sans build.md

Si le projet a un PKGBUILD sans build.md, Sourcerer propose
une entree unique Build du projet (PKGBUILD).

## Workflows GitHub

Onglet Workflows (CI) de la modale GitHub : cocher les variantes,
Entrée régénère .github/workflows/release.yml (une étape fish par
variante, deps fusionnées, marqueur sourcerer-variants), R lance
le workflow (gh), S liste les derniers runs. Aucune variante
cochée : workflow de base sur ./release et dist/.
