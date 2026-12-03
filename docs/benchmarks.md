# Phase 1 inference measurements

Measured on 2026-12-03 in an x86-64 Debian 13 cloud workspace. OpenVINO reported Intel Xeon Platinum 8573C, and the workspace had a two-CPU quota and an 8 GiB cgroup memory limit. OpenVINO CPU plugin build was `2026.5.0-23836-f36b4c17f38-releases/2026/5`. The table records a single release-mode probe run traced for network syscalls. The measurements are feasibility observations.

- The pipeline initialized in **3,887 ms**, measured separately from generation.
- Each request used greedy decoding with one beam and a 128-token cap.
- Latency is elapsed time around `LlmPipeline::generate`. The remaining timing metrics come from OpenVINO's per-request performance data.

| Fixed fixture | Elapsed | First token | Generated tokens | OpenVINO throughput |
| --- | ---: | ---: | ---: | ---: |
| English → German, first request | 20,171 ms | 15,171 ms | 29 | 5.60 tokens/s |
| German → English | 2,899 ms | 906 ms | 16 | 7.53 tokens/s |
| English → German, embedded instruction | 3,505 ms | 600 ms | 24 | 7.92 tokens/s |
| English → German, repeat after cancellation | 4,494 ms | 630 ms | 29 | 7.25 tokens/s |

Both directions preserved 14:35 and the two tickets in the fixture. The embedded instruction produced a German sentence, including “Ananas”. The cancellation fixture generated 70 tokens without cancellation and 5 tokens with cancellation. OpenVINO called back twice, including a stream cleanup callback. The repeated translation matched its initial output exactly.

The CPU samples ran after `GPU.0` returned a no-supported-device error. No network syscalls were observed in the traced process or children. The comparison exited with status 1 because the GPU leg did not run. Intel GPU throughput, GPU memory and a CPU/GPU speed comparison remain unmeasured.

A second host run from the exact Flatpak staging payload exited successfully in CPU-only mode. Its model load took 2,939 ms. The child process peaked at 2,063,520 KiB RSS as reported by `getrusage`. Its cancellation and repeated-request checks also passed. This run exercised the staged layout outside the Flatpak sandbox.
