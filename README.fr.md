# dictee

Meta+M, je parle, je me tais : le texte est collé. La voix est reconnue sur mon PC. [English version](README.md)

<p align="center"><img src="docs/exemple.png" width="640" alt="Illustration d'une dictée (exemple dessiné, pas une capture)"></p>

- Si je commence par une couleur (« Violet, relance le test »), le texte va dans la fenêtre Claude Code violette, **sans Entrée**. Il faut pour cela mon outil `ecran-noir`, qui n'est pas publié : sans lui, le texte va dans le presse-papiers.
- 1,6 s de silence termine. Meta+M une deuxième fois termine tout de suite, ou renonce si je n'ai rien dit.
- Whisper large-v3-turbo (574 Mo) tourne sur la carte graphique, par whisper.cpp et Vulkan. Aucun service, rien ne reste en mémoire.
- Le micro d'un casque Bluetooth n'est jamais ouvert : la musique reste en bonne qualité.

## Installer

**Télécharger :** [dernière version](https://github.com/glime32/dictee/releases/latest), déjà compilé pour Linux x86-64.

```sh
git clone https://github.com/glime32/dictee
cd dictee
sh tools/installer.sh              # --retirer pour l'enlever
```

Il faut KDE Plasma sous Wayland, PipeWire, Rust, cmake, Ninja, un compilateur C++, les en-têtes Vulkan et SPIR-V, et `glslc`. La première installation télécharge le modèle.
