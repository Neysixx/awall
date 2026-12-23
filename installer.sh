#!/bin/sh
# Installe le moteur dans ~/.local/bin et l'extension GNOME, sans l'activer.
set -eu
cd "$(dirname "$0")"
uuid=awall@neysixx.github.io
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cargo build --release
install -Dm755 target/release/awall "$HOME/.local/bin/awall"
gnome-extensions pack extension --force --out-dir "$tmp" \
    --extra-source=engine.js --extra-source=backgrounds.js --extra-source=coverage.js
gnome-extensions install --force "$tmp/$uuid.shell-extension.zip"

cat <<FIN
Installé. Déconnecte-toi puis reconnecte-toi, ensuite :
  gnome-extensions enable $uuid
En cas de problème, depuis une console (Ctrl+Alt+F3) :
  gnome-extensions disable $uuid
FIN
