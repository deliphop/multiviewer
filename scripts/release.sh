#!/usr/bin/env bash
# Publie une version : met le même numéro partout, crée le commit et le tag, et pousse.
# Le tag déclenche la construction des installeurs signés (workflow Release).
#
#   scripts/release.sh 0.2.0
set -euo pipefail

version="${1:?usage : scripts/release.sh X.Y.Z}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Numéro attendu sous la forme X.Y.Z"; exit 1; }
cd "$(dirname "$0")/.."
[ -z "$(git status --porcelain)" ] || { echo "Des modifications ne sont pas commitées : commit d'abord."; exit 1; }

python3 - "$version" <<'PY'
import json, re, sys
version = sys.argv[1]
path = "app/tauri.conf.json"
conf = json.load(open(path, encoding="utf-8"))
conf["version"] = version
with open(path, "w", encoding="utf-8") as f:
    json.dump(conf, f, indent=2, ensure_ascii=False)
    f.write("\n")
for path in ("app/Cargo.toml", "core/Cargo.toml"):
    text = open(path, encoding="utf-8").read()
    text, n = re.subn(r'(?m)^version = "[^"]*"', f'version = "{version}"', text, count=1)
    assert n == 1, path
    open(path, "w", encoding="utf-8").write(text)
PY

cargo update --workspace --quiet          # reporte le numéro dans Cargo.lock (la CI compile en --locked)
git add app/tauri.conf.json app/Cargo.toml core/Cargo.toml Cargo.lock
git commit -m "Version $version"
git tag "v$version"
git push origin HEAD "v$version"
echo "Tag v$version poussé : suivre le workflow Release, puis publier le brouillon de release."
