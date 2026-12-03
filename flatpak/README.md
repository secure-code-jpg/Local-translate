# Desktop Flatpak

The desktop bundle uses Freedesktop Platform and SDK 25.08. It includes Hy-MT2 INT4, the native OpenVINO libraries and Intel OpenCL driver, and the published Open English WordNet 2025 files. Its permissions are Wayland and DRI. The manifest also sets the packaged OpenCL ICD directory and the OpenVINO telemetry opt-out.

## Prepare the desktop build

Prepare the pinned model, OpenVINO archive and Intel driver directory using the feasibility instructions. Use the same verified model IR. The source checkout reads the model from assets/hy-mt2 and reads WordNet from assets/wordnet-2025. [Pinned build inputs](../feasibility/README.md#prepare-build-inputs)

~~~sh
tools/prepare-wordnet.sh
ln -s "$FEASIBILITY_WORK/model" assets/hy-mt2
native="$FEASIBILITY_WORK/runtime/runtime"
export LD_LIBRARY_PATH="$native/lib/intel64:$native/3rdparty/tbb/lib"
export OPENVINO_TELEMETRY_OPTOUT=1
cargo test --locked --offline -- --include-ignored
cargo run --locked --offline
~~~

## Build a local bundle

Acquire the runtime, SDK and Rust dependencies before building offline. Run these commands from the repository root after setting FEASIBILITY_WORK and preparing the Intel driver directory as documented for the probe.

~~~sh
cargo build --release --locked --offline
feasibility/flatpak/stage.sh --desktop target/release/local-translate \
    "$FEASIBILITY_WORK/openvino_genai_ubuntu24_2026.5.0.0_x86_64.tar.gz" \
    "$FEASIBILITY_WORK/model" "$FEASIBILITY_WORK/intel-driver"
(cd flatpak && flatpak-builder --disable-download --repo=repo build org.localtranslate.LocalTranslate.json)
flatpak build-bundle --arch=x86_64 flatpak/repo \
    "$FEASIBILITY_WORK/Local-Translate-x86_64.flatpak" \
    org.localtranslate.LocalTranslate master
flatpak install --user --bundle "$FEASIBILITY_WORK/Local-Translate-x86_64.flatpak"
flatpak info --user --show-permissions org.localtranslate.LocalTranslate
flatpak run --user org.localtranslate.LocalTranslate
~~~
