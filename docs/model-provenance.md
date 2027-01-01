# Model and dataset provenance

| Input | Pin and integrity |
| --- | --- |
| Tencent Hy-MT2-1.8B | Revision `2518b5470cae9c6752518a7b2d2cdbebcde2e622`. The official safetensors file is 4,077,072,784 bytes with SHA-256 `29e9117a44c79f81857613601968ff482d8a23c2d6736a1710bba9e5ca4762e5`. |
| OpenVINO native runtime | Official OpenVINO GenAI 2026.5.0.0 Ubuntu 24.04 x86-64 archive. SHA-256 `1c2e87919b5206625ad9d34230743ffd67cea48f0f1e1c46d8838b3a15bc6185`. |
| Open English WordNet 2025 | Standard-edition WNDB at `https://en-word.net/downloads/english-wordnet-2025.zip`. Observed SHA-256 `38b16326159f51853626b7d24a44c453fa88ab33f06fce5ec8fc5996d1c2be93`. |
| Open English WordNet 2026 | Standard-edition WNDB at `https://en-word.net/static/english-wordnet-2026.zip`. Observed SHA-256 `8a53511788bc8c93192bb4abb27a9a0bc257cebe09bfece2a1f6b364d350fb20`. |

[Pinned Tencent files](https://huggingface.co/tencent/Hy-MT2-1.8B/tree/2518b5470cae9c6752518a7b2d2cdbebcde2e622) · [OpenVINO supported architectures](https://github.com/openvinotoolkit/openvino.genai/blob/2026.5.0.0/site/docs/supported-models/_components/llm-models-table/models.ts#L452) · [Open English WordNet downloads](https://en-word.net/downloads)

The pinned model uses the built-in Transformers `HunYuanDenseV1ForCausalLM` architecture and has no `auto_map`. Conversion staged weights, tokenizer, template, config and license data. Model repository Python and training scripts were excluded. The build used local files, `trust_remote_code=False`, and disabled the converter's telemetry.

Optimum Intel 2.3.0 supports Hy-MT2. The CLI's two-stage conversion ran out of scratch disk when serializing the floating-point graph. The in-memory export applies NNCF 3.5.0 symmetric INT4 compression to OpenVINO's stateful text-generation IR with group size 128, ratio 1.0, and all eligible layers. NNCF reported 225 INT4 layers plus one floating-point layer. The quantized weight file was 924,018,864 bytes. The tokenizer and detokenizer were exported separately with OpenVINO Tokenizers 2026.5.0.0. The converter dependencies and steps are recorded in the [probe build instructions](../feasibility/README.md).

The original chat template wraps a single user message with Hunyuan's trained control tokens. OpenVINO GenAI enables `apply_chat_template` by default and applies it in the stateful pipeline when a tokenizer template is present. The Rust probe supplies a single plain-text translation instruction per call, with explicit source and target names. Its output uses OpenVINO's detokenizer. Language-wide accuracy, instruction adherence and control-token handling across arbitrary inputs require separate validation. [Tencent translation instructions](https://huggingface.co/tencent/Hy-MT2-1.8B/blob/2518b5470cae9c6752518a7b2d2cdbebcde2e622/README.md#hy-mt2-translation-task-instruction-examples-chinese-english-comparison) · [GenAI template path](https://github.com/openvinotoolkit/openvino.genai/blob/2026.5.0.0/src/cpp/src/llm/pipeline_stateful.cpp#L182-L196)

The pinned WordNet archive contains the four WNDB data files, indexes, sense index and the four exception files. The Dictionary tab reads the published WNDB lemma indexes, data files and exception tables directly. The preparation script verifies the archive SHA-256 and copies the upstream notices alongside the extracted data.
