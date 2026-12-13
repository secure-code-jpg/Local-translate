# Plain Translate performance

## Step 6 release comparison

Measured 2026-12-13. The comparison covers the [Step 1 baseline](#step-1-baseline)
through [15b5e71](https://github.com/secure-code-jpg/Local-translate/commit/15b5e71e4fb03471f2c6b9fcf414e7f8383c3da968423c842d4f4e15db99b5d4).
The [profile comparison](#choosing-the-release-profile) isolates compiler
settings on Step 5. Other changes below reflect the entire series.

| Metric | Before | After | Improvement |
| --- | ---: | ---: | ---: |
| Startup, warm first Wayland buffer commit, software Vulkan | 127.0 ms | 123.9 ms | 2.5% faster |
| First translation, cold files | 1,533.6 ms | 1,088.2 ms | 29.0% faster |
| Warm translation, new short sentence | 53.7 ms | 60.2 ms | 12.1% slower |
| Translation throughput, 20,000 bytes | 287.5 words/s | 318.5 words/s | 10.8% higher |
| Idle CPU, focused editor, one core | 2.85% | 0.0125% | 99.6% lower |
| Idle memory, models resident, aggregate PSS | 526.3 MiB | 415.9 MiB | 21.0% lower |
| Peak memory, median active aggregate PSS | 562.9 MiB | 458.5 MiB | 18.5% lower |
| Dictionary lookup, same word cached | 22.34 µs | 0.477 µs | 97.9% faster |
| Installed Rust executable | 18,114,680 B | 16,016,912 B | 11.6% smaller |
| Installed app files | 2,215,536,828 B | 2,213,438,252 B | 0.095% smaller |
| Standalone Flatpak | 1,406,373,744 B | 1,406,429,344 B | 0.004% larger |
| GitHub Actions, dispatch to completion | 27m 45s | 29m 40s | 6.9% longer |

Translation and memory rows are Dutch → English medians. Memory includes
the headless Rust and Node processes. Idle memory here is the first three
seconds after translation. It is separate from the 60-second model release.
The desktop rows use a controlled software renderer. Hardware Vulkan
startup, physical input and presentation latency remain unmeasured.

### What improved and what missed the targets

- First translation improved 29% direct and 25% via English with cold
  files. Direct idle and peak memory reached their targets. The pivot
  reduced resident idle PSS by 18.7% and active peak PSS by 15.8%.
  Cancellation p95 was 44.0 ms direct and 49.8 ms via English. No idle
  frames were submitted during the focused window test.
- The 20–40% startup goal was not demonstrated. The warm headless
  launch proxy improved 10.6%, and software Wayland results overlapped.
  Repeat the [desktop procedure](#completing-the-desktop-baseline) on
  Intel hardware before changing the rendering path.
- Warm translation missed the 15–30% goal. New short sentences took
  6.5 ms longer direct and 11.7 ms longer via English. Exact repeats of
  the maximum direct input also rose from 0.61 to 2.28 ms. Long inputs
  improved, but 20,000 bytes still took 11.3 or 23.3 seconds. Measure
  inference, socket exchange and scheduling separately on the same host
  before changing batching. Compiler settings alone have limited leverage
  on the external Wasm engine.
- Repeating a dictionary query is well below 10 ms. The first warm-file
  lookup after open increased from 0.054 to 0.089 ms. Opening WordNet
  still costs 59.6 ms with warm files, outside the lookup timing.
- All 26 selected release checks passed. Original and final helpers
  returned identical bytes for 32 fixtures across eight directions,
  including pivot, Unicode, multiline and split-vocabulary cases. This
  does not establish universal quality parity. The existing duplicate
  sentence for “Tot morgen.” remains reproducible.

### Installed Flatpak and build costs

[Original workflow](https://github.com/secure-code-jpg/Local-translate/actions/runs/48961465016)
and [final workflow](https://github.com/secure-code-jpg/Local-translate/actions/runs/49043975082).
The default profile job also installed the original artifact to measure
its stripped executable. Bundle size excludes the GitHub artifact ZIP.
Installed size uses `du -sb` on the deployed files, excluding shared
Freedesktop runtimes.

GitHub installed the final bundle on an Ubuntu 24.04 runner with the
26.08 platform already present. The permission comparison passed with
only Wayland and DRI. The workflow checked the installed model hashes,
runtime files and dictionary. Under `flatpak run --unshare=network`,
Dutch → English preserved 14:35, Dutch → German returned “Wo ist der
Bahnhof?” and WordNet resolved “mice” to a definition of “mouse”.
These are installed CLI checks. The runner did not exercise every
language or open a hardware-rendered window.

| Workflow phase | Original | Final |
| --- | ---: | ---: |
| Tools, verified downloads, release build and staging | 323 s | 189 s |
| Export, repository work and bundle creation | 1,324 s | 1,473 s |
| Install and offline checks | absent | 100 s |
| Artifact upload | 8 s | 8 s |

The final compile took 187.42 s while other tasks ran. Export took 158 s.
Bundle creation alone took 1,315 s, about 74% of the full run. The original
workflow combined export and bundling. The [previous Step 5 run](https://github.com/secure-code-jpg/Local-translate/actions/runs/49019445661)
took 29m 09s without the new installation test. Single runs on different
workers are insufficient to attribute a compression slowdown to these
changes. Keep the installation check. Profile the standalone bundle
compression stage across multiple runs before adding a cache.

Allocated space on the final runner from `du -sB1` was 1,018,593,280 B
for Cargo target, 2,223,616,000 B for assets and another 174,182,400 B
for staging after counting hard links once. Flatpak Builder state, build
and repository occupied 2,215,137,280, 2,221,670,400 and 1,504,366,592 B
in a separate measurement. These snapshots exclude platform installation
and do not establish peak workspace usage. The original run did not log
comparable disk snapshots. Offline assets dominate total size. The final
bundle grew by 55,600 B despite the smaller executable.

### Choosing the release profile

[Profile experiment on b24d25f](https://github.com/secure-code-jpg/Local-translate/actions/runs/49043421505)
and [individual samples](release-profiles.jsonl). Seven separate four-vCPU
Ubuntu 24.04 runners, Rust 1.100.1, locked dependencies fetched first, fresh
target directories. Each row changes only the named setting from Cargo's
release defaults except the last. Build time is one offline release build
per runner. Max RSS is the largest build process reported by GNU time,
not the sum of parallel compiler processes. Bytes refer to the executable
before Flatpak Builder runs. All runtime columns are median milliseconds.
Each runner started the CPU benchmark three times with a fresh Node
process and uncontrolled filesystem cache. The two times are the first
Dutch → English translation and the next new sentence. Five separate
release test invocations measured first layout, WordNet opening and
1,000 distinct valid lookups. These runner timings are separate from the
local five-round suite.

| Setting | Build s | Bytes | Build RSS MiB | First / next | Layout | WordNet open | 1,000 lookups |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Default, opt-level 3 | 150.77 | 24,921,856 | 878.9 | 505 / 17 | 1.640 | 33.61 | 4.96 |
| opt-level 2 | 156.17 | 25,091,808 | 899.8 | 515 / 17 | 1.650 | 34.01 | 6.39 |
| opt-level s | 131.79 | 24,343,120 | 870.5 | 514 / 17 | 1.848 | 51.80 | 6.61 |
| Thin LTO | 174.83 | 24,122,080 | 886.5 | 659 / 21 | 1.680 | 44.00 | 5.42 |
| One codegen unit | 154.07 | 19,756,096 | 1031.1 | 516 / 17 | 1.615 | 34.37 | 6.53 |
| Strip symbols | 154.32 | 18,153,368 | 889.5 | 497 / 18 | 1.429 | 35.28 | 4.67 |
| **3, Thin LTO, one unit, strip symbols** | **140.81** | **16,016,016** | **1049.2** | **500 / 17** | **1.309** | **33.20** | **4.98** |

The combined settings produced the smallest executable (35.7% smaller)
and the fastest median layout. Compilation used about 170 MiB more peak
RSS per largest process. The release target directory fell from
1,039,204,993 to 1,006,175,295 apparent bytes. The size-oriented profile
built quickly but took longer to open WordNet. Level 2 saved no space.
Stripping alone was a good fallback where compiler memory is limited.
Runner variation matters, especially for the Thin LTO row. Rust flags
do not compile Node or Bergamot. The matrix gives no reliable evidence
of faster inference or consistently shorter builds. All 21 direct smoke
runs returned the same three strings.

### Dependency and packaging audit

- Inspected the locked x86_64-unknown-linux-gnu tree with
  `cargo tree --locked -e features` and `cargo tree --locked -d`.
  Both direct dependencies are used. eframe supplies the UI and wgpu
  configures the Vulkan adapter. The active graph excludes X11 and
  glutin even though the cross-platform lock contains their entries.
  The vendored egui-winit patch keeps Wayland clipboard support. Keep
  system and fallback fonts, accessibility and clipboard behavior.
- winit and smithay-clipboard require different smithay-client-toolkit,
  calloop and calloop-wayland-source versions. Other parallel versions
  include rustix/linux-raw-sys, hashbrown, rustc-hash, miniz_oxide,
  thiserror and syn. The GPU, PNG, Wayland and macro dependencies have
  different version requirements. Repeated host/target builds of the
  same version also appear in the tree. No forced substitutions or
  lockfile surgery.
- The Node archive contributes the executable and its license. Bergamot
  uses the worker directly, so the unused 30,661-byte generic wrapper is
  omitted. Retain the worker, Wasm, package metadata, pinned archive
  hashes, both runtime licenses, WordNet attribution and data. Include the
  project and vendored egui-winit licenses. Only the four parts of speech
  are extracted. The unused index.sense previously occupied roughly
  6.2 MiB locally and was already excluded from the bundle.
- All 182 model files and 60 directions remain. Nine reverse-direction
  vocabularies reuse verified content during preparation. Both paths are
  independently checked. OSTree already deduplicates identical objects.
  On a clean runner, staging hard-links immutable model files instead of
  making a second copy. Local staging keeps independent files. Only the
  explicit payload enters the build, excluding archives, Cargo outputs
  other than the executable, tests and scratch directories.
- Compile while installing the SDK and downloading verified resources.
  Strip the ELFs during packaging without exporting an unused debug
  extension. The original app bundle was already stripped. Skip refreshing
  the store catalogue for standalone bundles. Repository publishers still
  need that step.
- Reuse local downloads only after SHA-256 verification. A persistent
  runner cache of the entire model set would transfer gigabytes, require
  revalidation and compete with compilation. Original downloads took about
  a minute and now overlap compilation. Avoid sharing executable target
  directories or extracted build scripts across jobs. If fetch time becomes
  significant, measure a cache of Cargo registry archives keyed by the
  lockfile and target, with Cargo checksum validation on restore.

### Full release results

Same [host](#scope-and-host), [inputs and measurement boundaries](#boundaries-and-inputs)
as Step 1. Five fresh processes per case and cache state. Each cell gives
**median / p95** (the maximum of five). Changes include Steps 2–6 and run
variation. One noisy trial can dominate p95. See the [original](performance.jsonl)
and [final](performance-final.jsonl) samples. The direct route is Dutch →
English. The pivot is Dutch → English → German. Timings start at request
submission without advance preparation. Switch and cancellation are attributed
to the destination, recorded in the other route's row.

| Request, ms | Direct before | Direct after | Pivot before | Pivot after |
| --- | ---: | ---: | ---: | ---: |
| First, cold files | 1,533.6 / 3,511.5 | 1,088.2 / 1,509.8 | 2,112.7 / 2,467.9 | 1,583.2 / 1,721.5 |
| First, warm files | 1,287.6 / 1,931.1 | 935.8 / 1,442.1 | 1,839.0 / 2,314.1 | 1,445.6 / 1,926.7 |
| New short sentence | 53.7 / 62.0 | 60.2 / 65.4 | 64.0 / 73.8 | 75.7 / 92.3 |
| 500 bytes | 342.9 / 407.3 | 310.7 / 335.5 | 711.4 / 766.7 | 706.8 / 731.3 |
| 5,000 bytes | 3,224.0 / 3,351.4 | 2,868.5 / 3,003.4 | 6,581.2 / 7,030.9 | 6,227.2 / 6,334.0 |
| 20,000 bytes | 12,522.7 / 14,192.1 | 11,302.6 / 12,169.5 | 25,265.1 / 28,665.6 | 23,310.0 / 23,681.1 |
| Exact repeat of maximum | 0.611 / 3.119 | 2.284 / 3.432 | 0.221 / 3.115 | 0.238 / 0.326 |
| One edit to maximum | 1,218.8 / 1,328.4 | 1,162.5 / 1,178.0 | 2,407.2 / 2,702.2 | 2,252.4 / 2,311.3 |
| Switch to route | 1,448.3 / 2,287.4 | 38.6 / 42.3 | 2,388.3 / 3,224.7 | 1,101.5 / 1,284.9 |
| Cancel on route | 82.7 / 93.4 | 35.6 / 44.0 | 92.0 / 113.6 | 37.4 / 49.8 |

| Source words/s, median | Direct before | Direct after | Pivot before | Pivot after |
| --- | ---: | ---: | ---: | ---: |
| 500 bytes | 262.5 | 289.6 | 126.5 | 127.3 |
| 5,000 bytes | 279.2 | 313.8 | 136.8 | 144.5 |
| 20,000 bytes | 287.5 | 318.5 | 142.5 | 154.4 |

| Headless operation, ms | Cold before | Cold after | Warm before | Warm after |
| --- | ---: | ---: | ---: | ---: |
| Test process to layout | 11.238 / 19.045 | 10.642 / 18.541 | 5.583 / 6.197 | 4.991 / 6.150 |
| First layout | 2.835 / 10.832 | 3.250 / 7.197 | 2.479 / 2.817 | 2.033 / 2.842 |
| Second layout | 0.103 / 0.127 | 0.079 / 0.154 | 0.089 / 0.127 | 0.087 / 0.119 |
| Open WordNet | 104.440 / 150.696 | 90.936 / 116.645 | 74.952 / 78.920 | 59.598 / 81.589 |
| First lookup | 0.061 / 0.093 | 0.108 / 0.117 | 0.054 / 0.063 | 0.089 / 0.100 |
| Repeat lookup | 0.021938 / 0.027841 | 0.000487 / 0.000606 | 0.022339 / 0.029486 | 0.000477 / 0.000713 |
| Inflected lookup | 0.026 / 0.032 | 0.031 / 0.032 | 0.026 / 0.029 | 0.024 / 0.031 |
| Unknown word | 0.013 / 0.015 | 0.006 / 0.007 | 0.013 / 0.016 | 0.005 / 0.006 |

Warm files, combined Rust and Node processes. RSS and PSS are sampled
peaks within each phase, in MiB. CPU is averaged over the phase with one
logical core at 100%. Idle covers the first three seconds with models loaded.

| Route and phase | CPU % before | CPU % after | RSS before | RSS after | PSS before | PSS after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Direct loading | — | — | 530.1 / 531.2 | 417.2 / 419.4 | 526.3 / 527.4 | 413.4 / 415.6 |
| Direct idle | 0.00 / 1.03 | 0.33 / 0.34 | 530.0 / 531.5 | 419.7 / 421.0 | 526.3 / 527.8 | 415.9 / 417.2 |
| Direct active | 104.98 / 105.64 | 104.72 / 105.22 | 566.7 / 572.5 | 462.3 / 464.1 | 562.9 / 568.7 | 458.5 / 460.3 |
| Pivot loading | — | — | 744.5 / 749.3 | 603.8 / 608.4 | 740.7 / 745.5 | 600.0 / 604.6 |
| Pivot idle | 0.00 / 0.68 | 0.00 / 0.00 | 743.1 / 747.4 | 604.6 / 608.5 | 739.3 / 743.6 | 600.8 / 604.7 |
| Pivot active | 103.88 / 104.28 | 103.41 / 104.08 | 789.3 / 801.3 | 665.1 / 667.1 | 785.5 / 797.6 | 661.3 / 663.3 |

| Storage reads through first result, MiB | Cold before | Cold after | Warm before | Warm after |
| --- | ---: | ---: | ---: | ---: |
| Layout | 8.8 / 8.8 | 6.1 / 6.1 | 0.0 / 0.0 | 0.0 / 0.0 |
| Dictionary | 24.2 / 24.2 | 24.2 / 24.2 | 0.0 / 0.0 | 0.0 / 0.0 |
| Direct | 136.8 / 136.8 | 136.8 / 136.8 | 0.0 / 0.0 | 0.0 / 0.0 |
| Pivot | 171.8 / 171.8 | 171.8 / 171.8 | 0.0 / 0.0 | 0.0 / 0.0 |

### Wayland startup and responsiveness

[Raw Wayland samples](release-wayland.jsonl). The original desktop
baseline lacked a hardware adapter. For this supplementary comparison,
disposable builds of 6988eb4 and 15b5e71 used Mesa Lavapipe on the
same headless Weston setup as the [UI measurements](ui-responsiveness.md).
Only those copies selected a CPU adapter and injected focus and events.
The shipping hardware Vulkan selector remains unchanged.

The launcher timed from process creation through the first Wayland
surface commit with a non-null buffer, acceptance of a synthetic space
in the focused editor on the second input pass, and the following
buffer commit. A space avoids preloading a model. The test includes
client tracing overhead and excludes actual presentation and keyboard
delivery. Cold or warm applies only to the executable page cache,
using the baseline eviction and read procedure. Shared libraries,
compositor and shader caches can stay hot. The first four launches
(one per condition) primed the setup. The following five rounds alternated
revision order. Values are median / p95 in ms.

| Event | Cold before | Cold after | Warm before | Warm after |
| --- | ---: | ---: | ---: | ---: |
| First buffer commit | 124.5 / 145.5 | 125.2 / 137.5 | 127.0 / 139.5 | 123.9 / 152.9 |
| First edit accepted | 135.7 / 156.6 | 135.7 / 148.6 | 137.7 / 151.0 | 134.6 / 163.5 |
| Commit after edit | 144.1 / 167.4 | 144.0 / 155.8 | 147.6 / 163.8 | 144.8 / 173.4 |

For idle, the focused empty editor settled for seven seconds. In the
next 61 seconds, per-thread Linux schedstat CPU time fell from 1,738.5 ms
to 7.6 ms. UI passes and surface commits both fell from 122 to zero.
Voluntary context switches fell from 2,603 to 122, with none on the
final UI thread. This is a wakeup proxy. One run per version cannot
predict power consumption on Intel integrated graphics.

### Stress and post-idle reload

The [memory stress procedure](model-memory.md#reproduce) completed 100
translations, 50 target changes, 50 dictionary round trips, three
maximum requests and 50 cancellations. [Final checkpoints](release-memory.jsonl)
showed a 701.9 MiB peak RSS and 698.0 MiB peak PSS across the process
tree. PSS stabilized around 429 MiB during the first 100 requests,
672 MiB during switching and 682 MiB during dictionary round trips.
The maximum requests reached 697.0, 697.6 and 698.0 MiB. Each cancellation
checkpoint returned to 12.5 MiB. None of the 52 observed helpers
survived shutdown. There was no sustained growth across repeated cycles
in this run. This is a bounded stress test, not a long-term leak guarantee.

The idle timeout remains **60 seconds**. After a pivot request, PSS
fell from 613.3 MiB to 12.5 MiB at 63 seconds. A cached repeat needed
no helper. The next uncached Dutch → English request took 1.157 s and
reached 425.6 MiB RSS and 421.8 MiB PSS at the restart checkpoint.
The process tree used approximately 1.74 CPU-seconds, about 1.5 cores
on average. CPU is the Linux tick difference between the cached and
restarted checkpoints. It includes checkpoint overhead. This single
observation includes first inference and is separate from the five
fresh-process measurements.

## Step 1 baseline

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
