# awall

Fonds d'écran ASCII animés. Moteur natif en Rust (OpenGL ES 2), bien plus léger qu'une vidéo ou un navigateur.

Pour l'instant : fenêtre ou plein écran. L'intégration au bureau GNOME est la prochaine étape.

    cargo build --release
    ./target/release/awall fonds/meduse.html                 # fenêtre
    ./target/release/awall fonds/planete.html --fullscreen   # Échap pour quitter
    cargo test
    python3 mesure.py fonds/meduse.html                      # compare avec un navigateur, 50 s

Pour créer un fond : ouvrir `editeur/index.html` dans un navigateur, puis exporter le `.html`.

- `editeur/index.html` : création et réglage des fonds
- `src/wall.rs` : lecture du fichier exporté
- `src/gfx.rs` : textures, atlas de caractères, dessin
- `src/main.rs` : fenêtre et cadence
- `assets/wall.frag` : le shader, identique à celui de l'éditeur (vérifié par `cargo test`)

La police DejaVu Sans Mono Bold est intégrée au binaire (licence libre DejaVu / Bitstream Vera).
