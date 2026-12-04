# Local Translate

Local Translate is an offline Linux translation and English dictionary project. The desktop foundation provides a Wayland window, Translator and Dictionary tabs, and searchable language controls. The Dictionary tab reads Open English WordNet 2025 offline. The Translator tab runs the local Hy-MT2 model on demand.

Translator opens with Dutch → English selected and accepts up to 20,000 UTF-8 bytes per request. The model starts loading in the background when you type or paste source text and stays loaded for later requests. Translation starts when you choose Translate. Long passages are split at nearby paragraph, sentence, or word boundaries where possible and translated in order.

Select **Stop** or press **Esc** during a translation to keep the output shown so far and return to the editor. Identical sections in a long request are translated once. Repeating the last completed translation with the same text and language pair reuses its result from memory until the app closes or another translation completes.

The hardware probe runs the real Tencent Hy-MT2-1.8B model through OpenVINO. CPU inference passed in the installed feasibility Flatpak. Intel GPU inference remains pending on compatible hardware.

From the repository root, prepare WordNet and start the app in a Wayland session with hardware Vulkan. Set up the model and OpenVINO first if you want to translate text.

~~~sh
tools/prepare-wordnet.sh
cargo run --locked
~~~

Pass an existing copy of the official WNDB ZIP to the script to prepare the files without network access. The app reads the extracted files directly and performs lookups offline. Run the representative dataset check with `cargo test --locked published_wordnet_lookup -- --ignored` after preparing the files.

- [Original specification](docs/implementation-specification.md)
- [Implementation status](docs/implementation-status.md)
- [Dictionary format](docs/dictionary-format.md)
- [Prepare the desktop model and Flatpak](flatpak/README.md)
- [Build and run the hardware probe](feasibility/README.md)
- [Dependency report](docs/dependencies.md)
- [Model provenance](docs/model-provenance.md)
- [Measured results](docs/benchmarks.md)
- [Security scope](SECURITY.md) and [third-party notices](THIRD_PARTY_NOTICES.md)
