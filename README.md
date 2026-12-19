# Multiview

Mur d'images pour la surveillance de flux vidéo en direct. Une seule fenêtre affiche jusqu'à
16 sources, mélange de lecteurs web (YouTube, Vimeo) et de flux réseau décodés en natif
(RTSP, RTMP, SRT, HLS, UDP, NDI). Application de bureau pour macOS, Windows et Linux,
écrite en Rust (moteur GStreamer, fenêtre Tauri).

À l'origine, une page HTML de monitoring Vimeo/YouTube utilisée pour les championnats
d'Europe d'athlétisme.

---

## Sommaire

- [Fonctions](#fonctions)
- [Sources acceptées](#sources-acceptées)
- [Installation](#installation)
- [Utilisation](#utilisation)
- [Partage sur le réseau local](#partage-sur-le-réseau-local)
- [Compiler depuis les sources](#compiler-depuis-les-sources)
- [Architecture](#architecture)
- [CI/CD et mises à jour signées](#cicd-et-mises-à-jour-signées)
- [Configuration enregistrée](#configuration-enregistrée)
- [Limites connues](#limites-connues)
- [État des tests](#état-des-tests)
- [Feuille de route](#feuille-de-route)

---

## Fonctions

- **Jusqu'à 16 flux** dans une grille qui tient toujours dans la fenêtre, ou en disposition
  « un grand + vignettes ».
- **Flux natifs** décodés par GStreamer, avec **reconnexion automatique** (erreur, fin de
  flux, ou 15 s sans données) et la cause de l'erreur affichée sur la tuile.
- **Son en solo** : un seul flux audible à la fois, choisi d'un clic ou au clavier.
- **Vumètres** sur les flux natifs, actifs même quand le son est coupé.
- **Ajouter ou retirer un flux ne recharge pas les autres**.
- **Configuration enregistrée automatiquement** et restaurée au lancement.
- **Partage sur le réseau local** en lecture seule, protégé par un code d'accès.
- **Mises à jour automatiques signées** : l'application propose la nouvelle version et
  vérifie sa signature avant de l'installer.

## Sources acceptées

| Saisie | Exemple | Décodage |
|---|---|---|
| YouTube (vidéo, direct, short, ID) | `https://www.youtube.com/watch?v=…`, `youtu.be/…` | Lecteur web |
| Vimeo (vidéo ou ID) | `https://vimeo.com/123456789` | Lecteur web |
| Événement Vimeo | `https://vimeo.com/event/1234567` | Lecteur web |
| RTSP | `rtsp://192.168.1.20:554/stream` | Natif |
| RTMP | `rtmp://serveur/app/cle` | Natif |
| SRT | `srt://192.168.1.30:7001` | Natif |
| HLS | `https://…/live.m3u8` | Natif |
| UDP / RTP (MPEG-TS) | `udp://@239.0.0.1:5000` | Natif |
| Fichier | `file:///chemin/video.mp4` | Natif |
| NDI | `ndi:MACHINE (Nom de la source)` ou choix dans la liste | Natif |

Pour un flux RTSP derrière un NAT ou en Wi-Fi, cocher « RTSP : forcer TCP » avant l'ajout.

## Installation

Les installeurs sont publiés dans l'onglet **Releases** du dépôt.

**GStreamer n'est pas inclus dans les installeurs** : il doit être installé sur chaque
poste, avec les plugins base, good, bad, ugly et libav.

| Système | Installeur | GStreamer |
|---|---|---|
| macOS (Apple Silicon) | `Multiview_X.Y.Z_aarch64.dmg` | `brew install gstreamer` |
| Windows (x64) | `Multiview_X.Y.Z_x64-setup.exe` ou `.msi` | Installeur officiel MSVC x86_64 depuis gstreamer.freedesktop.org, dossier `bin` dans le `PATH` |
| Linux (x64) | `.AppImage` ou `.deb` | `gstreamer1.0-plugins-{base,good,bad,ugly} gstreamer1.0-libav` |

**NDI** : il faut en plus le plugin GStreamer `ndi` (gst-plugins-rs) et le runtime NDI
(fourni avec NDI Tools). Vérification : `gst-inspect-1.0 ndisrc`.

**Premier lancement sur macOS** : l'application n'est pas signée auprès d'Apple, macOS
la bloque. Clic droit sur l'app > Ouvrir, ou Réglages > Confidentialité et sécurité >
« Ouvrir quand même ».

Si l'application ne démarre pas, la lancer depuis un terminal pour voir l'erreur :

```sh
/Applications/Multiview.app/Contents/MacOS/multiview      # macOS
```

## Utilisation

Le menu s'ouvre avec le bouton rond en haut au centre.

| Action | Comment |
|---|---|
| Ajouter un flux | Coller une URL (ou choisir une source NDI), donner un nom, « Ajouter » |
| Activer le son d'un flux | Clic sur le bandeau de la tuile (ou sur l'image d'un flux natif), touches **1** à **9** |
| Couper tout le son | **M** ou « Couper le son » |
| Agrandir une tuile | Double-clic sur le bandeau ou bouton ⤢ ; **Échap** pour revenir |
| Plein écran | **F** ou « Plein écran » |
| Renommer | Bouton ✎ sur la tuile, **Entrée** pour valider |
| Relancer un flux figé | Bouton ↻ |
| Retirer un flux | Bouton ✕ |
| Qualité des aperçus natifs | Menu : 360p, 540p ou 720p |
| Sauvegarder ou transférer une config | Menu > « Importer / exporter » (JSON à copier-coller) |

« Importer / exporter » accepte aussi les anciens liens `#c=…` de la page HTML d'origine.

**Indicateurs sur les tuiles** : bordure et voyant rouges = flux audible ;
« CONNEXION » = connexion en cours ; « RECONNEXION » + message en bas = erreur, nouvelle
tentative automatique.

## Partage sur le réseau local

Menu > « Partager sur le réseau local » affiche un lien à ouvrir dans un navigateur sur un
autre poste du même réseau (port 47822 par défaut).

- **Lecture seule** : un poste spectateur ne peut ni ajouter, ni retirer, ni renommer de
  flux. Il peut choisir sa disposition et agrandir une tuile.
- **Code d'accès** inclus dans le lien ; sans lui l'accès est refusé. « Arrêter le partage »
  déconnecte les spectateurs.
- **Synchronisation** : les changements faits sur le poste principal apparaissent chez les
  spectateurs en une seconde environ.
- **Son** : les tuiles YouTube/Vimeo sont chargées par chaque spectateur, son compris ; pour
  les flux natifs, les spectateurs ont l'image et les vumètres, le son reste sur le poste
  principal.
- **Pas de chiffrement** (HTTP) : à réserver à un réseau de confiance.
- Chaque spectateur charge ses propres directs YouTube : la consommation internet se
  multiplie par le nombre de postes.

## Compiler depuis les sources

### Prérequis

| Système | À installer |
|---|---|
| Tous | Rust (rustup) et GStreamer ≥ 1.20 avec ses **fichiers de développement** |
| macOS | `brew install gstreamer pkgconf` |
| Linux (Debian/Ubuntu) | `libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev gstreamer1.0-plugins-{base,good,bad,ugly} gstreamer1.0-libav libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libayatana-appindicator3-dev libunwind-dev build-essential pkg-config` |
| Windows | Installeur officiel GStreamer MSVC x86_64 (installation de type développement), `pkg-config`, et `PKG_CONFIG_PATH` pointant vers son dossier `lib\pkgconfig` |

### Lancer

```sh
cargo run --release -p multiview-app      # application de bureau
cargo run --release -p multiview-core     # sans fenêtre : ouvrir l'adresse affichée dans un navigateur
```

Variable utile : `MULTIVIEW_NO_AUDIO=1` pour une machine sans sortie son.

### Vérifier avant de pousser

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
MULTIVIEW_NO_AUDIO=1 cargo test --workspace
```

## Architecture

```
core/                  moteur Rust
  src/engine.rs        un pipeline GStreamer par flux natif, reconnexion, audio solo, vumètres
  src/server.rs        serveur local (127.0.0.1:47821) : interface, API, WebSocket, partage réseau
  src/config.rs        configuration enregistrée
  ui/index.html        l'interface, embarquée dans le binaire
  tests/smoke.rs       test de bout en bout : le moteur décode une vraie vidéo
app/                   fenêtre de bureau Tauri 2 + vérification des mises à jour
scripts/               mise en place des clés de signature, publication d'une version
.github/               CI, livraison, installation des dépendances
```

Principes :

- **Flux natifs** : chaque flux tourne dans son propre thread. La vidéo est décodée,
  réduite et encodée en JPEG pour l'aperçu ; seule la dernière image compte, un client lent
  saute des images au lieu de prendre du retard. L'audio sort directement sur la sortie son
  du système.
- **Une seule connexion WebSocket** transporte toutes les images et tous les événements,
  car les navigateurs limitent le nombre de connexions par hôte.
- **YouTube et Vimeo restent des iframes** : leur image et leur son n'existent que dans
  l'interface, le moteur ne les voit pas.
- **L'interface passe par `http://127.0.0.1`** plutôt que par le schéma interne de Tauri, pour
  que les lecteurs YouTube/Vimeo reçoivent une origine HTTP normale.
- **Le serveur local refuse** les requêtes venues d'une autre page web (en-tête `Origin`) ou
  d'un nom de domaine pointant vers 127.0.0.1 (en-tête `Host`).

## CI/CD et mises à jour signées

### Workflows

| Fichier | Déclencheur | Rôle |
|---|---|---|
| `.github/workflows/ci.yml` | Push sur `main`, pull request | Format, Clippy sans avertissement, tests, sur Linux, macOS et Windows |
| `.github/workflows/release.yml` | Tag `vX.Y.Z` (ou lancement manuel) | Installeurs, signatures `.sig` et `latest.json`, attachés à un brouillon de release |
| `.github/actions/deps/action.yml` | Utilisé par les deux | Installe GStreamer selon le système ; la clé du cache suit l'installation de GStreamer |

### Mise en place (une seule fois)

```sh
scripts/init-updater.sh PROPRIETAIRE/DEPOT
git add app/tauri.conf.json && git commit -m "Clé publique des mises à jour" && git push
```

Le script crée la paire de clés dans `~/.tauri/multiview.key`, inscrit la clé publique et
l'adresse des mises à jour dans `app/tauri.conf.json`, et dépose la clé privée dans le secret
GitHub `TAURI_SIGNING_PRIVATE_KEY` (ou indique comment le faire à la main).

> **La clé privée ne doit jamais entrer dans le dépôt** (le `.gitignore` exclut `*.key`) et
> doit être sauvegardée hors de la machine. Sans elle, les postes déjà installés ne peuvent
> plus être mis à jour ; si elle fuit, n'importe qui peut signer une mise à jour.

### Publier une version

```sh
scripts/release.sh 0.2.0
```

Le script met le même numéro dans `app/tauri.conf.json`, `app/Cargo.toml`, `core/Cargo.toml`
et `Cargo.lock`, crée le commit et le tag `v0.2.0`, et pousse. Le tag déclenche le workflow
Release. Quand il a fini, **publier le brouillon** dans l'onglet Releases : tant qu'il reste
en brouillon, aucun poste ne voit la mise à jour.

Le workflow s'arrête dès le début si le tag ne correspond pas à la version, si le secret
manque, ou si `app/tauri.conf.json` contient encore les valeurs d'exemple.

### Côté postes installés

Au lancement, l'application lit `latest.json` de la dernière release publiée. Si une version
plus récente existe, elle demande avant d'installer (jamais sans accord, pour ne pas couper
les flux), vérifie la signature, puis redémarre.

Conditions : les releases doivent être **publiques** ; sous Linux, seule l'AppImage se met à
jour toute seule.

## Configuration enregistrée

Dans le dossier de configuration de l'utilisateur, sous `multiview/` :

| Système | Dossier |
|---|---|
| macOS | `~/Library/Application Support/multiview/` |
| Windows | `%APPDATA%\multiview\` |
| Linux | `~/.config/multiview/` |

- `config.json` : flux, disposition, qualité des aperçus.
- `share.json` : état du partage réseau et code d'accès. Le supprimer génère un nouveau code
  et invalide les anciens liens.

## Limites connues

- **GStreamer doit être installé à part** sur chaque poste.
- **Mac Intel non couvert** par les installeurs (Apple Silicon uniquement).
- **Pas de vumètre ni d'accès à l'image pour YouTube/Vimeo** : le navigateur interdit de lire
  le contenu d'un lecteur d'un autre site.
- **Les aperçus natifs sont réencodés** en JPEG (360 à 720p) : suffisant pour du monitoring,
  pas pour une image plein écran de qualité diffusion.
- **Décodage logiciel par défaut** : la charge processeur avec 16 flux natifs n'a pas été
  mesurée.
- **Installeurs non signés** auprès d'Apple et de Microsoft : avertissement à la première
  installation.
- **Partage réseau non chiffré.**

## État des tests

| Vérifié | Non vérifié |
|---|---|
| RTSP (TCP), SRT, HLS, fichiers, reconnexion automatique | NDI avec une vraie source |
| Vumètres, grille, ajout/retrait sans rechargement | RTMP |
| Partage réseau : code d'accès, lecture seule, synchronisation, arrêt | Sortie son réelle sur une carte son |
| Compilation et tuiles YouTube sur macOS (M4 Pro) | Vimeo |
| CI sur Linux, macOS et Windows | Fonctionnement réel sous Windows |
| Release : installeurs signés macOS et Windows | Mise à jour automatique de bout en bout |
| Installeurs signés Linux (en local) | Release Linux sur GitHub |
| Scripts `init-updater.sh` et `release.sh` | Charge avec 16 flux natifs |

## Feuille de route

- **Sortie HDMI** : afficher le multiview en plein écran, sans menu, sur un écran choisi.
- **Sortie SDI DeckLink** (cible : DeckLink 8K Pro, formats HD entrelacés et progressifs) :
  mosaïque des flux natifs composée par le moteur, noms et voyant de son incrustés, audio du
  flux solo embarqué. Les tuiles YouTube/Vimeo n'y apparaîtront pas.
- **Contrôle à distance** depuis le réseau, pour une machine en rack sans écran.
- **Détection des cartes AJA.**
