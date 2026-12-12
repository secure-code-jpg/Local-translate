# Model memory and stress testing

Measured on 2026-12-12 against [Step 2, f3426fc](https://github.com/secure-code-jpg/Local-translate/commit/f3426fc036cba771304db5a97678d0a4b25d982d8f8c182df497e94636f617c9).
Both revisions used the same stress harness, locked release profile, verified
models and bundled Node 24.22.3 on the [baseline host](performance.md#scope-and-host).
The dictionary and translator views ran in headless egui. There was no
Wayland session or hardware Vulkan adapter, so native window and GPU
allocations are outside these numbers.

## Process tree measurements

After 63 seconds idle, aggregate PSS fell from **720.2 MiB to 32.5 MiB**.
An exact repeat returned the same output with no helper. The next uncached
request started one new helper. The table shows MiB at each checkpoint.
The peak row uses the highest sample across all phases.

| Checkpoint | Step 2 RSS | Step 2 PSS | Step 3 RSS | Step 3 PSS |
| --- | ---: | ---: | ---: | ---: |
| Sampled peak | 753.3 | 749.5 | 734.9 | 731.1 |
| 100 translations | 450.5 | 446.7 | 448.0 | 444.2 |
| 50 target changes | 688.9 | 685.1 | 689.6 | 685.8 |
| 100 tab switches | 718.2 | 714.4 | 718.4 | 714.6 |
| Third maximum-length passage | 730.2 | 726.5 | 734.9 | 731.1 |
| 50th cancellation | 33.8 | 33.1 | 33.3 | 32.5 |
| New two-model translation | 729.2 | 725.4 | 634.8 | 631.0 |
| 63 seconds idle | 724.0 | 720.2 | 33.3 | 32.5 |
| Exact repeat after idle | 724.0 | 720.2 | 33.3 | 32.5 |
| Next uncached direct request | 724.2 | 720.4 | 450.6 | 446.7 |
| Worker dropped | 33.8 | 33.0 | 33.3 | 32.5 |

Memory during sustained translation was similar. The sampled peak PSS fell
by 18.4 MiB, but the third maximum-length passage used 4.6 MiB more at its
checkpoint. Most of the benefit comes from releasing unused models.

The updated build used one helper across the initial 100 translations,
50 target changes and three large requests. At each ten-cancellation
checkpoint the Rust process had three open descriptors and no live helper.
PSS stayed at 32.5 MiB across those five checkpoints. No concurrent helpers
were observed and none of the 52 sampled helper PIDs survived shutdown.
The run showed no continuing growth across cancellation cycles. It cannot
rule out smaller leaks over longer sessions.

## Ownership and lifetime

- **Model loading.** Rust sends language codes and text over the existing
  private socket. It holds no model bytes. Node reads the required files
  directly into dedicated typed arrays with the same 128 MiB per-file limit
  as preparation. The pinned Bergamot 0.4.9 proxy cloned these arrays.
  Passing their backing stores to the same worker via a transfer list
  detaches them from the sender. Bergamot still copies into aligned Wasm
  memory. The worker can release the temporary arrays through normal runtime
  collection. A future Bergamot upgrade needs to check the worker message
  format and transfer tests.
- **Routes.** Initial typing still preloads only the selected route. One
  model serves a direct translation, two serve a translation via English.
  Compatible changes reuse the existing helper. Incompatible changes drop
  and reap it before starting another. A second loaded leg stays available
  while active because deleting a model does not shrink Wasm linear memory.
- **Idle policy.** The Rust worker releases the helper after 60 seconds
  waiting for another request. The timeout does not run during inference.
  This interval is an engineering choice to retain quick switches during
  editing and reclaim memory during longer pauses. A cache miss after expiry
  pays startup latency. When no helper is loaded, the channel blocks without
  periodic wakeups. Cancellation during an exchange still drops the helper.
- **Rust history.** Four results retain up to 20,000 bytes of source and
  128 KiB of output each, about 590 KiB total logical text, plus spare
  capacity and segment ranges. Reuse stores offsets into existing strings.
  The editor, visible output and single pending progress update have their own
  buffers. The first translated segment becomes the output allocation.
  The engine reuses its buffered socket reader. Retaining another pool of
  temporary buffers was not justified by this footprint.
- **Dictionary.** WordNet stays lazy until the first Dictionary view.
  The index is reused across tab changes. Its 135,282 validated row offsets
  fit within 32 bits because each file is limited to 32 MiB. The immutable
  offset tables now occupy 541,128 bytes, half the previous x86-64 element
  storage, with no spare vector capacity. Record validation is unchanged.
  In five isolated warm-file runs per version, median dictionary process
  PSS fell from 28.59 to 28.06 MiB.

## Independent probes

A three-way startup probe compared cloning, shared buffers and transferring
ownership. Transfer used the least memory on both routes. A follow-up with
the final implementation compared three fresh helpers per route and revision.
Median helper PSS immediately after the first short translation was
457.8 → 414.0 MiB direct and 697.5 → 604.8 MiB via English. This is a
different workload from the long-lived process tree above. Timing of
automatic collection and retained Wasm pages can change later readings.

A diagnostic run sampled the worker’s exported Wasm memory view and
process memory while alternating 500 numbered Dutch inputs between
English and German. Wasm linear memory reached 522.6 MiB after the first
direct inference and 1,056.25 MiB after the second model was used. This
is the addressable size, only part of which was resident. Helper PSS at
50-request intervals ranged from 676.1 to 679.2 MiB. The helper had 22
open descriptors at every checkpoint. No manual collection, custom
allocator or unsafe memory mapping was used.

The old and new helpers returned identical bytes for 32 short fixtures
across Dutch → English, Dutch → German, English ↔ German and English
or Dutch → Japanese or Chinese. The last two targets use separate source
and target vocabularies. This checks output parity on those cases. The original smoke
test still duplicated “See you tomorrow.” for “Tot morgen.”

## Reproduce

Prepare the assets as described in the [build instructions](../README.md).
Use the release test executable printed by Cargo in place of PATH_TO_TEST_BINARY.

```sh
cargo test --locked --release --no-run
python3 -B tools/memory.py PATH_TO_TEST_BINARY > memory.jsonl
```

The test completes 100 consecutive unique Dutch → English translations,
50 target changes between German and English, 50 round trips between the
dictionary and translator views and three distinct 20,000-byte passages.
Each of 50 additional requests is canceled after a nonempty partial result.
The test then translates through English, waits 63 seconds, checks the
cached result byte for byte, submits an uncached request and drops the worker.

The Linux sampler reads `smaps_rollup` at roughly 50 ms intervals and at
progress boundaries. It sums Rust and Node memory, including their threads.
RSS counts shared pages in each process. PSS apportions them. Peaks can miss
brief spikes. Samples racing with process creation or exit may be skipped.
The sampler checks for overlapping and surviving helpers. The
[raw checkpoint data](model-memory.jsonl) is in KiB. Each peak covers
the interval since the preceding checkpoint. The table uses one
completed stress run per revision. An interrupted attempt was discarded
when procfs became temporarily unreadable during a helper transition.
Small differences should be treated cautiously.
