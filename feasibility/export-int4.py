"""Development-only export that avoids serializing the intermediate floating-point graph."""

import sys
from pathlib import Path

import nncf
from optimum.exporters.openvino import convert, main_export
from optimum.exporters.openvino.__main__ import maybe_convert_tokenizers
from optimum.intel import OVConfig, OVWeightQuantizationConfig
from transformers import AutoTokenizer

source, output = map(Path, sys.argv[1:])
if output.exists():
    sys.exit("Choose a new output directory.")

save_model = convert.save_model
quantization = OVWeightQuantizationConfig(
    bits=4, sym=True, group_size=128, ratio=1.0, all_layers=True
)


def save_compressed_ir(model, path, compress_to_fp16):
    if Path(path).name == "openvino_model.xml":
        model = nncf.compress_weights(
            model,
            mode=nncf.CompressWeightsMode.INT4_SYM,
            group_size=quantization.group_size,
            ratio=quantization.ratio,
            all_layers=quantization.all_layers,
        )
        model.validate_nodes_and_infer_types()
    save_model(model, path, compress_to_fp16)


convert.save_model = save_compressed_ir
main_export(
    str(source),
    output,
    task="text-generation-with-past",
    device="cpu",
    framework="pt",
    ov_config=OVConfig(quantization_config=quantization),
    convert_tokenizer=False,
    trust_remote_code=False,
    local_files_only=True,
    library_name="transformers",
)

convert.save_model = save_model
tokenizer = AutoTokenizer.from_pretrained(
    source, trust_remote_code=False, local_files_only=True
)
maybe_convert_tokenizers(
    "transformers", output, preprocessors=[tokenizer], task="text-generation-with-past"
)
for artifact in ("model", "tokenizer", "detokenizer"):
    for extension in ("xml", "bin"):
        path = output / f"openvino_{artifact}.{extension}"
        if not path.is_file() or path.stat().st_size == 0:
            sys.exit(f"Missing OpenVINO export {path}")
