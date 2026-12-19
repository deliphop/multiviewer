Bibliothèque NDI® intégrée aux installeurs.

Le workflow Release (.github/workflows/release.yml) dépose ici, avant de construire les
installeurs, la bibliothèque d'exécution NDI du système visé (libndi.dylib,
Processing.NDI.Lib.x64.dll ou libndi.so.6) avec ses licences. Ces fichiers ne sont pas
versionnés. Sans eux, Multiview cherche la bibliothèque NDI installée sur le poste.

NDI® est une marque déposée de Vizrt NDI AB — https://ndi.video
