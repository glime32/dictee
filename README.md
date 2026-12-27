# dictee

Press Meta+M, speak, stop talking: the text is pasted. Speech is recognised on your own machine. [Version française](README.fr.md)

<p align="center"><img src="docs/exemple.png" width="640" alt="Illustration of a dictation (drawn example, not a screenshot)"></p>

- Start with a window colour ("Violet, run the test again", in French) and the text goes to that Claude Code window, **without Enter**. This needs my `ecran-noir` window tool, which is not published: without it the text goes to the clipboard.
- 1.6 s of silence ends the recording. Meta+M again ends it at once, or cancels if you said nothing.
- Whisper large-v3-turbo (574 MB) runs on the graphics card through whisper.cpp and Vulkan. No service, nothing stays in memory.
- A Bluetooth headset microphone is never opened, so its music stays in high quality.

It listens for **French**. The interface is in French.

## Install

**Download:** [latest release](https://github.com/glime32/dictee/releases/latest), built for Linux x86-64.

```sh
git clone https://github.com/glime32/dictee
cd dictee
sh tools/installer.sh              # --retirer to remove it
```

You need KDE Plasma on Wayland, PipeWire, Rust, cmake, Ninja, a C++ compiler, the Vulkan headers, SPIR-V headers and `glslc`. The first install downloads the model.
