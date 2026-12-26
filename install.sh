#!/bin/sh
# Downloads the latest awall release, checks it, then runs "awall install".
set -eu

fail() { echo "awall: $1" >&2; exit 1; }

fetch() {
    curl -fsSL --proto '=https' -o "$tmp/$1" "https://github.com/Neysixx/awall/releases/latest/download/$1" || fail "could not download $1"
}

main() {
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) file=awall-linux-x86_64 ;;
        Darwin-*) fail "macOS is not supported yet" ;;
        *) fail "no build for $(uname -s) $(uname -m)" ;;
    esac
    command -v curl >/dev/null || fail "curl is required"
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    echo "Downloading awall…"
    fetch "$file"
    fetch "$file.sha256"
    (cd "$tmp" && sha256sum --check --quiet "$file.sha256") || fail "damaged file, installation cancelled"
    chmod +x "$tmp/$file"
    "$tmp/$file" install
}

main
