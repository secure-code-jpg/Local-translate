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

## CPU resource tuning

The follow-up ran the same fixed Hy-MT2 fixtures in separate untraced processes on the same host. CPU seconds are user plus system time reported by `getrusage`, and RSS is the child process high-water mark. The machine had a two-CPU quota. These are single runs alongside a final-build confirmation.

| CPU configuration | Wall seconds | CPU seconds | Peak RSS (KiB) |
| --- | ---: | ---: | ---: |
| Original OpenVINO defaults | 40.04 | 71.57 | 2,061,956 |
| One stream, two inference threads | 36.78 | 70.03 | 2,062,424 |
| One stream, one inference thread | 36.82 | 36.37 | 2,061,072 |
| One thread with dynamic activation quantization disabled | 55.41 | 55.53 | 2,058,992 |
| One thread with an FP32 inference hint | 39.19 | 39.30 | 2,071,252 |
| Final build with one stream and one thread | 38.95 | 38.63 | 2,065,508 |

The final build spent 46% fewer CPU seconds than the original defaults, with similar elapsed time. The three translation fixtures returned identical text, and cancellation shortened the test from 70 tokens to 5. The canceled request took 437 ms from submission through return. The loaded process still peaked at about 1.97 GiB RSS. OpenVINO's default precision and dynamic activation quantization stayed in place. The one-thread setting applies to CPU inference only. Desktop idle memory, desktop idle CPU and Intel GPU resource use remain unmeasured.

During a separate generation run from the staged payload, Linux reported 1,112,140 KiB of anonymous resident memory and 975,692 KiB of file-backed resident memory in `/proc/PID/status`. These values describe that run's loaded inference process. The future desktop path still needs lazy loading and model release measurements.

## Installed Flatpak CPU

The isolated Flatpak test installation used Freedesktop Platform 25.08, Flatpak 1.16.6 and the standard Bubblewrap and D-Bus proxy. The verifier matched the effective permission context to Wayland and DRI before starting the probe.

The CPU pipeline initialized in 2,901 ms. English → German took 17,998 ms on the first request. German → English took 2,990 ms. The repeated English → German request took 4,138 ms and matched its initial output. The cancellation fixture stopped after 5 of 70 tokens. The OpenVINO GPU leg remained unavailable, so the comparison exited with status 1 after the successful CPU leg.

## Desktop CPU attention comparison

On the same Intel Xeon Platinum 8573C workspace, separate processes translated fixed samples using the same Hy-MT2 INT4 model and OpenVINO 2026.5. Both configurations used one inference thread, one stream and greedy decoding. These timings are one exploratory run per configuration. GPU timing requires a separate hardware run.

| CPU attention | Pipeline initialization | First token, cold process | Warm short first token | Warm short completion |
| --- | ---: | ---: | ---: | ---: |
| v0.1.0 OpenVINO default | 3,217 ms | 22,723 ms | 426 ms | 1,227 ms |
| Stateful SDPA | 2,170 ms | 10,963 ms | 383 ms | 1,220 ms |

The outputs matched across the train fixture, reverse translation, embedded instruction, repeat and short phrase. The SDPA path reduces the cold-start delay on this host. Warm completion still depends on how many tokens the model generates. The desktop benchmark reports the same phases for the installed CPU and Intel GPU implementations. [Run the desktop benchmark](../flatpak/README.md#measure-translation-on-fedora)

The refreshed app's Intel CPU benchmark was also run inside Freedesktop Platform 26.08 while the bundle was compressing. Model initialization took 3,033 ms. The first train translation took 18,516 ms to its first token and 22,903 ms to complete. The warm short phrase took 581 ms to its first token and 2,563 ms to complete. The canceled train translation stopped after 3 of 29 tokens and the next full translation matched the original.

A fresh installation from the portable bundle was benchmarked under Flatpak 1.18.6 after compression finished. Model initialization took 2,316 ms. The first train translation took 13,056 ms to its first token and 16,127 ms to complete after initialization. The warm short phrase took 395 ms to its first token and 1,235 ms to complete. The repeated train fixture completed in 3,541 ms, and cancellation again stopped after 3 of 29 tokens.

## Dutch-to-English CPU thread comparison

The Intel Xeon Platinum 8573C workspace ran four fresh processes in the order one, two, two, one inference threads. Each process used the same INT4 weights, SDPA attention, one stream, and the same Dutch fixtures. The cold row measures generation after model initialization. Warm short rows combine four samples per thread setting. Peak RSS is the median of two process high-water marks.

| Metric | One thread | Two threads |
| --- | ---: | ---: |
| Cold train fixture completion | 14,980 ms | 8,609 ms |
| Warm short first token | 437 ms | 271 ms |
| Warm short completion | 819 ms | 520 ms |
| Peak RSS | 2,037,420 KiB | 2,037,546 KiB |
| Total CPU time per process | 24.55 s | 27.57 s |

Both settings returned identical outputs for these Dutch fixtures. The app selects two inference threads when the process has at least two available CPUs. The Intel GPU path keeps its existing settings.

## Repeating a completed translation

The v0.1.1 worker test used the same Intel Xeon Platinum 8573C and OpenVINO 2026.5. From a loaded model, a fresh Dutch → English request for “Tot morgen.” completed in **431 ms**. Five repeats had a median of **5.1 ms** with identical output. With hardened_malloc loaded, the same test measured **426 ms** and **5.1 ms**. The test polls for completion every 5 ms, so the repeat times include that polling delay.

The repeat path reuses the most recent successful result when the text and both languages match. The same test changed the target to German to verify a new translation, and checked a long request with a repeated paragraph and preserved line breaks.

A follow-up expanded the in-memory cache to four recent results. The same warm CPU fixture took **551 ms** for the first Dutch → English translation. After switching the target to German and back, the cached English result took **5.1 ms**, including the polling interval. The test ran with hardened_malloc.

## Editing a long passage

The Intel Xeon CPU test translated a three-section Dutch passage, changed its middle section, and ran the edited request on the same loaded model with hardened_malloc. Rerunning all three sections took **2,260 ms**. Reusing the two unchanged sections took **491 ms** and returned identical text and paragraph breaks. Reuse applies when the source section and both languages match a recent completed request. A new passage still needs model inference.

## CPU thread scaling check

The Intel Xeon workspace exposed three logical CPUs with a two-CPU quota. Fresh processes used the same INT4 model, SDPA and one stream. Two-thread runs bracketed one three-thread request and one four-thread request. The numbers are elapsed milliseconds. The thread count is a requested limit.

| Requested threads | First train request | Warm train repeat | Warm short request |
| --- | ---: | ---: | ---: |
| 2, median of two runs | 9,166 | 2,352 | 770 |
| 3 | 8,698 | 2,247 | 744 |
| 4 | 8,708 | 2,355 | 772 |

The fixture outputs matched and peak RSS differed by less than 1 MiB. The workspace did not show a consistent warm speed gain under its quota. The app allows up to four available threads, and `LOCAL_TRANSLATE_CPU_THREADS` can set a lower limit. [Commands for hardware comparisons](../flatpak/README.md#measure-translation-on-fedora)

## WordNet loading and lookups

An optimized Rust harness on the same host loaded the pinned WordNet dataset and ran 640 lookups over eight queries per sample. The four runs followed baseline, optimized, optimized, baseline order, with 12 samples per run and the filesystem cache already warm. The median of the load medians went from **49.9 ms to 45.8 ms**. The lookup batch went from **16.7 ms to 13.9 ms**. The result checksums matched across both configurations.
