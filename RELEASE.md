# Publier une version de Multiview

Ce document s'adresse à la personne qui maintient le dépôt. Pour installer et utiliser
l'application, voir le [README](README.md).

---

## Sommaire

- [Vue d'ensemble](#vue-densemble)
- [Mise en place (une seule fois)](#mise-en-place-une-seule-fois)
- [Publier une version](#publier-une-version)
- [Vérifier une version publiée](#vérifier-une-version-publiée)
- [Ce que font les workflows](#ce-que-font-les-workflows)
- [Dépannage](#dépannage)
- [Clé de signature perdue ou compromise](#clé-de-signature-perdue-ou-compromise)

---

## Vue d'ensemble

```
scripts/release.sh X.Y.Z
   │  numéro de version identique partout, commit, tag vX.Y.Z, push
   ▼
workflow Release (GitHub Actions, déclenché par le tag)
   │  tests, puis installeurs macOS / Windows / Linux,
   │  signatures .sig et latest.json, dans un BROUILLON de release
   ▼
publication manuelle du brouillon (onglet Releases)
   │
   ▼
les postes installés voient la mise à jour au lancement suivant
```

Deux signatures différentes existent, à ne pas confondre :

| | Rôle | État |
|---|---|---|
| Signature de mise à jour (`.sig`, clé Tauri) | Les postes installés refusent toute mise à jour qui n'est pas signée par ta clé | En place |
| Signature Apple / Microsoft | Évite l'avertissement à la première installation | Absente (compte développeur payant requis) |

## Mise en place (une seule fois)

### Prérequis

- Le dépôt GitHub existe et contient le projet.
- Le dépôt, ou au moins ses releases, est **public** : les postes installés lisent
  `latest.json` sans authentification.
- Rust est installé. L'outil `gh` (GitHub CLI) est facultatif.

### Créer les clés

Depuis la racine du projet :

```sh
scripts/init-updater.sh PROPRIETAIRE/DEPOT        # ex. scripts/init-updater.sh deliphop/multiviewer
```

Le script :

1. crée la paire de clés dans `~/.tauri/multiview.key` (clé privée) et
   `~/.tauri/multiview.key.pub` (clé publique), hors du dossier du projet ;
2. inscrit la clé publique et l'adresse des mises à jour dans `app/tauri.conf.json` ;
3. dépose la clé privée dans le secret GitHub `TAURI_SIGNING_PRIVATE_KEY` si `gh` est
   disponible, sinon indique comment le faire à la main.

Si une clé existe déjà à cet emplacement, elle est conservée : relancer le script ne casse rien.

### Déposer le secret à la main (sans `gh`)

Sur GitHub : **Settings > Secrets and variables > Actions > New repository secret**

- Nom : `TAURI_SIGNING_PRIVATE_KEY`
- Valeur : le contenu de `~/.tauri/multiview.key` (sur macOS : `pbcopy < ~/.tauri/multiview.key`)

Un secret disparaît si le dépôt est supprimé : il faut alors le redéposer.

### Enregistrer la clé publique

```sh
git add app/tauri.conf.json
git commit -m "Clé publique des mises à jour"
git push
```

### Règles pour la clé privée

- **Jamais dans le dépôt.** Le `.gitignore` exclut `*.key` et `*.key.pub`, mais rien
  n'empêche de la coller dans un autre fichier, une issue ou un message.
- **Sauvegardée hors de la machine** (gestionnaire de mots de passe, support chiffré).
  Sans elle, les postes déjà installés ne peuvent plus jamais être mis à jour.
- **Sans mot de passe** par défaut : quiconque obtient le fichier peut signer une mise à jour.

## Publier une version

### 1. Préparer

- Les modifications sont **enregistrées sur le disque** et committées : `git status --short`
  ne montre rien. Un fichier modifié dans un éditeur mais pas enregistré ne part pas.
- La copie locale est à jour : si un fichier a été modifié sur le site de GitHub, faire
  **Pull origin** dans GitHub Desktop avant toute autre chose.
- La CI est verte sur `main`.
- Le numéro suit la version publiée précédente (`0.1.0` → `0.1.1` pour un correctif,
  `0.2.0` pour une nouveauté).

### 2. Lancer

Toujours depuis le dossier du projet :

```sh
cd ~/Project/multiview/multiviewer
scripts/release.sh 0.2.0
```

Le script met `0.2.0` dans `app/tauri.conf.json`, `app/Cargo.toml`, `core/Cargo.toml` et
`Cargo.lock`, crée le commit « Version 0.2.0 » et le tag `v0.2.0`, puis pousse les deux.

Si le push échoue (authentification gérée par GitHub Desktop, par exemple), le commit et le
tag sont déjà créés en local : les pousser depuis GitHub Desktop, **tag compris**.

**Ne jamais créer de tag à la main**, ni dans GitHub Desktop ni dans le terminal : seul le
script garantit que le tag (`v0.2.0`, sans point après le « v ») et le numéro de version
dans les fichiers correspondent. Sinon le workflow s'arrête aussitôt (voir Dépannage).

### 3. Suivre le workflow

Onglet **Actions** > **Release** : une exécution doit apparaître dans la minute.
Compter 15 à 25 minutes. Les trois jobs (macOS, Windows, Linux) sont indépendants ; un échec
de l'un n'empêche pas les autres de déposer leurs fichiers.

### 4. Vérifier le brouillon

Onglet **Releases** : le brouillon « Multiview v0.2.0 » doit contenir :

| Fichier | Rôle |
|---|---|
| `Multiview_0.2.0_aarch64.dmg` | Installation macOS (Apple Silicon) |
| `Multiview_aarch64.app.tar.gz` + `.sig` | Mise à jour macOS |
| `Multiview_0.2.0_x64-setup.exe` + `.sig` | Installation et mise à jour Windows |
| `Multiview_0.2.0_x64_en-US.msi` + `.sig` | Variante d'installeur Windows |
| `Multiview_0.2.0_amd64.AppImage` + `.sig` | Installation et mise à jour Linux |
| `Multiview_0.2.0_amd64.deb` | Installation Linux (sans mise à jour automatique) |
| `latest.json` | Fichier lu par les postes installés |

### 5. Tester avant de publier

Télécharger l'installeur de son système depuis le brouillon et vérifier, **sans aucune
manipulation** (pas de `codesign` sur macOS) :

- l'application démarre ;
- un flux s'affiche (YouTube, RTSP…) ;
- le menu NDI liste les sources du réseau, et non « bibliothèque NDI introuvable ».

Sur macOS, lancer l'application **directement depuis la fenêtre du `.dmg`**, sans la copier
dans Applications : la version précédente reste installée, ce qui permet ensuite de tester
la mise à jour.

### 6. Publier

Crayon d'édition du brouillon, compléter les notes de version si besoin, puis
**Publish release**. Tant que la release reste en brouillon, aucun poste ne voit la mise à jour.

## Vérifier une version publiée

Sur un poste où la version précédente est installée :

1. Lancer l'application : elle affiche « La version X.Y.Z est disponible (version installée : …) ».
2. Cliquer **Installer** : téléchargement, vérification de la signature, redémarrage.
3. Relancer : le message ne doit plus apparaître. Le numéro installé se lit aussi dans les
   informations de l'application (macOS : clic droit > Lire les informations).

L'application ne s'installe jamais sans accord, pour ne pas couper des flux en pleine
utilisation.

## Ce que font les workflows

| Fichier | Déclencheur | Étapes |
|---|---|---|
| `.github/workflows/ci.yml` | Push sur `main`, pull request | Format (Linux), Clippy sans avertissement, tests, sur Ubuntu 24.04, macOS et Windows (Windows non bloquant) |
| `.github/workflows/release.yml` | Tag `v*`, ou bouton « Run workflow » | Contrôles, dépendances, tests, bibliothèque NDI, installeurs signés, brouillon de release |
| `.github/actions/deps/action.yml` | Utilisé par les deux | Installe GStreamer selon le système et calcule la clé du cache de compilation |

Contrôles faits au début du workflow Release, qui l'arrêtent avec un message explicite :

- le tag correspond à la version de `app/tauri.conf.json` ;
- le secret `TAURI_SIGNING_PRIVATE_KEY` existe ;
- `app/tauri.conf.json` ne contient plus les valeurs d'exemple.

**Bibliothèque NDI** : avant de construire, le workflow dépose dans `app/ndi/` la
bibliothèque d'exécution NDI du système visé, prise dans le paquet npm `@grandi/<système>`
(version figée), avec ses licences. `tauri.conf.json` l'intègre à l'application
(`"resources": { "ndi/*": "ndi/" }`). Ces fichiers ne sont pas versionnés ; seul
`app/ndi/README.txt` l'est, pour que le dossier existe. Les conditions de la licence du SDK
NDI s'appliquent : mention « NDI® est une marque déposée de Vizrt NDI AB » et lien vers
ndi.video près du choix NDI et dans la documentation, licences livrées avec la bibliothèque.

Le workflow Release tourne sur **Ubuntu 22.04** (et non 24.04) pour que les installeurs Linux
fonctionnent aussi sur des systèmes plus anciens.

## Dépannage

| Symptôme | Cause | Solution |
|---|---|---|
| Aucune exécution Release après le push du tag | Tag resté en local, ou poussé dans le même envoi que le tout premier commit du dépôt | Vérifier que le tag apparaît sur GitHub, puis Actions > Release > **Run workflow** en choisissant ce tag |
| « Le tag … ne correspond pas à la version … » | Tag créé à la main avec un autre numéro | Utiliser `scripts/release.sh` |
| « Secret TAURI_SIGNING_PRIVATE_KEY absent » | Secret jamais déposé, ou dépôt recréé | Redéposer le secret (voir plus haut) |
| « … contient encore les valeurs d'exemple » | `scripts/init-updater.sh` non lancé, ou résultat non committé | Lancer le script, committer `app/tauri.conf.json` |
| Ubuntu : `libgstreamer1.0-dev : Depends: libunwind-dev` | Conflit de paquets sur les machines Ubuntu 22.04 de GitHub | `libunwind-dev` doit figurer dans la liste Linux de `action.yml` |
| macOS : `ld: library 'gstapp-1.0' not found` | Cache de compilation construit avec une ancienne installation de GStreamer | Corrigé par la clé de cache ; sinon, supprimer les caches dans Actions > Caches |
| Windows : erreur 404 pendant l'installation de GStreamer | Le paquet Chocolatey pointe vers un fichier qui n'existe plus | `action.yml` utilise l'installeur officiel ; mettre à jour la version figée si elle disparaît |
| Une relance reproduit une erreur déjà corrigée | « Re-run » ou un lancement depuis un tag rejoue le commit du tag, avec ses anciens workflows | Publier une nouvelle version, ou lancer depuis `main` |
| Les postes ne proposent pas la mise à jour | Release encore en brouillon, dépôt privé, ou `latest.json` absent | Publier la release, rendre les releases publiques, vérifier les fichiers |
| Tag mal formé (`v.0.1.2`, `V0.1.2`…) ou créé sur le mauvais commit | Tag créé à la main | Supprimer le tag (voir plus bas), puis `scripts/release.sh` |
| macOS : l'application se ferme au lancement, rapport « Library missing… different Team IDs » | `"hardenedRuntime": false` absent du bloc `"macOS"` de `app/tauri.conf.json` : macOS refuse alors de charger GStreamer | Ajouter la ligne, publier une nouvelle version. Dépannage d'une version déjà installée : `codesign --force --deep --sign - /Applications/Multiview.app` |
| Version installée : menu « NDI® indisponible : bibliothèque NDI introuvable » | `"resources": { "ndi/*": "ndi/" }` absent de `app/tauri.conf.json` : la bibliothèque n'est pas intégrée | Ajouter la ligne, publier une nouvelle version. Vérification : `ls /Applications/Multiview.app/Contents/Resources/ndi/` |
| Linux : `cp: cannot stat …/LICENSE.pdf` à l'étape « Bibliothèque NDI » | Le paquet `grandi` Linux nomme sa licence `LICENSE` | L'étape copie `LICENSE.pdf` ou `LICENSE`, selon le cas |
| GitHub Desktop affiche « Stashed changes » | Un fichier a été modifié à la fois sur GitHub et en local | Vérifier d'être sur `main`, puis **Restore** (jamais **Discard**, qui supprime les modifications) |
| Des fichiers ont disparu après une copie dans le Finder | « Remplacer » dans le Finder remplace le dossier entier au lieu de fusionner | Restaurer les fichiers supprimés : `git ls-files --deleted -z \| xargs -0 git checkout --`. Pour copier un dossier, utiliser `cp -R source/. destination/` |

### Supprimer un tag raté

Tant qu'aucune release n'a été publiée avec, un tag se supprime sans risque, en local et sur
GitHub (remplacer `v0.1.2` par le tag concerné) :

```sh
git tag -d v0.1.2
git push origin :refs/tags/v0.1.2
```

Un brouillon de release créé par une exécution ratée se supprime dans l'onglet Releases.

Pour relancer une version sans changer de numéro : Actions > Release > **Run workflow**
depuis `main`. Le workflow construit la version inscrite dans `app/tauri.conf.json` et
complète le brouillon existant. Le tag reste alors sur l'ancien commit : à réserver aux
corrections qui ne touchent pas le code de l'application.

## Clé de signature perdue ou compromise

Les postes installés ne font confiance qu'à la clé publique embarquée dans leur version.
Changer de clé impose donc une **réinstallation manuelle** sur chaque poste.

1. Mettre l'ancienne clé de côté ou la supprimer (`~/.tauri/multiview.key` et `.pub`).
2. Relancer `scripts/init-updater.sh PROPRIETAIRE/DEPOT` : nouvelle paire, nouvelle clé
   publique dans `app/tauri.conf.json`, nouveau secret.
3. Committer, puis publier une nouvelle version avec `scripts/release.sh`.
4. Sur chaque poste : désinstaller, puis installer la nouvelle version depuis la release.

En cas de fuite, supprimer aussi le secret GitHub avant de le remplacer, et ne plus publier
de release signée avec l'ancienne clé.
