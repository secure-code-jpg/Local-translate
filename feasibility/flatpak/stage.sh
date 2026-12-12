#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--desktop" ]]; then
    echo "Use flatpak/stage.sh from the repository root for the Firefox desktop build." >&2
    exit 2
fi

if (( $# < 3 || $# > 4 )); then
    echo "Usage: $0 BINARY OPENVINO_ARCHIVE MODEL_DIRECTORY [INTEL_DRIVER_DIRECTORY]" >&2
    exit 2
fi

stage_dir=$(cd -- "$(dirname -- "$0")" && pwd)
build_dir="$stage_dir"
command_name=local-translator-feasibility
probe=$(realpath -- "$1")
archive=$(realpath -- "$2")
model=$(realpath -- "$3")
intel_driver=""
if (( $# == 4 )); then
    intel_driver=$(realpath -- "$4")
fi
payload="$build_dir/payload"

if [[ -e "$payload" ]]; then
    echo "Move the existing payload directory before staging another build." >&2
    exit 1
fi

read -r digest _ < "$stage_dir/../native-runtime.sha256"
printf '%s  %s\n' "$digest" "$archive" | sha256sum --check -
for name in model tokenizer detokenizer; do
    for extension in xml bin; do
        test -s "$model/openvino_$name.$extension"
    done
done
test -s "$model/LICENSE.txt"

temp_dir=$(mktemp -d "$build_dir/.stage.XXXXXX")
trap 'rm -rf -- "$temp_dir"' EXIT
destination="$temp_dir/payload"
mkdir -p "$destination"/{lib,etc/OpenCL/vendors,share/hy-mt2,share/licenses}
install -Dm755 "$probe" "$destination/bin/$command_name"

native="$temp_dir/native"
mkdir -p "$native"
# Load oneTBB without its optional topology plugin. Intel's bundled hwloc
# can free memory through glibc when the host uses hardened_malloc.
tar -xzf "$archive" -C "$native" --strip-components=1 --wildcards \
    '*/runtime/lib/intel64/libopenvino.so*' \
    '*/runtime/lib/intel64/libopenvino_c.so*' \
    '*/runtime/lib/intel64/libopenvino_genai.so*' \
    '*/runtime/lib/intel64/libopenvino_genai_c.so*' \
    '*/runtime/lib/intel64/libopenvino_ir_frontend.so*' \
    '*/runtime/lib/intel64/libopenvino_gguf_frontend.so*' \
    '*/runtime/lib/intel64/libopenvino_intel_cpu_plugin.so' \
    '*/runtime/lib/intel64/libopenvino_intel_gpu_plugin.so' \
    '*/runtime/lib/intel64/libopenvino_tokenizers.so' \
    '*/runtime/3rdparty/tbb/lib/libtbb.so*' \
    '*/runtime/3rdparty/tbb/lib/libtbbmalloc.so*' \
    '*/runtime/3rdparty/tbb/TBB-LICENSE' \
    '*/docs/licensing' \
    '*/docs/openvino_tokenizers/LICENSE'

cp -a "$native/runtime/lib/intel64/." "$native/runtime/3rdparty/tbb/lib/." "$destination/lib/"
cp -a "$native/docs/licensing" "$destination/share/licenses/openvino"
install -Dm644 "$native/docs/openvino_tokenizers/LICENSE" \
    "$destination/share/licenses/openvino-tokenizers/LICENSE"
install -Dm644 "$native/runtime/3rdparty/tbb/TBB-LICENSE" "$destination/share/licenses/oneTBB/LICENSE"
cp -a "$model"/{config.json,generation_config.json,chat_template.jinja,tokenizer_config.json} \
    "$model"/openvino_{model,tokenizer,detokenizer}.{xml,bin} "$destination/share/hy-mt2/"
install -Dm644 "$model/LICENSE.txt" "$destination/share/licenses/Hy-MT2/LICENSE.txt"
install -Dm644 "$stage_dir/../../LICENSE" "$destination/share/licenses/local-translate/LICENSE"
install -Dm644 "$stage_dir/../../THIRD_PARTY_NOTICES.md" \
    "$destination/share/licenses/local-translate/THIRD_PARTY_NOTICES.md"

if [[ -n "$intel_driver" ]]; then
    driver_lib="$intel_driver/usr/lib/x86_64-linux-gnu"
    compiler_lib="$intel_driver/usr/local/lib"
    cp -a "$driver_lib"/intel-opencl/libigdrcl.so "$driver_lib"/libigdgmm.so.12* \
        "$compiler_lib"/libiga64.so.2* "$compiler_lib"/libigc.so.2* \
        "$compiler_lib"/libigdfcl.so.2* "$compiler_lib"/libopencl-clang2.so.* \
        "$destination/lib/"
    if [[ -f "$compiler_lib/libigc-clang.so" ]]; then
        cp -a "$compiler_lib"/libigc-clang.so* "$destination/lib/"
    fi
    for lib in libigdgmm.so.12 libiga64.so.2 libigc.so.2 libigdfcl.so.2; do
        if [[ ! -s "$destination/lib/$lib" ]]; then
            echo "Missing or broken Intel library $lib" >&2
            exit 1
        fi
    done
    install -Dm644 "$compiler_lib/igc2/NOTICES.txt" "$destination/share/licenses/intel-igc/NOTICES.txt"
    cp -a "$intel_driver/usr/share/doc" "$destination/share/licenses/intel-compute"
    printf '%s\n' /app/lib/libigdrcl.so > "$destination/etc/OpenCL/vendors/intel.icd"
fi


mv -- "$destination" "$payload"
