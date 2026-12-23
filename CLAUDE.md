# awall : fonds d'écran ASCII animés

But : un fond d'écran animé en ASCII, joli et beaucoup plus léger qu'une vidéo ou un navigateur.
Répondre en français. Code simple, peu de dépendances.

## Machine cible
Ubuntu, GNOME Shell 50.1, Wayland, GPU Intel Lunar Lake (pilote xe), écran 32:9.

## État
- `editeur/index.html` : page web, image ou ASCII collé -> grille animée, exporte un `.html` autonome.
  Aussi en ligne : https://claude.ai/artifact/5v1zgHAt6MWGJqn7Li72UK (`window.claude` n'existe que là-bas ; en local le bouton de téléchargement reste caché).
- `src/` : moteur Rust (winit, glutin, glow). Lit le JSON `const D={...}` du `.html` exporté. Fenêtre ou `--fullscreen`.
- `assets/wall.frag` : le shader, copie exacte de `FS` dans l'éditeur (`cargo test` le vérifie). Toute modification se fait des deux côtés.
- `mesure.py` : compare repos / awall / navigateur.

Format : grille RGBA `cols x rows`, rgb = couleur, a = rang du caractère dans `chars` (trié par densité d'encre).
`fixe` = ASCII collé : les lettres ne changent pas, seules les couleurs s'animent.

## Mesures de référence (23/12/2026, meduse.html, plein écran, 15 images/s)
|                      | repos | awall | Chrome |
|----------------------|-------|-------|--------|
| CPU, % d'un coeur    | -     | 0,7   | 14,6   |
| CPU gnome-shell, %   | 7,3   | 3,2   | 6,5    |
| RAM PSS, Mo          | -     | 61    | 503    |
| GPU, %               | -     | 8,4   | 12,0   |
| Mémoire GPU, Mo      | -     | 66    | 223    |

Le CPU de gnome-shell est mesuré en plein écran, cas favorable : à refaire en vrai fond d'écran.

## Étape 2 : extension GNOME 50
Mutter ne gère pas `layer-shell`. Il faut une extension GNOME Shell (JS) qui lance `awall` et garde sa fenêtre derrière tout.

1. Regarder `~/gnome-ext-hanabi` (même problème, résolu pour la vidéo) et vérifier s'il marche sur GNOME 50.
   Il est sous GPL-3.0 : s'en inspirer est libre, en copier du code impose la GPL à l'extension.
2. Fenêtre derrière les autres et les icônes, absente du dock, d'Alt+Tab et de la vue d'ensemble, sur chaque écran.
3. Pause quand le fond est recouvert ou sur batterie. Commandes `awall set|pause|resume` (socket Unix).
4. Relance si le moteur plante, sans boucle infinie. Bouton marche/arrêt.
5. Refaire les mesures, surtout gnome-shell.

Sécurité : l'extension tourne dans le processus de GNOME Shell, une erreur peut casser la session.
- Tester d'abord dans une session imbriquée (`dbus-run-session gnome-shell --devkit --wayland`, à vérifier sur la 50), jamais directement dans la session de travail.
- Demander avant d'installer ou d'activer l'extension dans la vraie session.
- Secours depuis une console (Ctrl+Alt+F3) : `gnome-extensions disable <uuid>`.

## Ensuite
- GPU : calculer l'animation par caractère (22 400) dans une petite texture, puis dessiner, au lieu de tout calculer par pixel.
- `layer-shell` pour Hyprland, Sway et KDE.
- Perte du contexte GL (mise en veille) : non gérée.

## Commandes
    cargo build --release && cargo test
    ./target/release/awall fonds/meduse.html --fullscreen     # Échap pour quitter
    ./target/release/awall fonds/cote.html --duration 3 --capture /tmp/x.ppm
    python3 mesure.py fonds/meduse.html                       # 50 s, ne rien toucher
