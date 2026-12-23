# awall

Moteur natif (Rust, OpenGL ES 2) pour les fonds ASCII animés exportés par la page web.
Étape 1 : une simple fenêtre, pour mesurer la consommation. Pas encore de fond de bureau.

    ./awall fonds/meduse.html                 # fenêtre
    ./awall fonds/planete.html --fullscreen   # Échap pour quitter
    python3 mesure.py fonds/meduse.html       # compare avec un navigateur, 50 s

Tout fichier `.html` téléchargé depuis la page fonctionne aussi.

Recompiler : `cargo build --release` (le binaire arrive dans `target/release/awall`).
Tests : `cargo test`.

- `src/wall.rs` : lecture du fichier exporté
- `src/gfx.rs` : textures, atlas de caractères, dessin
- `src/main.rs` : fenêtre et cadence
- `assets/wall.frag` : le shader, identique à celui de la page

La police DejaVu Sans Mono Bold est intégrée au binaire (licence libre DejaVu / Bitstream Vera).
