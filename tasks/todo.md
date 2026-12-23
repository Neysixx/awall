# Objectif : un vrai fond d'écran ASCII sur le bureau, propre et léger

## 0. Remise d'aplomb
- [x] Supprimer la copie périmée `./awall`, `mesure.py` mesure toujours `target/release/awall`
- [x] `README.md` juste après un clone
- [x] Test qui échoue si le shader diverge entre l'éditeur et le moteur
- [x] Retirer X11 et la mesure NVIDIA, inutiles sur la machine cible

## 1. GPU
- [ ] Mesurer l'état actuel en 5120 x 1440
- [ ] Animation par caractère (22 400) dans une petite texture, puis dessin de l'écran
- [ ] Même changement dans l'éditeur, comparer les captures à temps fixe
- [ ] Mesurer à nouveau, garder seulement si c'est mieux

## 2. Moteur pilotable
- [ ] Socket Unix : `awall set <fond>`, `pause`, `resume`
- [ ] Mémoriser le dernier fond choisi
- [ ] Recréer le contexte GL s'il est perdu (mise en veille)

## 3. Front de configuration
- [ ] `awall config` : sert l'éditeur sur 127.0.0.1 (jeton, contrôle de Host et Origin) et l'ouvre
- [ ] Bouton « Appliquer au bureau », effet immédiat sur le fond
- [ ] Bibliothèque : enregistrer, reprendre, supprimer un fond
- [ ] Téléchargement qui marche aussi en local
- [ ] Format par défaut : celui de l'écran (32:9 ici)
- [ ] Aperçu et réglages visibles ensemble, sans défiler

## 4. Extension GNOME 50
- [ ] Code original, hanabi sert seulement de référence (GPL-3.0)
- [ ] Lancer `awall`, le garder derrière tout, hors dock, Alt+Tab et vue d'ensemble, sur chaque écran
- [ ] Pause si recouvert ou sur batterie, bouton marche/arrêt
- [ ] Relance après plantage, avec une limite
- [ ] Tests en session isolée : `gnome-shell --headless --virtual-monitor`

## 5. Vraie session
- [ ] Installer et activer l'extension, après accord
- [ ] Vérifier avec ding, ubuntu-dock, blur-my-shell, tilingshell
- [ ] Vérifier la veille, le verrouillage et la batterie
- [ ] Refaire les mesures, surtout gnome-shell, et mettre à jour CLAUDE.md
