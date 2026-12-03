# Local Translator — Implementation Specification v1.0

## 1. Your assignment

Act as a senior Rust software engineer. Design, implement, test and package a production-quality, completely offline Linux translation and English dictionary application.

Prioritize security, simplicity, performance, maintainability and minimal dependencies.

Do not introduce functionality, dependencies or permissions outside this specification without approval.

Do not merely produce a prototype or simulated implementation. All production functionality must work with actual local models and datasets.

## 2. Non-negotiable requirements

- Rust application code.
- Linux exclusively.
- Wayland exclusively.
- Flatpak distribution.
- GPU-accelerated interface using Vulkan.
- GPU-accelerated translation using OpenVINO GenAI.
- CPU inference fallback.
- Absolutely no NPU integration.
- Completely offline application runtime.
- No telemetry, analytics, accounts or tracking.
- No external APIs.
- No background services.
- No local HTTP servers.
- No translation history.
- No chatbot interface.
- No Electron, WebView, GTK or Qt.
- No Python runtime.
- Minimal direct and transitive dependencies.
- Prefer the Rust standard library wherever reasonable.

OpenVINO and its required native C/C++ runtime libraries constitute the explicitly approved exception to the Rust-only requirement.

## 3. Approved technology stack

| Component               | Technology                |
| ----------------------- | ------------------------- |
| Application             | Rust stable               |
| Interface               | egui                      |
| Application framework   | eframe                    |
| Rendering               | wgpu                      |
| Rendering backend       | Vulkan                    |
| Window management       | winit, transitive         |
| Inference               | OpenVINO GenAI            |
| Rust inference bindings | openvino-genai            |
| Translation model       | Tencent Hy-MT2-1.8B       |
| Dictionary              | Open English WordNet 2025 |
| Dictionary engine       | Rust standard library     |
| Storage                 | Read-only indexed binary  |
| Concurrency             | Rust standard library     |
| Distribution            | Flatpak                   |
| Base runtime            | org.freedesktop.Platform  |

Official repositories:

- [https://github.com/emilk/egui](https://github.com/emilk/egui)
- [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu)
- [https://github.com/rust-windowing/winit](https://github.com/rust-windowing/winit)
- [https://github.com/intel/openvino-rs](https://github.com/intel/openvino-rs)
- [https://github.com/openvinotoolkit/openvino](https://github.com/openvinotoolkit/openvino)
- [https://github.com/openvinotoolkit/openvino.genai](https://github.com/openvinotoolkit/openvino.genai)
- [https://github.com/intel/compute-runtime](https://github.com/intel/compute-runtime)
- [https://huggingface.co/tencent/Hy-MT2-1.8B](https://huggingface.co/tencent/Hy-MT2-1.8B)
- [https://github.com/globalwordnet/english-wordnet](https://github.com/globalwordnet/english-wordnet)

## 4. Dependency policy

### Approved direct dependencies

- eframe
- egui, preferably accessed through eframe's re-export
- wgpu
- openvino-genai

winit should remain transitive unless direct access becomes necessary.

Additional official OpenVINO Rust crates may be used where required by the approved inference integration.

Disable default features wherever possible.

Enable only these eframe features:

- wayland
- wgpu_no_default_features
- default_fonts
- clipboard
- accesskit
- system_fonts

Enable the required Vulkan and native support features in wgpu. Use a single compatible wgpu version.

Disable:

- X11
- OpenGL rendering
- WebGL
- WebGPU browser integration
- Browser links
- Built-in persistence
- Inspection servers
- Unnecessary image codecs
- Unnecessary platform backends

Verify actual feature availability against the pinned releases. Do not copy outdated Cargo configurations.

### Dependencies requiring separate approval

- serde
- serde_json
- sha2
- unicode-normalization
- Text-shaping libraries
- Additional font packages
- Any other unlisted direct dependency

Use existing build and packaging integrity mechanisms before introducing cryptographic dependencies solely for file verification.

### Do not introduce

- Tokio
- Reqwest
- Burn
- Candle
- llama.cpp
- Ollama
- SQLite
- redb
- Standalone tokenizer frameworks
- HTTP frameworks
- General-purpose application frameworks

Commit Cargo.lock. Audit all enabled transitive dependencies and explain any unexpected native libraries.

## 5. Application interface

Create a restrained, professional desktop interface.

Use egui exclusively.

The interface must have two modes, selectable from a simple navigation bar at the top:

**Translator | Dictionary**

Do not add a sidebar, dashboard, onboarding wizard, chatbot interface or promotional content.

### Translator mode

Layout:

```
Translator                 Dictionary
-----------------------------------------
[English       v]  [⇄]  [German       v]

┌─────────────────┬─────────────────────┐
│                 │                     │
│ Source text     │ Translated text     │
│                 │                     │
│                 │                     │
│                 │                     │
├─────────────────┼─────────────────────┤
│ Clear     Paste │                Copy │
└─────────────────┴─────────────────────┘

GPU · Ready                 [Translate]
```

Requirements:

- Two equally sized text panels.
- Editable multiline source panel.
- Selectable, read-only translation panel.
- Searchable source and target language selectors.
- Language and text swap button.
- Clear, paste and copy controls.
- Translate button.
- Ctrl+Enter translation shortcut.
- Cancel button during active translation.
- Progressive translation output where supported.
- Small status indicator showing actual GPU or CPU usage.
- Responsive layout when resizing the window.
- Proper keyboard navigation.
- Accessible labels for controls.
- Light and dark appearance following system preference where available.

Do not translate automatically while the user is typing.

Do not display model prompts, token streams containing internal control tokens, reasoning, conversation history or assistant messages.

Keep interface rendering responsive while loading or executing the model.

### Dictionary mode

Layout:

```
Translator                 Dictionary
-----------------------------------------
[ Search English word                  ]

resilient

Adjective

1. Definition
2. Definition

Synonyms
...

Antonyms
...

Examples
...
```

Requirements:

- One English word or lexical phrase search field.
- Immediate lookup while typing.
- Prefix suggestions.
- Case-insensitive English lookup.
- Supported inflection lookup.
- Definitions grouped by part of speech.
- Multiple meanings.
- Synonyms.
- Antonyms where available.
- Usage examples where available.
- Selectable and copyable text.
- Clear empty and no-result states.

Only show information present in WordNet. Never generate definitions using the translation model.

Dictionary functionality must remain available when the model is missing, unavailable or unloaded.

## 6. Translation engine

Use Tencent Hy-MT2-1.8B.

Model source:

[https://huggingface.co/tencent/Hy-MT2-1.8B](https://huggingface.co/tencent/Hy-MT2-1.8B)

Requirements:

- OpenVINO IR model format.
- INT4 weight quantization as the initial candidate.
- Evaluate INT8 only if INT4 translation quality is insufficient.
- Ship exactly one production model variant.
- Pin the original model revision.
- Document conversion provenance.
- Verify model and tokenizer compatibility.
- Preserve upstream model licensing and attribution.
- Do not execute arbitrary model-provided code.
- No remote model loading.

Use an OpenVINO release with confirmed Hy-MT2 support, starting with version 2026.4 or a compatible later stable release.

Use official safe Rust GenAI bindings.

Use the documented LlmPipeline interface rather than implementing a custom inference engine.

Select the GPU explicitly.

Do not use automatic device selection that could select an NPU.

Fallback to CPU when GPU initialization fails. Report the fallback clearly without requiring the user to modify drivers or permissions.

Do not silently retry indefinitely.

### Translation behavior

- Independent inference request for each translation.
- No persistent chat session.
- No conversational context.
- No tools or function calling.
- No external instructions from the user beyond the text being translated.
- Explicit source and target languages.
- Deterministic decoding configuration where practical.
- Bounded generation length.
- Preserve numbers, punctuation, paragraphs and formatting where possible.

Use the official model instruction and tokenizer templates. Verify whether OpenVINO applies chat templates automatically. Do not apply a template twice.

Treat all submitted text as untrusted translation content.

Test sentences containing embedded instructions, such as requests to ignore the translation task. The expected behavior remains translation, not instruction execution.

Never claim that prompt design guarantees correct model behavior.

### Resource management

- Do not load the model during application startup.
- Initialize the model on the first translation request.
- Execute inference on a dedicated worker thread.
- Construct and own the inference pipeline inside that thread.
- Use bounded communication channels.
- Permit only one active inference request.
- Implement cooperative cancellation using the supported streaming API.
- Discard stale results using request identifiers.
- Clear temporary inference state between requests.
- Release model resources when appropriate.
- Release all resources on application exit.

The interface must remain responsive during model initialization, inference and cancellation.

## 7. Supported languages

Include all 38 language entries listed by the official Hy-MT2 model card.

| Language              | Identifier |
| --------------------- | ---------- |
| Arabic                | ar         |
| Bengali               | bn         |
| Burmese               | my         |
| Cantonese             | yue        |
| Chinese (Simplified)  | zh         |
| Chinese (Traditional) | zh-Hant    |
| Czech                 | cs         |
| Dutch                 | nl         |
| English               | en         |
| Filipino              | tl         |
| French                | fr         |
| German                | de         |
| Gujarati              | gu         |
| Hebrew                | he         |
| Hindi                 | hi         |
| Indonesian            | id         |
| Italian               | it         |
| Japanese              | ja         |
| Kazakh                | kk         |
| Khmer                 | km         |
| Korean                | ko         |
| Malay                 | ms         |
| Marathi               | mr         |
| Mongolian             | mn         |
| Persian               | fa         |
| Polish                | pl         |
| Portuguese            | pt         |
| Russian               | ru         |
| Spanish               | es         |
| Tamil                 | ta         |
| Telugu                | te         |
| Thai                  | th         |
| Tibetan               | bo         |
| Turkish               | tr         |
| Ukrainian             | uk         |
| Urdu                  | ur         |
| Uyghur                | ug         |
| Vietnamese            | vi         |

Implement the language list as static Rust data with stable identifiers and model-compatible language names.

The application should support selecting any two different entries.

Do not introduce unsupported languages or automatically switch models.

Automatic language detection is outside the initial scope.

Default language pair: English to German.

### Unicode requirements

Test:

- Latin scripts.
- Cyrillic scripts.
- Chinese, Japanese and Korean.
- Arabic and Hebrew right-to-left text.
-
- Mixed-direction text.
- Indic scripts.
- Thai.
- Khmer.
- Burmese.
- Tibetan.
- Combining characters.
- IME input.
- Selection and cursor navigation.
- Clipboard round trips.

Fonts alone do not provide correct text shaping or bidirectional layout.

If egui cannot correctly handle a supported script, document the specific failure and propose a minimal Rust-native solution for approval.

Do not silently claim complete multilingual support when rendering is broken.

## 8. Dictionary dataset

Use Open English WordNet 2025, standard edition.

Source:

[https://en-word.net/downloads](https://en-word.net/downloads)

Prefer the WNDB source format if it enables reliable parsing using only the Rust standard library.

The original dataset archive may be extracted during the build process using existing packaging tools.

Do not ship the original archive unnecessarily.

Implement a small Rust dictionary-building utility to convert the dataset into a deterministic indexed binary format.

Preserve:

- Lemmas.
- Parts of speech.
- Definitions.
- Synsets.
- Synonym relationships.
- Antonym relationships.
- Available examples.
- Available inflection and exception information.

Preserve upstream licensing, notices and attribution.

### Runtime storage

Use a custom read-only binary index containing:

- Format magic.
- Format version.
- Dataset version.
- Section offsets and lengths.
- Sorted word index.
- Definition records.
- Synset relationships.
- Inflection mappings.
- UTF-8 string storage.

Use explicitly documented byte ordering.

Use checked integer conversions and checked arithmetic.

Validate every relevant offset, record length and section boundary.

Reject malformed data without panicking.

Do not reinterpret arbitrary bytes as Rust structs.

Do not introduce unsafe memory mapping.

Use binary search and prefix range search.

Do not require an embedded database engine.

The builder must produce identical output given identical input data and configuration.

## 9. Hardware acceleration

### Interface

Use wgpu with Vulkan exclusively.

Do not enable OpenGL or software-rendering backends as an undisclosed fallback.

### Translation

Use OpenVINO GenAI with:

1. Intel GPU inference.
2. CPU fallback.

The GPU inference backend uses Intel's OpenCL infrastructure. It is independent of the interface's Vulkan rendering backend.

Required native components may include:

- OpenVINO Runtime.
- OpenVINO GenAI.
- OpenVINO Tokenizers.
- OpenVINO CPU plugin.
- OpenVINO GPU plugin.
- OpenCL ICD loader.
- Intel Graphics Compute Runtime.
- Required native dependencies of these components.

Ship only necessary runtime components.

Do not package the NPU plugin, model server, training frameworks or Python interpreter.

Before proceeding with substantial application development, prove that the selected model works through the Rust bindings on an Intel GPU.

Record the actual device selected.

Compare GPU and CPU inference performance on identical translation samples.

## 10. Flatpak packaging

Use org.freedesktop.Platform and its matching SDK.

Pin a supported runtime version.

The production manifest must use only these explicitly approved finish permissions:

```
finish-args:
  - --socket=wayland
  - --device=dri
```

Do not request:

- \--share=network
- \--socket=x11
- \--socket=fallback-x11
- \--share=ipc
- \--device=all
- \--filesystem=home
- \--filesystem=host
- Unrestricted D-Bus access
- Host command execution

Bundle the translation model and dictionary as read-only application resources.

The installed application must work completely offline.

Use the application's private Flatpak storage only for necessary configuration or model compilation caches.

Do not persist source or translated text.

Investigate the correct Intel OpenCL runtime packaging or extension mechanism.

Do not assume host-installed OpenCL libraries are automatically accessible inside Flatpak.

If GPU access cannot be achieved with the approved permissions, stop and document the blocker. Do not weaken the sandbox.

Provide:

- Flatpak manifest.
- Desktop entry.
- AppStream metadata.
- Original application icon.
- Dependency source declarations.
- Source integrity hashes.
- Build instructions.
- Installation instructions.

## 11. Project structure

```
local-translator/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── SECURITY.md
├── THIRD_PARTY_NOTICES.md
├── src/
│   ├── main.rs
│   ├── app.rs
│   ├── config.rs
│   ├── error.rs
│   ├── ui/
│   │   ├── mod.rs
│   │   ├── translator.rs
│   │   ├── dictionary.rs
│   │   └── theme.rs
│   ├── translator/
│   │   ├── mod.rs
│   │   ├── engine.rs
│   │   ├── worker.rs
│   │   ├── languages.rs
│   │   └── prompt.rs
│   └── dictionary/
│       ├── mod.rs
│       ├── format.rs
│       ├── index.rs
│       └── lookup.rs
├── tools/
│   └── dictionary-builder/
├── assets/
├── flatpak/
├── tests/
└── docs/
    ├── architecture.md
    ├── dependencies.md
    ├── model-provenance.md
    ├── dictionary-format.md
    ├── benchmarks.md
    └── implementation-status.md
```

Do not create empty modules or unnecessary abstraction layers merely to match this structure.

The application name and application license remain pending owner approval.

Use a temporary internal project name during development.

## 12. Security and code quality

Apply secure Rust coding practices.

- Forbid unsafe code in application-owned Rust crates.
- Use safe wrappers for approved native libraries.
- No shell execution from the application.
- No arbitrary executable loading.
- No arbitrary model imports.
- No application networking.
- No logging user-submitted text.
- No logging translated text.
- No persistent history.
- Validate all external data.
- Bound input sizes, generation lengths and allocations.
- Never silently truncate input.
- Handle errors explicitly.
- Avoid unwrap and expect on fallible production paths.
- Avoid unnecessary global mutable state.
- Avoid unnecessary cloning and allocations.
- Use RAII for resource ownership.
- Avoid blocking the interface thread.
- Keep dependencies pinned.
- Record third-party licenses.
- Audit known dependency vulnerabilities.
- Document security limitations.

Do not claim secure memory erasure unless it is actually implemented and verified.

## 13. Implementation milestones

### Phase 0 — Environment and dependency verification

Before implementing the full application:

1. Inspect the existing repository if one exists.
2. Verify Rust toolchain compatibility.
3. Select compatible stable dependency versions.
4. Verify approved eframe feature availability.
5. Verify OpenVINO GenAI Rust API compatibility.
6. Verify model conversion availability.
7. Identify native GPU runtime requirements.
8. Inspect the Cargo dependency graph.
9. Record technical blockers and unapproved dependencies.

Deliver dependency report and pinned version proposal.

### Phase 1 — Hardware feasibility

Implement a minimal Rust inference test.

- Load the actual Hy-MT2 model.
- Translate English to German.
- Translate German to English.
- Verify CPU execution.
- Verify Intel GPU execution.
- Verify generation cancellation support.
- Measure model load time and inference speed.
- Verify execution inside the Flatpak sandbox.

This phase is a mandatory feasibility gate.

Do not substitute another model or backend if it fails.

If GPU hardware is unavailable in the development environment, provide a reproducible hardware test and mark GPU support as unverified.

### Phase 2 — Interface foundation

Implement:

- Native Wayland window.
- Vulkan renderer.
- Translator and Dictionary navigation.
- Source and output panels.
- Language selectors.
- Copy, paste and clear operations.
- Keyboard navigation.
- Responsive layout.
- Light and dark appearance.

A temporary mock inference backend may be used exclusively in tests. It must not be presented as working production translation.

### Phase 3 — Dictionary

Implement:

- Dataset acquisition and integrity verification.
- Standard-library dictionary builder.
- Binary format.
- Runtime validation.
- Exact lookup.
- Prefix suggestions.
- Inflection lookup.
- Definition rendering.
- Synonym and antonym rendering.
- Automated tests using real dataset entries.

### Phase 4 — Translation integration

Implement:

- Lazy model loading.
- Inference worker.
- Language registry.
- Official translation prompts.
- GPU initialization.
- CPU fallback.
- Streaming output.
- Cancellation.
- Request isolation.
- Input and output limits.
- Error states.

Connect the real inference engine to the interface.

### Phase 5 — Multilingual validation

Test every supported language entry.

Perform translations in both directions between English and each other entry.

Test representative direct non-English language pairs.

Test right-to-left and complex-script rendering.

Do not represent smoke tests as proof of professional translation accuracy.

Record failures and limitations.

### Phase 6 — Flatpak distribution

Implement:

- Production manifest.
- Native runtime packaging.
- Model packaging.
- Dictionary packaging.
- Desktop integration.
- License notices.
- Offline execution.
- Sandbox permission verification.

Test the actual installed Flatpak, not merely a development build.

### Phase 7 — Hardening and optimization

Perform:

- Dependency review.
- Security review.
- Malformed dictionary testing.
- Repeated inference testing.
- Cancellation testing.
- Memory usage analysis.
- Idle CPU analysis.
- GPU performance measurements.
- CPU fallback measurements.
- Unicode and clipboard testing.
- Clean shutdown testing.

Fix confirmed defects before introducing optimization complexity.

## 14. Performance goals

These are initial engineering targets, not guaranteed requirements.

| Metric                   | Target                       |
| ------------------------ | ---------------------------- |
| Warm application startup | Under 500 ms                 |
| Dictionary lookup        | Under 10 ms                  |
| Idle CPU utilization     | Near zero                    |
| Idle RAM, model unloaded | Under 100 MB where practical |
| Model files              | Preferably under 1.5 GB      |
| Interface                | Responsive during inference  |
| Runtime network traffic  | Zero                         |

Record hardware, software versions and measurement methodology.

Measure model load time separately from application startup.

Measure translation latency, time to first output, generation throughput, peak RAM and GPU memory where available.

Never invent benchmark results.

## 15. Acceptance criteria

The application is ready for release review only when:

- It builds using the approved dependencies.
- It runs as a native Wayland application.
- X11 support is disabled.
- Interface rendering uses Vulkan.
- Real translation works using Hy-MT2.
- Intel GPU inference is verified on actual hardware.
- CPU fallback works.
- No NPU device is selected.
- The dictionary works independently.
- All 38 language entries are selectable.
- Unicode limitations are documented or resolved.
- Translation can be cancelled safely.
- The interface remains responsive.
- Application shutdown is clean.
- No submitted text persists on disk.
- No runtime network access is required.
- The Flatpak sandbox uses only approved permissions.
- Model and dataset licensing is preserved.
- Dependency and security reviews are complete.
- Automated tests pass.

Run at minimum:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo tree --locked -e features
cargo tree --locked -d
```

Perform offline build verification after acquiring all required sources.

Use additional external auditing tools as development utilities when available, without adding application runtime dependencies.

## 16. Worker operating instructions

Work sequentially through the milestones.

Keep implementation-status.md updated with:

- Completed work.
- Current phase.
- Files changed.
- Dependencies introduced.
- Tests executed.
- Actual test results.
- Known limitations.
- Outstanding blockers.
- Next implementation steps.

If a requirement cannot be satisfied:

1. Identify the exact technical cause.
2. Provide supporting documentation or reproducible evidence.
3. Propose the smallest necessary change.
4. Request approval before violating the specification.

Never silently introduce a new dependency, replace a model, weaken sandbox permissions, enable X11 or add network access.

Do not mark untested functionality as complete.

Do not fabricate hardware test results.

Do not expand the project beyond the two requested operating modes.

Begin with Phase 0, followed immediately by the hardware feasibility investigation. Resolve the OpenVINO and Flatpak integration before investing heavily in the remaining implementation.
