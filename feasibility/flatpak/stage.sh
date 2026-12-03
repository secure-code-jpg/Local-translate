#!/usr/bin/env bash
set -euo pipefail

if (( $# < 3 || $# > 4 )); then
    echo "Usage: $0 PROBE_BINARY OPENVINO_ARCHIVE MODEL_DIRECTORY [INTEL_DRIVER_DIRECTORY]" >&2
    exit 2
fi

stage_dir=$(cd -- "$(dirname -- "$0")" && pwd)
probe=$(realpath -- "$1")
archive=$(realpath -- "$2")
model=$(realpath -- "$3")
intel_driver=""
if (( $# == 4 )); then
    intel_driver=$(realpath -- "$4")
fi
payload="$stage_dir/payload"

if [[ -e "$payload" ]]; then
    echo "Move the existing payload directory before staging another build." >&2
    exit 1
fi

(
    cd -- "$(dirname -- "$archive")"
    sha256sum --check "$stage_dir/../native-runtime.sha256"
)
for name in model tokenizer detokenizer; do
    for extension in xml bin; do
        test -s "$model/openvino_$name.$extension"
    done
done
test -s "$model/LICENSE.txt"

temp_dir=$(mktemp -d "$stage_dir/.stage.XXXXXX")
trap 'rm -rf -- "$temp_dir"' EXIT
destination="$temp_dir/payload"
mkdir -p "$destination"/{lib,etc/OpenCL/vendors,share/hy-mt2,share/licenses}
install -Dm755 "$probe" "$destination/bin/local-translator-feasibility"

native="$temp_dir/native"
mkdir -p "$native"
tar -xzf "$archive" -C "$native" --strip-components=1 --wildcards     '*/runtime/lib/intel64/libopenvino.so*'     '*/runtime/lib/intel64/libopenvino_c.so*'     '*/runtime/lib/intel64/libopenvino_genai.so*'     '*/runtime/lib/intel64/libopenvino_genai_c.so*'     '*/runtime/lib/intel64/libopenvino_ir_frontend.so*'     '*/runtime/lib/intel64/libopenvino_gguf_frontend.so*'     '*/runtime/lib/intel64/libopenvino_intel_cpu_plugin.so'     '*/runtime/lib/intel64/libopenvino_intel_gpu_plugin.so'     '*/runtime/lib/intel64/libopenvino_tokenizers.so'     '*/runtime/3rdparty/tbb/lib/libtbb.so*'     '*/runtime/3rdparty/tbb/lib/libtbbmalloc.so*'     '*/runtime/3rdparty/tbb/lib/libtbbbind_2_5.so*'     '*/runtime/3rdparty/tbb/lib/libhwloc.so*'     '*/runtime/3rdparty/tbb/TBB-LICENSE'     '*/docs/licensing'     '*/docs/openvino_tokenizers/LICENSE'

cp -a "$native/runtime/lib/intel64/." "$native/runtime/3rdparty/tbb/lib/." "$destination/lib/"
cp -a "$native/docs/licensing" "$destination/share/licenses/openvino"
install -Dm644 "$native/docs/openvino_tokenizers/LICENSE"     "$destination/share/licenses/openvino-tokenizers/LICENSE"
install -Dm644 "$native/runtime/3rdparty/tbb/TBB-LICENSE"     "$destination/share/licenses/oneTBB/LICENSE"
cp -a "$model"/{config.json,generation_config.json,chat_template.jinja,tokenizer_config.json}     "$model"/openvino_*.{xml,bin} "$destination/share/hy-mt2/"
install -Dm644 "$model/LICENSE.txt" "$destination/share/licenses/Hy-MT2/LICENSE.txt"

if [[ -n "$intel_driver" ]]; then
    test -f "$intel_driver/usr/lib/x86_64-linux-gnu/intel-opencl/libigdrcl.so"
    find "$intel_driver/usr/lib/x86_64-linux-gnu" \( -type f -o -type l \) -name '*.so*'         -exec cp -a -t "$destination/lib" -- {} +
    cp -a "$intel_driver/usr/share/doc" "$destination/share/licenses/intel-opencl"
    printf '%s\n' /app/lib/libigdrcl.so > "$destination/etc/OpenCL/vendors/intel.icd"
fi

mv -- "$destination" "$payload"
