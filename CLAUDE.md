# awall : fonds d'écran ASCII animés

But : un fond d'écran animé en ASCII, joli et beaucoup plus léger qu'une vidéo ou un navigateur.
Répondre en français. Code simple, peu de dépendances.

## Machine cible
Ubuntu, GNOME Shell 50.1, Wayland, GPU Intel Lunar Lake (pilote xe), écran 32:9.

## État
- `editeur/index.html` : page de configuration, image ou ASCII collé -> grille animée. Servie par `awall config`, elle enregistre les fonds et les applique au bureau. Ouverte seule, elle exporte un `.html` autonome.
  Une version plus ancienne est en ligne : https://claude.ai/artifact/5v1zgHAt6MWGJqn7Li72UK (`window.claude` n'existe que là-bas).
- `src/` : moteur Rust (winit, glutin, glow). `view.rs` fenêtre et cadence, `gfx.rs` rendu, `control.rs` socket et fond courant, `config.rs` serveur local, `wall.rs` lecture du JSON `const D={...}`.
- `assets/cell.frag` puis `assets/wall.frag` : animation par caractère dans une petite texture, puis dessin de l'écran. Copies exactes de `CELL` et `DRAW` dans l'éditeur (`cargo test` le vérifie). Toute modification se fait des deux côtés.
- `extension/` : extension GNOME 50. Lance `awall desktop`, met sa fenêtre en type bureau, en pose une copie dans la vue d'ensemble et sur les autres écrans, fige l'animation si le bureau est couvert ou sur batterie.
- `mesure.py` : compare repos / awall / navigateur.

Fichiers de l'utilisateur : fonds dans `~/.local/share/awall/fonds`, fond courant dans `~/.local/state/awall/courant`, socket `$XDG_RUNTIME_DIR/awall.sock`.

Format : grille RGBA `cols x rows`, rgb = couleur, a = rang du caractère dans `chars` (trié par densité d'encre).
`fixe` = ASCII collé : les lettres ne changent pas, seules les couleurs s'animent.

## Mesures
Session GNOME isolée sans écran, 5120 x 1440, 15 images/s, 23/12/2026. À refaire dans la vraie session.
|                                   | awall GPU | gnome-shell GPU | gnome-shell CPU |
|-----------------------------------|-----------|-----------------|-----------------|
| fond éteint                       | -         | 0,0             | 0,4             |
| fond allumé                       | 2,3       | 2,8             | 1,9             |
| avec blur-my-shell et ubuntu-dock | 2,3       | 13,6            | 4,2             |

awall : CPU 0,5 à 0,7 %, RAM PSS 31 Mo, GPU 0 quand le bureau est couvert.
Le surcoût vient du flou du dock par blur-my-shell, recalculé à chaque image. Chacune des deux extensions sans l'autre reste à 2,8 %.
Ancienne mesure face à Chrome, vraie session, avant le rendu en deux passes : CPU 0,7 contre 14,6 %, RAM 61 contre 503 Mo, GPU 8,4 contre 12,0 %.

## Extension
Code original : `~/gnome-ext-hanabi` est sous GPL-3.0, ne rien en copier.

Sécurité : l'extension tourne dans le processus de GNOME Shell, une erreur peut casser la session.
- Tester d'abord dans une session isolée : `dbus-run-session gnome-shell --headless --virtual-monitor 5120x1440 --wayland-display wl-iso`, avec des `XDG_*` à part. `--devkit` demande `mutter-devkit`, absent ici.
- Demander avant d'installer ou d'activer l'extension dans la vraie session.
- Secours depuis une console (Ctrl+Alt+F3) : `gnome-extensions disable <uuid>`.

## Ensuite
- `layer-shell` pour Hyprland, Sway et KDE.
- Perte du contexte GL : le moteur s'arrête et l'extension le relance. Pas encore vérifié avec une vraie mise en veille.

## Commandes
    cargo build --release && cargo test
    ./installer.sh                                            # moteur et extension, sans activer
    awall config
    ./target/release/awall fonds/meduse.html --fullscreen     # Échap pour quitter
    ./target/release/awall fonds/cote.html --duration 3 --capture /tmp/x.ppm
    python3 mesure.py fonds/meduse.html                       # 50 s, ne rien toucher
