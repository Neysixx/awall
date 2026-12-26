# awall

<img src="logo/awall.svg" width="96" alt="">

Fonds d'écran ASCII animés. Un seul binaire en Rust : l'application, le moteur et l'intégration au bureau.

## Installer

    curl -fsSL https://github.com/Neysixx/awall/releases/latest/download/install.sh | sh

Tant que le dépôt est privé, il faut GitHub CLI, connecté :

    gh release download --repo Neysixx/awall --pattern install.sh --output - | sh

La même commande met à jour. L'installation reconnaît le système :

| Système | Application | Fond derrière les icônes |
|---|---|---|
| GNOME 50, Wayland | oui | oui, après une déconnexion la première fois |
| Autre bureau Linux sous Wayland | oui | pas encore |
| macOS | pas encore | pas encore |

## Utiliser

    awall                    # ouvre l'application
    awall set mon-fond.awall # change de fond
    awall pause              # fige, puis awall resume
    awall mon-fond.awall     # montre un fond dans une fenêtre

L'animation s'arrête seule quand des fenêtres couvrent le bureau, et sur batterie (réglable dans les réglages rapides).
Le mode OLED, actif par défaut, éteint les pixels sombres.

En cas de problème, depuis une console (Ctrl+Alt+F3) : `gnome-extensions disable awall@neysixx.github.io`

## Développer

    cargo build --release && cargo test
    ./target/release/awall install        # installe la version compilée
    python3 mesure.py fonds/meduse.html   # compare avec un navigateur, 50 s

- `src/` : application, moteur, commandes et installation
- `assets/` : shaders, polices et images d'exemple
- `extension/` : intégration à GNOME Shell

Publier : changer `version` dans `Cargo.toml`, puis pousser le tag `vX.Y.Z`. GitHub compile, teste et crée la release.

Polices intégrées : DejaVu Sans Mono Bold (licence DejaVu / Bitstream Vera) et Ubuntu Sans Mono (`assets/UbuntuSansMono-LICENCE.txt`).
