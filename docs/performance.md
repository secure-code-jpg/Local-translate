# Plain Translate performance baseline

Measured 2026-12-12 against [6988eb4](https://github.com/secure-code-jpg/Local-translate/commit/6988eb421f9b2d145a9f731a6f641b49e914beee5296689fbfda4063c5c61f26).
This covers Firefox CPU translation and Open English WordNet 2025. The older
[prototype measurements](benchmarks.md) used a different engine.

## Scope and host

- Debian 13, Linux 6.18.64 x86-64 on KVM, Xeon Platinum 8573C, three visible
  vCPUs, two CPUs of cgroup quota, 8 GiB cgroup memory limit, overlay filesystem.
- Rust 1.100.1, Cargo release profile with the locked dependencies, Node 24.22.3,
  Bergamot Translator 0.4.9, Python 3.12.14. Local workloads used the verified
  nl-en, en-de and de-en assets. The package measurements cover all 60 directions.
- No Wayland session or hardware Vulkan adapter was available. **Cold and warm
  window startup, time to interactive, desktop idle CPU and full GUI memory are
  unmeasured.** The app requires an integrated or discrete Vulkan GPU. The
  headless measurements below exclude compositor, surface, GPU and presentation
  costs. The hardware selector and production code were unchanged.

## Measurements

Five independent rounds per condition. Values separated by a slash are
**median / p95**. With five samples the nearest-rank p95 is the maximum.
Treat it as the slowest observed run, with limited evidence about the tail.
[Raw measurements](performance.jsonl) include each run and the resource counters.

### Translation latency in milliseconds

| Request | Dutch → English | Dutch → English → German |
| --- | ---: | ---: |
| First, cold files | 1,533.6 / 3,511.5 | 2,112.7 / 2,467.9 |
| First, warm files | 1,287.6 / 1,931.1 | 1,839.0 / 2,314.1 |
| New short sentence | 53.7 / 62.0 | 64.0 / 73.8 |
| 500 bytes | 342.9 / 407.3 | 711.4 / 766.7 |
| 5,000 bytes | 3,224.0 / 3,351.4 | 6,581.2 / 7,030.9 |
| 20,000 bytes | 12,522.7 / 14,192.1 | 25,265.1 / 28,665.6 |
| Exact repeat of maximum input | 0.611 / 3.119 | 0.221 / 3.115 |
| One edit to maximum input | 1,218.8 / 1,328.4 | 2,407.2 / 2,702.2 |
| First result after switching **to** this route | 1,448.3 / 2,287.4 | 2,388.3 / 3,224.7 |
| Cancellation on this route | 82.7 / 93.4 | 92.0 / 113.6 |

### Median throughput in source words per second

| Input | Dutch → English | Dutch → English → German |
| --- | ---: | ---: |
| 500 bytes | 262.5 | 126.5 |
| 5,000 bytes | 279.2 | 136.8 |
| 20,000 bytes | 287.5 | 142.5 |

### Headless launch and dictionary latency in milliseconds

| Operation | Cold files | Warm files |
| --- | ---: | ---: |
| Test process to first layout | 11.238 / 19.045 | 5.583 / 6.197 |
| Context and first layout only | 2.835 / 10.832 | 2.479 / 2.817 |
| Second layout | 0.103 / 0.127 | 0.089 / 0.127 |
| Open WordNet | 104.440 / 150.696 | 74.952 / 78.920 |
| First lookup | 0.061 / 0.093 | 0.054 / 0.063 |
| Repeat lookup | 0.022 / 0.028 | 0.022 / 0.029 |
| Inflected lookup | 0.026 / 0.032 | 0.026 / 0.029 |
| Unknown word | 0.013 / 0.015 | 0.013 / 0.016 |

### CPU and memory of the headless process tree

Warm-file runs. Memory columns summarize each phase’s peak in MiB.
CPU is the average percent of one logical CPU during the phase, summarized
across runs. One tick in the three-second idle window is about 0.34%.

| Route and phase | CPU % | RSS MiB | PSS MiB |
| --- | ---: | ---: | ---: |
| Direct loading | — | 530.1 / 531.2 | 526.3 / 527.4 |
| Direct idle | 0.00 / 1.03 | 530.0 / 531.5 | 526.3 / 527.8 |
| Direct active | 104.98 / 105.64 | 566.7 / 572.5 | 562.9 / 568.7 |
| Via English loading | — | 744.5 / 749.3 | 740.7 / 745.5 |
| Via English idle | 0.00 / 0.68 | 743.1 / 747.4 | 739.3 / 743.6 |
| Via English active | 103.88 / 104.28 | 789.3 / 801.3 | 785.5 / 797.6 |

### Storage reads in MiB

| Workload | Cold files | Warm files |
| --- | ---: | ---: |
| Layout | 8.8 / 8.8 | 0.0 / 0.0 |
| Dictionary | 24.2 / 24.2 | 0.0 / 0.0 |
| Direct | 136.8 / 136.8 | 0.0 / 0.0 |
| Pivot | 171.8 / 171.8 | 0.0 / 0.0 |

## Ranked bottlenecks

1. **New long translations.** The 20,000-byte passage takes seconds even
   with warm models. Going through English roughly doubles elapsed time.
   The worker consumes about one logical CPU. Profile the time inside
   Bergamot versus segment exchange before changing scheduling. The exact
   repeat and one-segment edit show how much work reuse already avoids.
2. **First translation and language switches.** Changing the pair drops
   the existing Node process. First results still take over a second with
   warm files, compared with tens of milliseconds for the next new short
   sentence. Separate Node startup, Wasm initialization, model loading and
   first inference in the next profile. These timings combine all four.
3. **Resident model memory.** After one translation the idle process tree
   retains more than 500 MiB PSS. Two-model routes retain roughly another
   200 MiB. Increasing the number of loaded pairs could be expensive even
   when CPU use is low. The packaged Firefox directory also accounts for
   98% of installed file bytes.
4. **Cancellation.** Worker acknowledgment can exceed 100 ms. The Rust
   socket read timeout is 50 ms, and the failure path drops the pipeline,
   kills Node and waits for it. Measure the wait and teardown separately.
5. **Dictionary opening.** Building the index takes tens of milliseconds.
   Individual lookups here take under 0.1 ms. Opening is a higher priority
   than optimizing these lookups.

These rankings cover measured paths only. Rendering and desktop startup
remain unranked. No optimization was applied.

### Output quality observation

The original release `--benchmark cpu` smoke check returned “See you tomorrow.
See you tomorrow.” for “Tot morgen.” in one run. Preserve this as a separate
quality check. The timings above verify completion and identical repeat
output, but do not evaluate translation quality.

## Flatpak footprint

The [release build](https://github.com/secure-code-jpg/Local-translate/actions/runs/48961465016)
was [measured on an isolated Ubuntu runner](https://github.com/secure-code-jpg/Local-translate/actions/runs/48966514076).
The runner unpacked the artifact, ran `stat` on the bundle, installed it with
`flatpak install --user --no-deps --no-related --bundle` and used `du -sb`
on the deployed files. These are apparent sizes, excluding shared runtime,
OSTree repository overhead and other installations.

| Item | Bytes |
| --- | ---: |
| Plain-Translate-x86_64.flatpak | 1,406,373,744 |
| Installed files | 2,215,536,828 |
| Firefox directory including Node, models and Bergamot | 2,171,997,989 |
| Node executable within that directory | 108,731,336 |
| WordNet | 25,413,200 |

## How to reproduce

From the repository root on Linux, prepare the assets and build once. Use the
exact executable path printed by Cargo in place of the example placeholder.

```sh
tools/prepare-wordnet.sh
tools/prepare-firefox.sh
cargo test --locked --release --no-run
python3 tools/baseline.py PATH_TO_TEST_BINARY --rounds 5 > baseline.jsonl
```

Skip preparation if the verified resources are already present. Keep the system
otherwise idle. The original `--benchmark cpu` is a quick engine check that
bypasses the application's request cache. The test-only suite exercises the
real worker. Each JSON line records one fresh test process. Compare the same
case, cache state and metric across rounds. Latencies are milliseconds,
throughputs are source words per second, memory is KiB, I/O is bytes.

### Boundaries and inputs

- **Cache state.** Before each cold trial the driver requests eviction with
  `POSIX_FADV_DONTNEED` on the relevant files only. It reads them before each
  warm trial. Layout targets the test executable, dictionary targets WordNet,
  and translation targets Node, Bergamot, the helper and model files. This is
  advisory guest page-cache control. Host caches and shared libraries can stay
  hot. Compare `read_bytes` to check effectiveness. A warm file cache still
  starts with a new worker and empty result cache.
- **Startup proxy.** Launch measures from before spawning the release test
  binary until Python receives the first layout timing. Layout itself measures
  egui context and Translator creation through the first 920 × 620 headless
  layout, then one more layout on the same context. This includes neither
  eframe window construction nor a test of input delivery.
- **Translation.** The app normally prepares a pair when text changes.
  The test starts timing at worker submission without advance preparation.
  The Rust worker accepts up to 20,000 UTF-8 bytes, trims the input, checks
  four recent results and splits long text into segments up to 2,048 bytes.
  A Unix socket carries one segment at a time to the Node process.
  Its Bergamot WebAssembly worker loads one direct model or two models
  for a route through English. The first request includes this work. Timing
  ends when the test observes the terminal job update, with a 1 ms requested
  polling sleep (100 µs for repeats and after cancellation). Sub-millisecond cache timings are sensitive to scheduling.
- **Fixtures.** First request and switch use “De volgende trein vertrekt om
  14:35.” The next short request uses “Waar is het station?” Longer inputs
  use 10, 100 or 400 lines of “De trein naar Utrecht vertrekt nu van spoor
  NNNN.” plus LF. Disjoint increasing numbers prevent accidental segment hits.
  The final LF counts toward the input limit and is trimmed by the worker.
  Throughput counts whitespace-separated input words, including numbers.
  These synthetic sentences control for length and do not represent all prose.
- **Reuse and switching.** Repeat checks identical output on the maximum
  input. Edit replaces 3200 with 8900 without changing segment boundaries.
  Switch times a request to the opposite destination through its first result,
  including old engine teardown. Cancel measures from signaling after the first
  nonempty partial update on another 400-line passage to worker acknowledgment
  on the switched pair. The UI can display stopped status earlier.
- **Dictionary.** The Dictionary tab loads WordNet on a background thread,
  retains the four indexed parts of speech and caches the current search.
  Tests isolate synchronous index opening and individual lookups for train,
  train again, children and a missing word. They exclude UI suggestion,
  formatting and cached display costs.
- **Resources.** Python samples Linux procfs approximately every 50 ms
  and at output boundaries. The sampler identifies Node by its parent PID. Summed Rust and Node user + system ticks measure
  CPU (100% = one logical CPU). Threads including the Wasm worker are counted
  within their processes. Summed RSS can double count shared pages. PSS
  apportions them. Phase peaks are sampled maxima and may miss brief spikes.
  Idle spans three seconds after the first translation. Active spans the
  warm short request through the edit, before the pair switch. Loading I/O
  includes process startup through the first result. `rchar` includes logical
  reads such as socket traffic. `read_bytes` is kernel-accounted storage I/O.

### Completing the desktop baseline

On a supported Wayland desktop record GPU, driver, compositor, display scale
and refresh rate. Repeat launch from a fresh process with cold and then warm
files. Timestamp process start, first presented window and first visible
response to a scripted focus and keystroke. Record at least 60 seconds of
idle CPU and process-tree RSS/PSS before typing and after a translation,
and collect process-tree I/O counters before and after the first model load.
Keep these results separate from the headless series.
