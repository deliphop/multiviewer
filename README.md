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
- [Mises à jour](#mises-à-jour)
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

**RTMP** : Multiview **lit** un flux depuis un serveur RTMP (nginx-rtmp, serveur de diffusion,
mélangeur qui en expose un). Il ne **reçoit** pas un flux poussé directement par un encodeur
comme OBS : l'encodeur doit envoyer vers un serveur, et Multiview lit sur ce serveur.

L'adresse doit être celle **du flux**, pas d'une page web : une adresse `https://…` qui ouvre
un lecteur dans un navigateur ne fonctionne pas (la tuile l'indique).

NDI® est une marque déposée de Vizrt NDI AB ([ndi.video](https://ndi.video)).

## Installation

Les installeurs se téléchargent dans la [dernière release](https://github.com/deliphop/multiviewer/releases/latest)
du dépôt, section **Assets**.

**GStreamer n'est pas inclus dans les installeurs.** Il doit être installé sur chaque poste,
avant Multiview. Sans lui, l'application ne démarre pas.

| Système | Matériel | Fichier à télécharger |
|---|---|---|
| macOS | Mac à puce Apple (M1 ou plus récent) | `Multiview_X.Y.Z_aarch64.dmg` |
| Windows | PC 64 bits | `Multiview_X.Y.Z_x64-setup.exe` |
| Linux | PC 64 bits | `Multiview_X.Y.Z_amd64.AppImage` (ou `.deb`) |

Les Mac à processeur Intel ne sont pas pris en charge pour l'instant.

### macOS

1. **Installer Homebrew**, s'il n'est pas déjà présent (vérification : `brew --version` dans
   le Terminal). Sinon, coller dans le Terminal la commande donnée sur [brew.sh](https://brew.sh).

2. **Installer GStreamer** :

   ```sh
   brew install gstreamer
   ```

3. **Vérifier** que GStreamer sait lire les flux réseau :

   ```sh
   for e in rtspsrc rtmp2src srtsrc hlsdemux ndisrc; do
     gst-inspect-1.0 --exists $e 2>/dev/null && echo "OK      $e" || echo "ABSENT  $e"
   done
   ```

   Des avertissements sur `gi.repository.Gst` ou sur des classes GTK en double peuvent
   s'afficher au premier lancement : ils sont sans conséquence.

4. **Installer Multiview** : ouvrir le `.dmg` téléchargé et glisser **Multiview** dans le
   dossier **Applications**.

5. **Premier lancement** : l'application n'est pas signée auprès d'Apple, macOS la bloque.
   Ouvrir **Réglages Système > Confidentialité et sécurité**, descendre jusqu'au message
   concernant Multiview et cliquer **Ouvrir quand même**. Sur les versions plus anciennes de
   macOS, un clic droit sur l'application > **Ouvrir** suffit. Cette étape n'est demandée
   qu'une fois.

6. **Autorisations réseau** : accepter l'accès au **réseau local** (nécessaire pour les flux
   RTSP, SRT ou NDI de la régie) et, au premier partage réseau, les **connexions entrantes**.
   Si un accès a été refusé : Réglages Système > Confidentialité et sécurité > Réseau local.

### Windows

1. **Installer GStreamer** : télécharger l'installeur **MSVC x86_64** sur
   [gstreamer.freedesktop.org/download](https://gstreamer.freedesktop.org/download/), le
   lancer et choisir l'installation **complète**.

2. **Vérifier** dans PowerShell :

   ```powershell
   gst-inspect-1.0 --version
   ```

   Si la commande est introuvable, ajouter le dossier `bin` de l'installation de GStreamer
   au `Path` : **Paramètres > Système > Informations système > Paramètres avancés du système
   > Variables d'environnement**, sélectionner **Path**, **Modifier**, **Nouveau**, coller le
   chemin du dossier `bin`, valider, puis ouvrir une nouvelle fenêtre PowerShell.

3. **Installer Multiview** : lancer `Multiview_X.Y.Z_x64-setup.exe`. Windows SmartScreen
   affiche un avertissement, l'installeur n'étant pas signé : **Informations
   complémentaires > Exécuter quand même**.

4. **Pare-feu** : au premier partage réseau, autoriser Multiview sur les réseaux **privés**.

> L'application n'a pas encore été essayée sur un vrai poste Windows : signaler tout problème.

### Linux (Debian, Ubuntu)

1. **Installer GStreamer** :

   ```sh
   sudo apt install gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
     gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav
   ```

2. **Installer Multiview**, au choix :

   - **AppImage** (recommandé, se met à jour toute seule) :

     ```sh
     chmod +x Multiview_X.Y.Z_amd64.AppImage
     ./Multiview_X.Y.Z_amd64.AppImage
     ```

     Si elle refuse de démarrer en parlant de FUSE : `sudo apt install libfuse2`
     (Ubuntu 22.04) ou `sudo apt install libfuse2t64` (Ubuntu 24.04 et plus récent).

   - **Paquet .deb** (pas de mise à jour automatique) :

     ```sh
     sudo apt install ./Multiview_X.Y.Z_amd64.deb
     ```

Sur une autre distribution, installer les paquets équivalents de GStreamer (plugins base,
good, bad, ugly et libav), puis utiliser l'AppImage.

### NDI (facultatif, tous systèmes)

La **bibliothèque NDI® est intégrée aux installeurs** : rien à installer de ce côté.

Il faut seulement le **plugin GStreamer `ndi`** (gst-plugins-rs). Vérification :
`gst-inspect-1.0 ndisrc` doit afficher la description de l'élément.

- **macOS** : inclus dans le GStreamer de Homebrew.
- **Windows** : normalement inclus dans l'installeur officiel de GStreamer (non vérifié).
- **Linux** : absent des paquets Debian et Ubuntu ; il faut le compiler depuis gst-plugins-rs.

Si le menu affiche « NDI® indisponible : plugin GStreamer NDI absent », c'est ce plugin qui manque.

Pour un lancement depuis les sources (`cargo run`), la bibliothèque n'est pas intégrée.
Multiview la cherche alors, dans cet ordre : le dossier indiqué par `NDI_RUNTIME_DIR_V6`
(ou `_V5`), un dossier `ndi` à côté de l'exécutable, puis le NDI SDK
(`/Library/NDI SDK for Apple/lib/macOS` sur macOS, runtime NDI 6 sous Windows) et les dossiers
standard du système.

Sur macOS, accepter l'accès au **réseau local** s'il est demandé.

La bibliothèque NDI est distribuée selon la licence du SDK NDI ; ses licences sont livrées
avec l'application (dossier `ndi`). NDI® est une marque déposée de Vizrt NDI AB
([ndi.video](https://ndi.video)).

### Vérifier l'installation

Lancer Multiview : le menu s'ouvre automatiquement. Coller l'adresse d'une vidéo YouTube,
cliquer **Ajouter** : la tuile doit apparaître et la vidéo démarrer. Cliquer sur le bandeau
de la tuile active le son.

### Si l'application ne démarre pas

Le plus souvent, GStreamer est absent ou introuvable. Lancer l'application depuis un terminal
pour lire le message d'erreur :

```sh
/Applications/Multiview.app/Contents/MacOS/multiview      # macOS
./Multiview_X.Y.Z_amd64.AppImage                          # Linux
```

Sous Windows, vérifier que `gst-inspect-1.0 --version` répond dans une nouvelle fenêtre
PowerShell.

### Désinstaller

- **macOS** : glisser Multiview depuis Applications vers la Corbeille.
- **Windows** : Paramètres > Applications > Multiview > Désinstaller.
- **Linux** : supprimer l'AppImage, ou `sudo apt remove multiview` pour le paquet .deb.

La configuration enregistrée reste en place (voir [Configuration enregistrée](#configuration-enregistrée)) ;
la supprimer à la main pour repartir de zéro.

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
scripts/               mise en place des clés de signature, publication d'une version (voir RELEASE.md)
.github/               CI, livraison, installation des dépendances (voir RELEASE.md)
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

## Mises à jour

Au lancement, l'application vérifie si une version plus récente a été publiée. Si c'est le
cas, elle propose de l'installer (jamais sans accord, pour ne pas couper les flux), vérifie
que la mise à jour est bien signée par le mainteneur, puis redémarre.

Sous Linux, seule l'AppImage se met à jour toute seule ; le `.deb` se réinstalle à la main.

La publication des versions, les workflows GitHub Actions et la gestion de la clé de
signature sont décrits dans [RELEASE.md](RELEASE.md).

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
| macOS : installeur 0.1.3 qui s'ouvre sans manipulation de signature | NDI sous Windows |
| macOS : NDI avec 4 sources réelles (Didascalia), bibliothèque NDI intégrée | NDI avec du matériel de régie réel |
| macOS : RTSP depuis un serveur MediaMTX (caméra DJI), tuiles YouTube | Sortie son réelle sur une carte son |
| RTSP (TCP), SRT, HLS, RTMP, fichiers, reconnexion automatique (Linux) | Vimeo |
| NDI sous Linux : 5 sources de test (dont une avec son), découverte, affichage, vumètre | Fonctionnement réel sous Windows |
| Vumètres, grille, ajout/retrait sans rechargement | Mise à jour automatique de bout en bout |
| Partage réseau : code d'accès, lecture seule, synchronisation, arrêt | Release Linux sur GitHub |
| CI sur Linux, macOS et Windows ; release signée macOS et Windows | Charge avec 16 flux natifs |
| Scripts `init-updater.sh` et `release.sh` | |

## Feuille de route

- **Sortie HDMI** : afficher le multiview en plein écran, sans menu, sur un écran choisi.
- **Sortie SDI DeckLink** (cible : DeckLink 8K Pro, formats HD entrelacés et progressifs) :
  mosaïque des flux natifs composée par le moteur, noms et voyant de son incrustés, audio du
  flux solo embarqué. Les tuiles YouTube/Vimeo n'y apparaîtront pas.
- **Contrôle à distance** depuis le réseau, pour une machine en rack sans écran.
- **Détection des cartes AJA.**
