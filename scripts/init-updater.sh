#!/usr/bin/env bash
# À lancer une seule fois : crée la paire de clés qui signe les mises à jour, inscrit la clé
# publique et l'adresse du dépôt dans app/tauri.conf.json, et dépose la clé privée dans les
# secrets GitHub si l'outil `gh` est disponible.
#
#   scripts/init-updater.sh PROPRIETAIRE/DEPOT        ex. scripts/init-updater.sh deliphop/multiviewer
set -euo pipefail

repo="${1:?usage : scripts/init-updater.sh PROPRIETAIRE/DEPOT}"
key="${MULTIVIEW_KEY:-$HOME/.tauri/multiview.key}"
cd "$(dirname "$0")/.."

if ! cargo tauri --version >/dev/null 2>&1; then
  echo "Installation de l'outil Tauri (quelques minutes)…"
  cargo install tauri-cli --version "^2" --locked
fi

if [ -s "$key" ]; then
  echo "Clé existante conservée : $key"
else
  mkdir -p "$(dirname "$key")"
  cargo tauri signer generate --ci -w "$key" >/dev/null
  chmod 600 "$key"
  echo "Clé créée : $key"
fi

python3 - "$repo" "$(cat "$key.pub")" <<'PY'
import json, sys
repo, pubkey = sys.argv[1], sys.argv[2].strip()
path = "app/tauri.conf.json"
conf = json.load(open(path, encoding="utf-8"))
conf["plugins"]["updater"] = {
    "pubkey": pubkey,
    "endpoints": [f"https://github.com/{repo}/releases/latest/download/latest.json"],
}
with open(path, "w", encoding="utf-8") as f:
    json.dump(conf, f, indent=2, ensure_ascii=False)
    f.write("\n")
print("app/tauri.conf.json mis à jour (clé publique + adresse des mises à jour).")
PY

if command -v gh >/dev/null 2>&1 && gh repo view "$repo" >/dev/null 2>&1; then
  gh secret set TAURI_SIGNING_PRIVATE_KEY -R "$repo" < "$key"
  echo "Secret TAURI_SIGNING_PRIVATE_KEY déposé dans $repo."
else
  echo
  echo "À faire à la main : sur GitHub, Settings > Secrets and variables > Actions > New repository secret"
  echo "  Nom    : TAURI_SIGNING_PRIVATE_KEY"
  echo "  Valeur : le contenu du fichier $key"
fi

echo
echo "IMPORTANT : sauvegarde $key en lieu sûr et ne le mets jamais dans le dépôt."
echo "Sans ce fichier, les postes déjà installés ne pourront plus jamais se mettre à jour."
