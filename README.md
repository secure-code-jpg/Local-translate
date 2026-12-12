# plain translate

plain translate is an offline Linux translation and English dictionary project. The desktop foundation provides a Wayland window, Translator and Dictionary tabs, and searchable language controls. The Dictionary tab reads Open English WordNet 2025 offline. The Translator tab uses Firefox translation models on the CPU.

Translator opens with Dutch → English selected and accepts up to 20,000 UTF-8 bytes per request. The selected models start loading in the background when you type or paste source text and stay loaded for the current language pair. Translation starts when you choose Translate. Long passages are split at nearby paragraph, sentence, or word boundaries where possible and translated in order.

Select **Stop** or press **Esc** during a translation to keep the output shown so far and return to the editor. The app keeps four recent translations in memory. When you edit a long passage, it can reuse translations for identical sections with the same language pair.

The app supports 31 languages. It uses a direct model for English in either direction and translates other pairs through English. Progress appears as sections finish.

## Build on x86-64 Linux

Use Rust 1.96 or newer. The desktop uses Wayland and Vulkan for rendering. Translation runs offline in a local Bergamot WebAssembly worker hosted by a bundled Node.js executable. Preparing all 60 directions requires approximately 2.2 GiB of disk space plus the Rust build and WordNet.

~~~sh
tools/prepare-wordnet.sh
tools/prepare-firefox.sh
cargo test --locked -- --include-ignored
cargo run --locked -- --benchmark cpu
cargo run --locked
~~~

The preparation scripts fetch and verify pinned resources. Rerun the Firefox script after updates to refresh the helper and resume any missing model files.

- [Build the Flatpak](flatpak/README.md)
- [Firefox model files and SHA-256 hashes](tools/firefox-models.lock)
- [Dictionary format](docs/dictionary-format.md)
- [Security scope](SECURITY.md) and [third-party notices](THIRD_PARTY_NOTICES.md)

The feasibility directory and original implementation reports document the previous Hy-MT2 prototype.
