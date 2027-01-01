# plain translate

plain translate is an offline Linux translation and English dictionary project. The desktop foundation provides a Wayland window, Translator and Dictionary tabs, and searchable language controls. The Dictionary tab reads Open English WordNet 2026 offline. The Translator tab uses Firefox translation models on the CPU.

## Flatpak

Download `Plain-Translate-x86_64.flatpak` and `Plain-Translate-x86_64.flatpak.sha256` from the [latest release](https://github.com/secure-code-jpg/Local-translate/releases/latest). Save them together and run `sha256sum -c Plain-Translate-x86_64.flatpak.sha256` before installation.

On Mondays, [Weekly Flatpak](.github/workflows/weekly.yml) publishes the verified `main` build and its SHA-256 checksum if the build is new. Tuesday is a retry. Cleanup runs even without a new build and removes published releases older than two calendar months, keeping the latest release and every Git tag.

For a development build, open [Build Flatpak](https://github.com/secure-code-jpg/Local-translate/actions/workflows/flatpak.yml) and select **Run workflow**. Leave **release_tag** blank. Extract the single `Plain-Translate-x86_64.flatpak` file from the resulting ZIP within one day. Maintainers can publish both release downloads by running the workflow on `main` with a new version tag such as `v2.0`.

## Translator

Translator opens with Dutch → English selected. Choose **Detect language** in the source menu for offline detection when you translate. The app shows the detected language above the menu. Choose the language manually for Malay, Uyghur or uncertain results. Short or mixed-language passages can be misidentified.

Type, paste or **Open…** a UTF-8 text file, then choose **Translate**. **Paste & translate** replaces the whole source with clipboard text and starts translation immediately. **Export…** saves a finished translation as plain text.

The counter shows characters, words and bytes left in the 20,000-byte input limit. Some characters occupy several bytes. Use **A−**, **A** and **A+** to resize or reset text in both panels. **Sync scroll** links their relative positions, even when the translation is a different length.

You can keep editing while a translation runs. Changing the source text or language pair cancels the old request and clears its output. Select **Stop** or press **Esc** to keep partial output for copying. **Swap** only exchanges the texts after a completed translation. If you stop and then swap languages, your original source stays in place.

The app keeps up to four recent translations in memory and reuses identical sections for the same language pair. **Clear cache** discards those results and sections while keeping the visible text and loaded models.

The app supports 31 languages. It uses a direct model for English in either direction and translates other pairs through English. With a manual source language, the first edit starts loading the models in the background. Long passages are split at nearby paragraph, sentence or word boundaries where possible. The worker keeps at most two models loaded and releases them after 60 seconds of inactivity. Recent results stay available.

## Dictionary

Type an English word or phrase to see matching entries. Click a synonym, antonym or suggestion to open it. If there is no match or prefix suggestion, WordNet checks for a single missing, extra, changed or transposed letter in words of 3–24 English letters. **Back** and **Forward** revisit up to 32 lookups in the current session.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Open Translator / Dictionary |
| `Ctrl+Enter` / `Esc` | Translate / Stop |
| `Ctrl+Shift+V` | Replace source with clipboard text and translate |
| `Ctrl+Shift+C` | Copy the translation |
| `Ctrl+S` | Swap languages |
| `Ctrl+L` | Clear and focus the source |
| `Ctrl+O` / `Ctrl+Shift+S` | Open a text file / Export the translation |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Increase / decrease / reset text size |
| `Alt+Left` / `Alt+Right` | Back / Forward in Dictionary |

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
