# Implementation status

Updated 2026-12-03. Current milestone is **Phase 1, hardware feasibility**.

## Completed

- **Phase 0 investigation.** Verified the Rust toolchain, candidate eframe and wgpu features, target-specific dependency chains and the official OpenVINO model support. Recorded the dependency blocker and version proposal in [the dependency report](dependencies.md).
- **Phase 1 CPU testing.** Acquired the pinned Tencent weights, verified their hash, exported the actual decoder and tokenizer to OpenVINO IR, and ran both translation directions and the embedded-instruction fixture through the official Rust API. The cooperative cancellation and repeat-request checks passed on CPU. [Measurements](benchmarks.md)
- **Packaging preparation.** Identified the Freedesktop 25.08 OpenCL loader and packaged-driver route. Added a smoke-test manifest with only Wayland and DRI. Staged the payload with the pinned Intel packages and verified native loader dependencies on the host. [Hardware instructions](../feasibility/README.md)
- **Dataset preparation.** Verified the Open English WordNet 2025 standard WNDB archive structure and recorded its SHA-256. [Provenance](model-provenance.md)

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

## Open work

| Work | Evidence or decision needed |
| --- | --- |
| Intel GPU and installed Flatpak | Run the same probe on a Wayland host with a supported Intel GPU and working Flatpak sandbox. Capture the selected device, identical CPU/GPU fixtures, cancellation and app permissions. |
| Wayland-only dependency graph | Approve narrowly scoped dependency patches or move to upstream versions that retain accessibility and clipboard and exclude X11. The released candidate enables X11 transitively. |
| Native desktop UI, Phase 2 | Build the Wayland/Vulkan interface and verify adapter selection, accessibility, shortcuts and clipboard on real compositors. |
| Dictionary, Phase 3 | Implement and test deterministic WNDB indexing, validation, inflections, prefix suggestions and definition rendering. |
| Translation integration, Phase 4 | Add lazy loading, background inference, progressive output, cancellation, bounded requests and explicit GPU-to-CPU initialization fallback. |
| Language and script QA, Phase 5 | Run all 38 language entries, direct non-English pairs, IME and bidi tests. Investigate epaint's missing bidi layout. |
| Production Flatpak, Phase 6 | Add desktop integration, original icon and license notices, confirm runtime packaging and measure installed offline behavior. |
| Hardening and release, Phase 7 | Verify malformed inputs, state isolation, shutdown, startup, idle and active memory/CPU/GPU, and complete security and licensing review before the GitHub release. |

## Files and dependencies

- `feasibility/Cargo.toml`, `Cargo.lock` and `src/main.rs` define the Rust probe. Its only direct dependencies are official `openvino` and `openvino-genai` 0.11.2.
- `feasibility/export-int4.py` is a development conversion utility. The installed probe uses the Rust binary, approved native OpenVINO libraries and local IR files.
- `feasibility/flatpak/` contains the smoke-test manifest, payload staging script and candidate GPU package source hashes. Generated models, downloaded archives and staged payloads stay outside Git.
- `docs/` contains the original implementation specification, dependency review, conversion provenance, measurements and this status. `SECURITY.md` and `THIRD_PARTY_NOTICES.md` cover the probe's scope and source attribution.
