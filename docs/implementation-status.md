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

## Open work

| Work | Evidence or decision needed |
| --- | --- |
| Intel GPU and installed Flatpak | Run the same probe on a Wayland host with a supported Intel GPU and working Flatpak sandbox. Capture the selected device, identical CPU/GPU fixtures, cancellation and app permissions. |
| Wayland-only dependency graph | Approve narrowly scoped dependency patches or move to upstream versions that retain accessibility and clipboard and exclude X11. The released candidate enables X11 transitively. |
| Phases 2–7 | The mandatory hardware gate precedes desktop, dictionary and inference worker implementation, multilingual validation, production packaging and hardening. |

## Files and dependencies

- `feasibility/Cargo.toml`, `Cargo.lock` and `src/main.rs` define the Rust probe. Its only direct dependencies are official `openvino` and `openvino-genai` 0.11.2.
- `feasibility/export-int4.py` is a development conversion utility. The installed probe uses the Rust binary, approved native OpenVINO libraries and local IR files.
- `feasibility/flatpak/` contains the smoke-test manifest, payload staging script and candidate GPU package source hashes. Generated models, downloaded archives and staged payloads stay outside Git.
- `docs/` contains the original implementation specification, dependency review, conversion provenance, measurements and this status. `SECURITY.md` and `THIRD_PARTY_NOTICES.md` cover the probe's scope and source attribution.
