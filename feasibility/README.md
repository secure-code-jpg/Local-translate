# Hy-MT2 hardware feasibility probe

Run from the `feasibility` directory on x86-64 Linux. The GPU check requires a Wayland host with a supported Intel GPU, a visible `/dev/dri/renderD*` device, and a working Intel OpenCL driver. The CPU check needs the OpenCL loader because the GenAI archive links it. Use the same converted model directory and probe binary for the host and sandbox runs.

## Prepare build inputs

Set a scratch directory on a filesystem with room for the original weights, converter dependencies, intermediate model files and Flatpak build.

```sh
export FEASIBILITY_WORK=/absolute/path/to/feasibility-work
mkdir -p "$FEASIBILITY_WORK/source" "$FEASIBILITY_WORK/runtime"
cargo +1.100.1 fetch --locked --target x86_64-unknown-linux-gnu
cargo +1.100.1 build --release --locked --offline

model_url=https://huggingface.co/tencent/Hy-MT2-1.8B/resolve/2518b5470cae9c6752518a7b2d2cdbebcde2e622
while read -r digest file; do
    curl -fLSs --retry 2 "$model_url/$file" -o "$FEASIBILITY_WORK/source/$file" || exit 1
done < model-source.sha256
(cd "$FEASIBILITY_WORK/source" && sha256sum -c -) < model-source.sha256

archive=openvino_genai_ubuntu24_2026.5.0.0_x86_64.tar.gz
native_url=https://storage.openvinotoolkit.org/repositories/openvino_genai/packages/2026.5/linux
curl -fLSs --retry 2 "$native_url/$archive" -o "$FEASIBILITY_WORK/$archive"
(cd "$FEASIBILITY_WORK" && sha256sum -c -) < native-runtime.sha256
tar -xzf "$FEASIBILITY_WORK/$archive" --strip-components=1 -C "$FEASIBILITY_WORK/runtime"
```

Install the converter in a separate Python 3.12 environment. The converter runs at build time. For a standard Optimum export, allow extra scratch space for the floating-point intermediate. Download dependencies before disconnecting the conversion environment. [Optimum Intel Hy-MT2 support](https://github.com/huggingface/optimum-intel/releases/tag/v2.3.0)

```sh
uv venv --python 3.12 "$FEASIBILITY_WORK/converter"
converter="$FEASIBILITY_WORK/converter/bin/python"
uv pip install --python "$converter" --index 'https://download.pytorch.org/whl/cpu' \
    'torch==2.9.1+cpu' 'torchvision==0.24.1+cpu'
uv pip install --python "$converter" \
    'optimum-intel==2.3.0' 'optimum==2.3.1' 'transformers==5.15.1' 'nncf==3.5.0' \
    'openvino==2026.5.0' 'openvino-tokenizers==2026.5.0.0'

export OPENVINO_TELEMETRY_OPTOUT=1 HF_HUB_DISABLE_TELEMETRY=1
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 OMP_NUM_THREADS=2 MKL_NUM_THREADS=2
"$converter" export-int4.py "$FEASIBILITY_WORK/source" "$FEASIBILITY_WORK/model"
cp "$FEASIBILITY_WORK/source/LICENSE.txt" "$FEASIBILITY_WORK/model/LICENSE.txt"
```

## Probe on the host

```sh
native="$FEASIBILITY_WORK/runtime/runtime"
export LD_LIBRARY_PATH="$native/lib/intel64:$native/3rdparty/tbb/lib"
target/release/local-translator-feasibility compare "$FEASIBILITY_WORK/model"
```

The `compare` mode requests `GPU.0` first and prints the actual plugin and device names. It runs the CPU probe even if the GPU check fails, then returns failure for the incomplete comparison. Use `cpu` or `gpu` to test a single device. The CPU leg uses one inference thread and one stream. Save the device names, model load, latency, time to first token, generation throughput, cancellation and repeated-request results. Compare the output text manually against the fixed fixtures before accepting a device.

## Probe inside the installed Flatpak

Freedesktop Platform 25.08 contains an OpenCL loader configured to discover ICDs from its GL extension directory. A host ICD may be absent from the sandbox. The candidate packaging stages the Intel userspace libraries and supplies a sandbox-local ICD file through `OCL_ICD_VENDORS`. The open-source Mesa GL default extension remains the candidate route for Vulkan graphics. The probe itself exercises OpenVINO OpenCL inference. [Freedesktop OpenCL loader definition](https://gitlab.com/freedesktop-sdk/freedesktop-sdk/-/blob/freedesktop-sdk-25.08.20/elements/components/opencl.bst) · [Flatpak extensions](https://docs.flatpak.org/en/latest/extension.html)

These Intel binaries are candidates for the Intel platforms covered by the pinned Compute Runtime release. Check the release's platform table before using them on a host. The packages are extracted as ordinary files without installing them on the host. [Intel Compute Runtime 26.27.39122.11](https://github.com/intel/compute-runtime/releases/tag/26.27.39122.11) · [Intel Graphics Compiler v2.38.2](https://github.com/intel/intel-graphics-compiler/releases/tag/v2.38.2)

```sh
mkdir -p "$FEASIBILITY_WORK/intel-packages" "$FEASIBILITY_WORK/intel-driver"
while read -r digest url; do
    package="$FEASIBILITY_WORK/intel-packages/${url##*/}"
    curl -fLSs --retry 2 "$url" -o "$package" || exit 1
    printf '%s  %s\n' "$digest" "$package" | sha256sum -c - || exit 1
    dpkg-deb --extract "$package" "$FEASIBILITY_WORK/intel-driver" || exit 1
done < flatpak/intel-opencl.sources

flatpak/stage.sh target/release/local-translator-feasibility \
    "$FEASIBILITY_WORK/$archive" "$FEASIBILITY_WORK/model" "$FEASIBILITY_WORK/intel-driver"
(cd flatpak && flatpak-builder --disable-download --repo=repo build org.localtranslate.Feasibility.json)
flatpak build-bundle --arch=x86_64 flatpak/repo \
    "$FEASIBILITY_WORK/Local-Translate-Feasibility-x86_64.flatpak" \
    org.localtranslate.Feasibility master
flatpak install --user --bundle "$FEASIBILITY_WORK/Local-Translate-Feasibility-x86_64.flatpak"

flatpak info --show-permissions org.localtranslate.Feasibility
flatpak run --env=LD_LIBRARY_PATH=/app/lib \
    --env=OPENVINO_TELEMETRY_OPTOUT=1 \
    --env=OCL_ICD_VENDORS=/app/etc/OpenCL/vendors \
    org.localtranslate.Feasibility compare /app/share/hy-mt2
```

Acquire Freedesktop Platform and SDK 25.08 from Flathub before running `flatpak-builder --disable-download`. Use the default user or system Flatpak installation consistently. Verify the app permissions show only Wayland and DRI and confirm no local overrides grant extra access. Record the kernel, driver and runtime versions with the results. If the driver fails, inspect the vendor library's dynamic dependencies and verify it is seeing the allowed render node. Keep the two finish permissions when investigating failures.
