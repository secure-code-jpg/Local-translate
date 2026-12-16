# plain translate

plain translate is an offline Linux translation and English dictionary project. The desktop foundation provides a Wayland window, Translator and Dictionary tabs, and searchable language controls. The Dictionary tab reads Open English WordNet 2025 offline. The Translator tab uses Firefox translation models on the CPU.

Translator opens with Dutch → English selected and accepts up to 20,000 UTF-8 bytes per request. The first time you type or paste source text, the app starts loading the selected models in the background. Translation starts when you choose Translate. Long passages are split at nearby paragraph, sentence, or word boundaries where possible and translated in order.

You can keep editing while a translation runs. Changing the source text or language pair cancels the old request and clears its output. Select **Stop** or press **Esc** to keep the partial output instead. The app keeps four recent translations in memory. When you edit a long passage, it can reuse translations for identical sections with the same language pair.

The app supports 31 languages. It uses a direct model for English in either direction and translates other pairs through English. Progress appears as sections finish. The worker keeps at most two models loaded. For example, after Dutch → German, it can also translate Dutch → English and English → German without starting a new worker. After 60 seconds without a request, the app releases the model helper. Recent results stay available. The next uncached translation reloads the required models.

## Build on x86-64 Linux

Use Rust 1.96 or newer. The desktop uses egui with a CPU rasterizer and Wayland shared-memory presentation. It needs no Vulkan, OpenGL or DRI access. Translation runs offline in a local Bergamot WebAssembly worker hosted by a bundled Node.js executable. Preparing all 60 directions requires approximately 2.2 GiB of disk space plus the Rust build and WordNet.

~~~sh
tools/prepare-wordnet.sh
tools/prepare-firefox.sh
cargo test --locked --release -- --include-ignored --skip translation::benchmark::baseline --test-threads=1
cargo run --locked -- --benchmark cpu
cargo run --locked
~~~

The preparation scripts fetch and verify pinned resources. After updating a source checkout, rerun `tools/prepare-firefox.sh` to refresh the helper for the current socket protocol and resume any missing model files.

- [Release and Flatpak measurements](docs/performance.md)
- [UI responsiveness and idle measurements](docs/ui-responsiveness.md)
- [Model memory and stress testing](docs/model-memory.md)
- [Translation performance and benchmarks](docs/translation-execution.md)
- [Build the Flatpak](flatpak/README.md)
- [Firefox model files and SHA-256 hashes](tools/firefox-models.lock)
- [Dictionary format](docs/dictionary-format.md)
- [Dictionary performance and correctness](docs/dictionary-performance.md)
- [Security scope](SECURITY.md) and [third-party notices](THIRD_PARTY_NOTICES.md)

The feasibility directory and original implementation reports document the previous Hy-MT2 prototype.
