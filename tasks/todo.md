# Objectif : un vrai fond d'écran ASCII sur le bureau, propre et léger

## 0. Remise d'aplomb
- [x] Supprimer la copie périmée `./awall`, `mesure.py` mesure toujours `target/release/awall`
- [x] `README.md` juste après un clone
- [x] Test qui échoue si le shader diverge entre l'éditeur et le moteur
- [x] Retirer X11 et la mesure NVIDIA, inutiles sur la machine cible

## 1. GPU
- [x] Mesurer l'état actuel en 5120 x 1440
- [x] Animation par caractère (22 400) dans une petite texture, puis dessin de l'écran
- [x] Même changement dans l'éditeur, comparer les captures à temps fixe
- [x] Mesurer à nouveau, garder seulement si c'est mieux

## 2. Moteur pilotable
- [x] Socket Unix : `awall set <fond>`, `pause`, `resume`
- [x] Mémoriser le dernier fond choisi
- [x] Recréer le contexte GL s'il est perdu (mise en veille)

## 3. Front de configuration
- [x] `awall config` : sert l'éditeur sur 127.0.0.1 (jeton, contrôle de Host et Origin) et l'ouvre
- [x] Bouton « Appliquer au bureau », effet immédiat sur le fond
- [x] Bibliothèque : enregistrer, reprendre, supprimer un fond
- [x] Téléchargement qui marche aussi en local
- [x] Format par défaut : celui de l'écran (32:9 ici)
- [x] Aperçu et réglages visibles ensemble, sans défiler

## 4. Extension GNOME 50
- [x] Code original, hanabi sert seulement de référence (GPL-3.0)
- [x] Lancer `awall`, le garder derrière tout, hors dock, Alt+Tab et vue d'ensemble, sur chaque écran
- [x] Pause si recouvert ou sur batterie, bouton marche/arrêt
- [x] Relance après plantage, avec une limite
- [x] Tests en session isolée : `gnome-shell --headless --virtual-monitor`

## 5. Vraie session
- [ ] Installer et activer l'extension, après accord
- [ ] Vérifier avec ding, ubuntu-dock, blur-my-shell, tilingshell
- [ ] Vérifier la veille, le verrouillage et la batterie
- [ ] Refaire les mesures, surtout gnome-shell, et mettre à jour CLAUDE.md
- [ ] Régler le flou du dock dans blur-my-shell (environ 11 points de GPU)
- [ ] Vérifier que les icônes du bureau (ding) restent au-dessus du fond : ding ne démarre pas en session isolée

## Bilan des étapes 1 à 4
- GPU du moteur divisé par 2,7 à fond égal (3,4 à 1,2 %), image quasi identique.
- Testé en session isolée : un et deux écrans, vue d'ensemble, fenêtre maximisée, batterie simulée, plantages répétés, arrêt et désactivation.
- Perte du contexte GL : traitée par arrêt puis relance, non provoquée en test.

## Application native (remplace la page web)
- [x] Fenêtre egui dans le binaire `awall`, aperçu par le vrai moteur
- [x] Conversion image et ASCII en Rust, fichiers `.awall`, lecture des anciens `.html`
- [x] Test par clics en session isolée : ouvrir, régler, coller, appliquer
- [x] Look validé par l'utilisateur
- [x] Mode OLED, logo
- [ ] Vérifier en vraie session : sélecteur de fichier, corbeille
- [x] `awall install` : détection du système, lanceur, icône, extension embarquée
- [x] Page web supprimée
- [ ] Portage macOS, à tester sur un Mac
- [ ] Coût de blur-my-shell avec le fond animé
