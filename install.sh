#!/bin/sh
# Télécharge la dernière version d'awall, la vérifie, puis lance « awall install ».
set -eu

repo=Neysixx/awall

fail() { echo "awall : $1" >&2; exit 1; }

fetch() {
    if curl -fsSL --proto '=https' -o "$tmp/$1" "https://github.com/$repo/releases/latest/download/$1" 2>/dev/null; then return; fi
    # Dépôt privé : GitHub CLI prend le relais s'il est connecté.
    command -v gh >/dev/null && gh release download --repo "$repo" --pattern "$1" --dir "$tmp" && return
    fail "téléchargement de $1 impossible"
}

main() {
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) file=awall-linux-x86_64 ;;
        Darwin-*) fail "macOS n'est pas encore pris en charge" ;;
        *) fail "pas de version pour $(uname -s) $(uname -m)" ;;
    esac
    command -v curl >/dev/null || fail "curl est nécessaire"
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    echo "Téléchargement d'awall…"
    fetch "$file"
    fetch "$file.sha256"
    (cd "$tmp" && sha256sum --check --quiet "$file.sha256") || fail "fichier abîmé, installation annulée"
    chmod +x "$tmp/$file"
    "$tmp/$file" install
}

main
