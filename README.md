# awall

Fonds d'écran ASCII animés pour GNOME 50 (Wayland). Moteur natif en Rust, bien plus léger qu'une vidéo ou un navigateur.

## Installer

    ./installer.sh
    # se déconnecter, se reconnecter, puis :
    gnome-extensions enable awall@neysixx.github.io

Le bouton « Fond ASCII » des réglages rapides allume, éteint et configure le fond.

## Utiliser

    awall config                  # créer, régler et appliquer un fond
    awall set fonds/planete.html  # changer de fond
    awall pause                   # figer, puis awall resume
    awall fonds/meduse.html       # voir un fond dans une fenêtre

L'animation s'arrête seule quand des fenêtres couvrent le bureau, et sur batterie (réglable).

## Développer

    cargo build --release && cargo test
    python3 mesure.py fonds/meduse.html   # compare avec un navigateur, 50 s

- `editeur/index.html` : page de configuration
- `src/` : moteur, commandes et serveur local
- `assets/` : shaders, identiques à ceux de l'éditeur (vérifié par `cargo test`)
- `extension/` : intégration à GNOME Shell

La police DejaVu Sans Mono Bold est intégrée au binaire (licence libre DejaVu / Bitstream Vera).
