# Implementation status

Updated 2026-12-04. The desktop translation integration is complete and the x86-64 Flatpak has been built. The project owner approved using the published WordNet indexes directly and deferred Intel GPU verification and performance tuning.

## Completed

- **Phase 0 investigation.** Verified the Rust toolchain, candidate eframe and wgpu features, target-specific dependency chains and the official OpenVINO model support. Recorded the dependency blocker and version proposal in [the dependency report](dependencies.md).
- **Phase 1 CPU testing.** Acquired the pinned Tencent weights, verified their hash, exported the actual decoder and tokenizer to OpenVINO IR, and ran both translation directions and the embedded-instruction fixture through the official Rust API. The cooperative cancellation and repeat-request checks passed on CPU. [Measurements](benchmarks.md)
- **Packaging preparation.** Identified the Freedesktop 25.08 OpenCL loader and packaged-driver route. Added a smoke-test manifest with only Wayland and DRI. Staged the payload with the pinned Intel packages and verified native loader dependencies on the host. [Hardware instructions](../feasibility/README.md)
- **Dataset preparation.** The Open English WordNet 2026 standard WNDB archive structure and SHA-256 were checked on the dependency-resolution runner. [Provenance](model-provenance.md)

## Tests executed

- `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --all-targets --locked -- -D warnings`, `cargo test --offline --workspace --locked` and `cargo build --offline --release --locked` passed in the Rust probe. The Cargo test command has no unit tests at this milestone. Real model assertions run through the probe binary.
- The probe's locked feature tree and duplicate report completed offline. The separate Linux UI candidate resolved and was inspected with Cargo's locked feature, inverse-dependency and duplicate reports.
- The pinned model, native archive and exported model files passed SHA-256 checks.
- OpenVINO queried `GPU.0` and reported no supported GPU. The workspace exposes no `/dev/dri` or DRM sysfs device. A Bubblewrap smoke test returned `bwrap: setting up uid map: Read-only file system`. The installed Flatpak and CPU/GPU comparison require a suitable host.

## Follow-up fixes

- Bounded CPU inference to one thread and one stream. The measured CPU cost came down 46%, with approximately 1.97 GiB peak RSS. The same model and decoder settings were retained. [CPU resource measurements](benchmarks.md#cpu-resource-tuning)
- Added preflight errors for absent, empty and non-file IR artifacts. Separated the canceled request timing from the full baseline translation. The real model also passed the staged CPU leg and cancellation check after the GPU reported no device. No network syscalls were observed in that staged run.
- Fixed archive verification so that it hashes the exact file passed to staging. Verified rejection of a wrong archive alongside the valid one. Staged the Intel Graphics Compiler libraries from the Intel packages' second library directory, checked the copied soname links, and included the Intel and application notices.
- Built and installed an isolated, local x86-64 feasibility bundle from the staged payload using Flatpak 1.16.6. Its imported commit matched the exported commit, the installed model and tokenizer hashes matched the pinned IR checksums, and Flatpak reported exactly Wayland and DRI for app permissions. The unsigned test bundle was 914,051,400 bytes with SHA-256 `1c5c5d752ce25a08321c92bffe5680857d81f9912864c88b894406f622093102`. The workspace could verify installation metadata with a private D-Bus session. Running the installed app remains gated on a host with Freedesktop Platform, a functioning sandbox and Intel GPU access.
- Checked the locked Rust probe dependencies using OSV-Scanner. Tested a temporary Wayland-only dependency graph that retains Unix AccessKit and the Smithay text clipboard. Documented the remaining bidi layout limitation. [Dependency evidence](dependencies.md#follow-up-audit)
- Added an installed-bundle verifier that checks both declared and effective sandbox permissions before running the GPU and CPU probe. The local bundle passed the declared permission check. Isolated checks verified that the script rejects additional network, host filesystem and system D-Bus permissions. The cloud workspace halted at sandbox launch before it could exercise the effective permission check on the real bundle.

## Installed CPU and desktop foundation

- Installed Freedesktop Platform 25.08 at commit `d7954c51f78a8b34e20a4d01942bd7b4881982cb5563371b3cec9c9b4134ebef`. Ran the installed feasibility Flatpak under Bubblewrap with the standard D-Bus proxy. The verifier confirmed Wayland and DRI in the running sandbox's effective metadata.
- OpenVINO found no Intel GPU device in the cloud. The fallback completed English ↔ German and the embedded-instruction fixture on CPU. Cancellation shortened generation from 70 to 5 tokens, and the repeated request matched its initial translation. [Installed CPU measurements](benchmarks.md#installed-flatpak-cpu)
- Added the native Rust desktop entry point, Vulkan-only hardware adapter selection, two tabs, editable source and selectable output panels, and searchable language controls. The 38 identifiers match the pinned Tencent model card. English → German is the default.
- Added a desktop entry, AppStream metadata and an original icon under the development application ID. The desktop UI is connected to the inference worker.
- The desktop crate passed its locked offline build, formatting check, Clippy and three tests for the language registry, minimum-width layout and text swap. The Linux feature graph excludes X11 and non-Vulkan rendering backends. Desktop-file and AppStream validation passed, with AppStream reporting missing publisher information. The native entry point was exercised without a Wayland display and reported the expected startup error. Live UI testing remains open.

## Dictionary verification

- The Dictionary tab loads WordNet on first use and reads the published WNDB files directly. The preparation script checks the pinned archive and copies its license and notice.
- Representative checks covered financial and riverside senses of “banks”, irregular lookup for “mice”, a multiword lookup and suggestions for “ice cream”, antonyms for “happy”, and a synonym and example for “resilient”. A separate test checks rejected malformed offsets and records. All five tests passed with the real dataset prepared. Formatting, locked offline build, Clippy and desktop-file validation also passed. Live Wayland UI testing remains open.

## Desktop translation verification

- The desktop worker lazily creates the Hy-MT2 pipeline, asks for Intel GPU explicitly and falls back to CPU when initialization fails. The window remains available during model work. Each request owns its own progress, cancellation and result state.
- The real-model worker test passed both English/German directions, the embedded-instruction fixture, cooperative cancellation and an identical translation after cancellation. The test exercised native CPU fallback outside the graphical window. The locked offline test suite passed all six checks with both resources prepared.
- Added the desktop Flatpak manifest and staging mode. The sandbox permissions stay limited to Wayland and DRI. The manifest also sets environment configuration for the packaged Intel ICD and telemetry opt-out.
- The locked offline release build and Clippy passed. All six optimized tests passed. In a separate network-isolated Bubblewrap check, the translation worker loaded the staged model and native libraries from `/app` and passed the real translation fixtures again. The dictionary opened its staged installation path and returned the expected results for regular and inflected forms, antonyms, suggestions and an unknown word.
- Exported the optimized x86-64 app using Flatpak 1.16.6. Checked the exported permission metadata, optimized executable, model, WordNet index and launcher icon.
- Built `Local-Translate-x86_64.flatpak` from source commit `7ef3331`. The compressed bundle is 925,233,184 bytes and its SHA-256 is `7539f05153f797541848896ff20a8e5ad6c5911d3a1cc7d5c0eb04f631e8c9fc`. The installed app contains about 1.41 GB of files before the separate Flatpak runtime. The INT4 model weights account for 924,018,864 bytes.
- Installed the release bundle and matched the app commit, executable, tokenizer, model, and WordNet payload to the export. Verified the effective permissions from inside the installed Flatpak sandbox. Its permission context contains only Wayland and DRI.
- The installed v0.1.0 sandbox passed CPU translation, cancellation, repeat-request isolation and representative WordNet checks. The network namespace contained only loopback. A separate English-to-German sample passed after unsetting the telemetry opt-out inside the test process. The graphical launch reported that the host lacked a Wayland display.
- The installed v0.1.0 model was exercised with English in both directions across the language registry, plus four direct pairs. Short probes exposed wrong script or language for Traditional Chinese, Tibetan, Mongolian and Uyghur on some inputs, malformed Khmer output, and number or meaning changes in several reverse translations. The reverse directions included independent samples where the round trips exposed issues. These results are limitations of the tested model and prompts.

## Intel inference refresh

- Updated the build target to Freedesktop Platform and SDK 26.08, the newest stable branch advertised by Flathub on 2026-12-04. Updated the bundled Intel Compute Runtime to 26.44.40734.8 with its matching Graphics Compiler 2.43.9 and GmmLib 22.10.2. The downloaded packages matched the release digests.
- Kept a single CPU stream and inference thread. Selected OpenVINO's stateful SDPA attention backend after comparing it with the v0.1.0 default on Intel Xeon. The same pinned weights and translation prompts were used.
- Configured GPU compilation caching in the app's private Flatpak cache, with weightless caching when supported. GPU initialization can retry with the ordinary configuration before falling back to CPU. The standalone benchmark selects one requested device and reports its full name, fixed translations, cancellation and timing. [Fedora hardware commands](../flatpak/README.md#measure-translation-on-fedora)
- The optimized build, Clippy, and all six tests passed. The exported app was installed with Freedesktop Platform 26.08 at commit `55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b`. The app commit, model checksums, and effective Wayland and DRI permissions matched the export. The CPU benchmark passed in that sandbox, including cancellation after 3 of 29 tokens and an identical translation on the next request. The explicit GPU command reported no supported device in this workspace.
- The Intel test bundle contains the app from source commit `6eb1f68` and Flatpak export commit `bc593c143ac7f5a8a98ed8f9605b7fa41e57869f7f6e795adb702cfeac7dc475`. `Local-Translate-Intel-Test-x86_64.flatpak` is 958,894,264 bytes. Its SHA-256 is `2a6099258d841259072b4292ef5fec7f230384bbf2ed5be16dec2ce6fc13b47e`.
- A fresh installation from that exact file passed under Flatpak 1.18.6. It matched the exported commit and pinned model and tokenizer hashes. The effective sandbox still exposes only Wayland and DRI, and its private cache is writable. The offline CPU benchmark passed again.

## Secureblue follow-up

- Moved the Translate and Cancel controls above the scrolling text panes. The small-window layout test checks that the Translate button is visible with text in the editor.
- Reproduced Secureblue's exit-134 CPU crash using hardened_malloc. The native stack reached glibc's free through the bundled hwloc library during oneTBB topology initialization. Staging now omits oneTBB's optional topology plug-in and hwloc. The CPU benchmark passed with hardened_malloc still loaded and those libraries omitted. The physical Intel GPU path still requires a hardware run.

## Translation follow-up

- The desktop now defaults to Dutch → English and accepts 20,000 UTF-8 bytes per request. Longer passages are translated in order on one loaded pipeline, with smaller segments bounded to 2,048 input bytes each. The app prefers a line break or sentence boundary where possible.
- The worker keeps the CPU or GPU model loaded after the first request. It reuses the decoding configuration, checks only new streamed text plus enough overlap to catch split markers, and limits refreshes during long output. These changes reduce application overhead. Model residency and hardware inference speed still depend on the device.
- New script hints produced traditional characters on two Traditional Chinese fixtures. They also stopped the tested Tibetan and Uyghur samples from switching to a different script. Their meaning remains unreliable. Additional prompt variants still mistranslated numbers in several reverse-direction samples. Malformed output with a Unicode replacement character now produces a clear error.
- The first CPU fallback tuning pass used two inference threads when the process could use at least two CPUs, with one stream. Controlled Dutch → English probes lowered median cold and warm latency with similar peak resident memory. [CPU measurements](benchmarks.md#dutch-to-english-cpu-thread-comparison)

## Stop and repeat translations

- Stop and Esc preserve the text already shown and unlock the editor immediately. OpenVINO stops at the next generation callback. If it is initializing the model, initialization can finish in the background. The worker keeps at most one waiting request and drops any waiting request the user has stopped.
- The worker keeps one successful translation in memory for an identical request and never writes it to disk. The interface moves each available progress update into the text panel once. [Repeat timing](benchmarks.md#repeating-a-completed-translation)
- Identical segments in one request reuse the text already produced on the selected device. CPU fallback can use up to four available threads in one stream. Without a DRM render node, the desktop skips the Intel GPU initialization attempt. [CPU scaling check](benchmarks.md#cpu-thread-scaling-check)
- WordNet validates synset offsets without allocating a vector for each index row and uses fewer temporary strings during lookups. [WordNet measurements](benchmarks.md#wordnet-loading-and-lookups)

## Open work

| Work | Evidence or decision needed |
| --- | --- |
| Intel GPU and installed Flatpak | Run the GPU leg on a Wayland host with a supported Intel GPU and working Flatpak sandbox. Capture the selected device, identical CPU/GPU fixtures, cancellation and app permissions. |
| Wayland-only dependency graph | The desktop build selects Smithay clipboard support and the Unix AccessKit adapter directly. CI checks the Linux dependency tree. Verify clipboard and accessibility on a Wayland compositor. |
| Native desktop UI, Phase 2 | Verify the built Wayland/Vulkan interface, adapter selection, accessibility, shortcuts and clipboard on real hardware. Exercise translation actions through the running window. |
| Dictionary UI | Verify keyboard navigation, selection and copy through the installed app on Wayland. |
| Translation integration, Phase 4 | Confirm the native graphical flow and behavior on supported hardware. |
| Language and script QA, Phase 5 | Investigate the model and prompt limitations found in the CPU checks. Verify IME and bidi rendering on a Wayland desktop. |
| Production Flatpak, Phase 6 | Launch the installed desktop bundle and run a translation and a lookup offline on a supported host. |
| Hardening, Phase 7 | Verify desktop shutdown, startup, idle and active resource use, and complete the remaining security and licensing review. |

## Files and dependencies

- `feasibility/Cargo.toml`, `Cargo.lock` and `src/main.rs` define the Rust probe. Its only direct dependencies are official `openvino` and `openvino-genai` 0.11.2.
- `feasibility/export-int4.py` is a development conversion utility. The installed probe uses the Rust binary, approved native OpenVINO libraries and local IR files.
- `feasibility/flatpak/` contains the smoke-test manifest, payload staging script and candidate GPU package source hashes. Generated models, downloaded archives and staged payloads stay outside Git.
- `docs/` contains the original implementation specification, dependency review, conversion provenance, measurements and this status. `SECURITY.md` and `THIRD_PARTY_NOTICES.md` cover the probe's scope and source attribution.
