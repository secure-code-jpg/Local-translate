# Dependency verification

The candidate versions were checked against Linux x86-64 on 2026-12-03.

| Component | Pin | Evidence |
| --- | --- | --- |
| Rust stable | 1.100.1 | Installed and used for the locked offline Rust probe build |
| eframe and its egui re-export | 0.38.0 | All six requested feature names exist. The resolved graph still activates X11 |
| wgpu | 30.0.2 | A single version resolves with `std`, `vulkan` and `wgsl` |
| OpenVINO Rust crates | 0.11.2 | `openvino-genai` runs the probe, and `openvino` queries the selected device and plugin build |
| OpenVINO / GenAI / Tokenizers | 2026.5.0 / 2026.5.0.0 / 2026.5.0.0 | Verified against the official Ubuntu 24.04 x86-64 archive |
| Flatpak | Freedesktop Platform and SDK 25.08 | Both x86-64 Flathub branches exist. Installed execution remains a hardware gate |

[eframe release](https://crates.io/crates/eframe/0.38.0) · [wgpu release](https://crates.io/crates/wgpu/30.0.2) · [OpenVINO Rust release](https://crates.io/crates/openvino-genai/0.11.2) · [OpenVINO GenAI release](https://github.com/openvinotoolkit/openvino.genai/releases/tag/2026.5.0.0)

The 2026-12-04 Intel refresh targets Freedesktop Platform and SDK 26.08. Flathub advertised 25.08 and 26.08 as stable branches. The published stable Rust toolchain, eframe, wgpu, OpenVINO Rust bindings and OpenVINO GenAI versions matched the project's pins. Tencent's current model revision also matched the pinned Hy-MT2 weights. [Freedesktop SDK 26.08](https://gitlab.com/freedesktop-sdk/freedesktop-sdk/-/tree/freedesktop-sdk-26.08.0) · [Intel Compute Runtime 26.44.40734.8](https://github.com/intel/compute-runtime/releases/tag/26.44.40734.8) · [Intel Graphics Compiler 2.43.9](https://github.com/intel/intel-graphics-compiler/releases/tag/v2.43.9)

## Wayland-only blocker

- `eframe/accesskit` activates `egui-winit/accesskit`. That crate uses default features on `accesskit_winit 0.34.2`, which enables `winit/x11` and adds `x11-dl` and `x11rb`. Cargo features are additive, so setting `default-features = false` on eframe cannot turn this edge off. Egui-winit 0.37 uses the same default-feature pattern. [egui-winit manifest](https://docs.rs/crate/egui-winit/0.38.0/source/Cargo.toml) · [AccessKit feature list](https://docs.rs/crate/accesskit_winit/0.34.2/features)
- `eframe/clipboard` enables arboard 3.7.0. Arboard retains a mandatory Linux X11 dependency with its Wayland data-control feature enabled. Egui-winit also enables arboard image support, which adds PNG encoding and decoding. Eframe separately uses PNG for its built-in icon. [egui-winit manifest](https://docs.rs/crate/egui-winit/0.38.0/source/Cargo.toml) · [arboard manifest](https://docs.rs/crate/arboard/3.7.0/source/Cargo.toml) · [eframe manifest](https://docs.rs/crate/eframe/0.38.0/source/Cargo.toml)

The smallest proposed change is to use upstream Wayland-only accessibility and text clipboard feature wiring when available, or approve narrowly scoped, pinned upstream patches that select the Unix AccessKit bridge without its X11 features and make the clipboard Wayland-only. Preserve accessibility and clipboard functionality, test on multiple Wayland compositors, and review the built-in PNG icon dependency separately. No dependency patch is applied.

Other reviewed graph results:

- Wgpu resolves Vulkan with WGSL and native std support. The candidate Linux graph has no enabled GLES, OpenGL, WebGL, WebGPU or wgpu no-op backend. A production adapter selector must also reject CPU Vulkan adapters such as Lavapipe.
- The candidate Linux normal/build graph contains 268 distinct package/version entries, including the audit crate. eframe system fonts add fontconfig bindings, which load native `libfontconfig`. AccessKit adds the AT-SPI stack and async-io through zbus. Linux clipboard and Wayland windowing currently resolve two smithay-client-toolkit generations. Vello CPU appears under epaint for glyph rasterization.
- Neither Tokio nor Reqwest appeared in the Linux normal/build graph. The cross-target lockfile of the audit crate contains Tokio for a target-specific dependency, even though Cargo reports no active Linux path. Serde appears transitively. Neither serde nor any shaping crate is added directly.
- OpenVINO GenAI 2026.5 links `libOpenCL.so.1` and `libopenvino_gguf_frontend.so.2650` even for the intended IR path. A staged native load failed dependency resolution until the required GGUF shared library was included. This is a link dependency of the approved runtime. The Rust probe takes a local Hy-MT2 IR directory.
- The production advisories and licensing review remains pending until the Wayland-only dependency graph and native runtime closure are fixed.

## Reproduce the UI graph check

Use this manifest in a temporary crate with `src/main.rs` containing `fn main() {}`. This manifest is for checking dependency resolution.

```toml
[package]
name = "local-translator-dependency-check"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
eframe = { version = "=0.38.0", default-features = false, features = ["wayland", "wgpu_no_default_features", "default_fonts", "clipboard", "accesskit", "system_fonts"] }
wgpu = { version = "=30.0.2", default-features = false, features = ["std", "vulkan", "wgsl"] }
openvino-genai = { version = "=0.11.2", default-features = false, features = ["runtime-linking"] }
```

```sh
cargo generate-lockfile
cargo tree --locked --target x86_64-unknown-linux-gnu -e features -i winit
cargo tree --locked --target x86_64-unknown-linux-gnu -i x11rb
cargo tree --locked --target x86_64-unknown-linux-gnu -e features -i image
cargo tree --locked --target x86_64-unknown-linux-gnu -d
```

## Follow-up audit

A temporary copy of egui-winit 0.38.0 narrowed the patch to its manifest. Its AccessKit dependency used explicit `accesskit_unix`, `async-io` and `rwh_06` features with defaults disabled, and `clipboard` retained `smithay-clipboard` and `bytemuck`. The resulting offline Linux graph contained 253 packages including the audit crate, retained Vulkan and the Wayland text clipboard, and contained no arboard, x11-dl or x11rb. The patched egui-winit also passed a locked, offline Linux Cargo check. The desktop app and Wayland clipboard integration remain to be tested. The production dependency pins stayed in place.

OSV-Scanner 2.7.1 scanned the 39 packages listed by the feasibility Cargo lockfile and reported no matching known vulnerabilities. This covers the locked Rust probe crates. The native runtime and desktop dependency audits remain open.

Epaint 0.38.0 includes HarfRust shaping and preserves grapheme clusters in font runs. Its run segmentation still lacks script-aware right-to-left and bidirectional layout, and it ignores directional formatting marks. Arabic, Hebrew and mixed text need verification of visual order, caret movement, selection and clipboard round trips. The smallest proposed next step is to assess whether the existing HarfRust integration can take bidi and script runs in an upstream patch, with logical cursor indices retained. Adding a dedicated bidi dependency requires approval if the upstream path needs one. [Text segmentation source](https://docs.rs/crate/epaint/0.38.0/source/src/text/text_layout.rs) · [Directional character handling](https://docs.rs/crate/epaint/0.38.0/source/src/text/unicode.rs)

## Desktop build

The desktop crate pins eframe 0.38.0 and wgpu 30.0.2. The local egui-winit patch changes only the upstream Cargo manifest. It selects the Linux AT-SPI features on AccessKit explicitly and retains Smithay for text clipboard support. The source matches egui commit \`21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67\`. The unmodified egui-winit crate checksum was \`716ad746afba4b2d6ce5983692f33289f0b2d262fcf9a6ba08f10a420c0aa8bf\`. [Pinned egui source](https://github.com/emilk/egui/tree/21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67/crates/egui-winit)

The adapter selector requires a Vulkan integrated or discrete GPU. The desktop code uses its own compositor icon and omits image clipboard support. Stock eframe still compiles PNG support for its native icon API. Removing that remaining codec is a separate dependency task.

The desktop lockfile scan reported three unmaintained-package advisories in the accessibility stack. The notices cover zvariant, zbus_names and zvariant_derive. The registry had no newer releases at the time of this check. Review the AccessKit dependency chain again before release. [RUSTSEC-2026-0370](https://rustsec.org/advisories/RUSTSEC-2026-0370.html) · [RUSTSEC-2026-0371](https://rustsec.org/advisories/RUSTSEC-2026-0371.html) · [RUSTSEC-2026-0372](https://rustsec.org/advisories/RUSTSEC-2026-0372.html)
