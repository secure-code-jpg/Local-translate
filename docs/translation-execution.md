# Translation execution

[Step 1 baseline](performance.md) · [Step 2 measurements](translation-execution.jsonl)

## What changed

- **Model reuse.** The worker can add the missing leg of a route through
  English or use either leg directly. A helper holds at most two models.
  For example, Dutch → English can add English → German for Dutch → German.
  Switching back can reuse Dutch → English immediately. Both models stay
  resident until an incompatible request, an interrupted exchange, a
  failure or worker shutdown. A switch to German → English still requires a
  fresh helper. This trades the memory of the second model for fast switching.
- **Startup.** Node reads the first model while the WebAssembly worker starts.
  Model data, shortlist and vocabulary reads overlap within one direction.
  A file buffer covering its entire backing array no longer needs a slice
  copy. The library still clones worker messages and copies data into
  aligned WebAssembly memory.
- **Requests.** Rust sends both language codes, one bounded segment and its
  terminator in one write operation. The v2 argument prevents a stale helper
  from interpreting the route as text. Node passes a plain text request to
  Bergamot. Its pivot API keeps intermediate English inside the engine.
  Rust validates each reply and moves the first output string into the result.
- **Reuse after edits.** The four-entry history now lets a standalone
  translation serve as a segment in a longer passage and vice versa.
  Reuse requires identical source bytes and the same direction. Rust keeps
  the original segmentation and separators, checks aggregate limits and
  scans for reserved markers across joins. Fully cached passages bypass
  helper selection. Only a cache miss needs a progress snapshot before
  inference. The UI polls the latest update on repaint.
- **Stop.** The UI keeps the last partial text. The job shuts down a duplicate
  handle to the active socket to interrupt a blocked exchange. The worker
  unregisters that handle before reusing the socket and discards an interrupted
  helper. A late cancellation on a completed job cannot interrupt a later
  request. The 30-second segment deadline and timeout checks remain in place.

## Measurements

The same Linux VM, Rust release profile, model files and test fixtures as
Step 1 were used on 2026-12-12. The tables show **milliseconds** unless
labeled otherwise. P95 is the slowest of five trials by nearest rank.
Step 1 and Step 2 were run separately. These small samples on a shared VM
are sensitive to scheduling. Desktop rendering was unavailable.

Switch and cancellation timings refer to the **destination** route. In
the raw data these appear in the opposite route's row. Memory covers
the Rust and Node processes before switching. Direct memory figures
therefore describe a direct-only process, not a retained two-model helper.
Idle is the three-second window following the first translation.

### Dutch → English

| Operation | Step 1 median | Step 2 median | Step 2 p95 |
| --- | ---: | ---: | ---: |
| First, cold files | 1,533.6 | 1,420.7 | 2,388.7 |
| First, warm files | 1,287.6 | 1,165.3 | 1,218.7 |
| New short sentence | 53.7 | 60.8 | 89.4 |
| 500 bytes | 342.9 | 351.5 | 595.7 |
| 5,000 bytes | 3,224.0 | 3,162.1 | 4,058.8 |
| 20,000 bytes | 12,522.7 | 12,397.1 | 16,847.0 |
| 20,000 bytes repeated | 0.611 | 0.389 | 10.1 |
| 20,000 bytes with one edit | 1,218.8 | 1,203.7 | 1,638.8 |
| Switch **to** this route | 1,448.3 | 42.4 | 51.3 |
| Cancel on this route | 82.7 | 47.0 | 61.3 |
| Words/s at 20,000 bytes | 287.5 | 290.4 | 315.6 |
| Active peak PSS (MiB) | 562.9 | 492.0 | 504.9 |
| Idle peak PSS (MiB) | 526.3 | 462.9 | 464.4 |
| Active CPU (%) | 105.0 | 104.5 | 105.3 |

### Dutch → English → German

| Operation | Step 1 median | Step 2 median | Step 2 p95 |
| --- | ---: | ---: | ---: |
| First, cold files | 2,112.7 | 1,796.4 | 2,925.4 |
| First, warm files | 1,839.0 | 1,572.6 | 2,698.7 |
| New short sentence | 64.0 | 73.1 | 91.5 |
| 500 bytes | 711.4 | 729.0 | 973.7 |
| 5,000 bytes | 6,581.2 | 7,566.2 | 8,623.9 |
| 20,000 bytes | 25,265.1 | 25,830.1 | 27,247.1 |
| 20,000 bytes repeated | 0.221 | 0.263 | 2.9 |
| 20,000 bytes with one edit | 2,407.2 | 2,270.9 | 2,921.2 |
| Switch **to** this route | 2,388.3 | 1,512.6 | 1,826.0 |
| Cancel on this route | 92.0 | 51.8 | 125.9 |
| Words/s at 20,000 bytes | 142.5 | 139.4 | 154.3 |
| Active peak PSS (MiB) | 785.5 | 743.4 | 763.7 |
| Idle peak PSS (MiB) | 739.3 | 699.5 | 705.0 |
| Active CPU (%) | 103.9 | 104.0 | 104.2 |

### Interpretation

The clearest improvements were switching to a loaded direct leg (97% lower
median latency), adding a second leg (37% lower) and acknowledging Stop
(43–44% lower). One cancellation still took 126 ms. In a separate helper
probe, 100 alternating route changes after both models had loaded kept
sampled RSS within 698–723 MiB at 20-switch intervals. This is a spot check
of the retained two-model cost.

Fresh inference remained the main cost. Maximum-length throughput changed
by about +1% direct and −2% via English. The 5,000-byte pivot median rose
from 6.58 to 7.57 seconds. The short sentence after three seconds of idle
also took longer in this series. The changes do not establish a general
speedup for new text on a warm route.

### Warm helper comparison

Two additional probes compared Step 1 and Step 2 over Unix sockets, without
the Rust cache, UI or procfs sampler. Each helper translated the first
train sentence, 15 different short sentences and a 1,999-byte passage.
The first probe alternated which helper ran first over six trials per route,
waiting three seconds after the initial sentence. Median short latencies
were 32.2 → 37.4 ms direct and 62.4 → 65.2 ms via English. The first
request medians were 1,097 → 1,115 ms and 1,843 → 1,851 ms respectively.
This separate run did not reproduce the first-request gains in the release
series.

The second probe kept both helpers warm, sent requests sequentially and
alternated which helper translated each prompt first. Both helpers and
the driver shared one logical CPU. Each of the VM's three CPUs ran two
passes, giving 90 paired short prompts and six paired long prompts per
route. CPU affinity was used only in this probe.

| Route and input | Old median (ms) | New median (ms) | Median paired change (ms) |
| --- | ---: | ---: | ---: |
| Direct short | 43.68 | 48.99 | +0.39 |
| Direct 1,999 bytes | 1,379.25 | 1,411.15 | +9.99 |
| Via English short | 77.07 | 77.35 | +2.98 |
| Via English 1,999 bytes | 2,701.26 | 2,752.27 | −24.09 |

Paired change is the median of individual new minus old timings. Warm
short requests showed a small slowdown in this comparison. The size of
the difference varied with the test setup. No batching or added inference
parallelism was retained.

## Verification

- All 16 release regression tests passed, including comparisons between
  fresh and reused workers, cancellation, incremental reuse, punctuation
  changes and the existing Escape behavior.
- All 400 old/new helper output comparisons were byte-identical. The two
  timing probes contributed 204 and 192 comparisons. Four more checked
  English and Dutch input translated to Japanese and Chinese, including
  the separate source and target vocabularies. This checks equivalence
  on the fixtures, not linguistic accuracy. The known doubled “See you
  tomorrow.” for “Tot morgen.” remained in the CPU smoke test.
- Mismatched helper versions, malformed headers, embedded NUL, an oversized
  segment and a third model in the same helper were rejected.

## Alternatives evaluated

- A probe translated four independent 1,999-byte segments serially and
  then in pairs with Bergamot's internal cache disabled. Serial versus
  paired times were 4.83 versus 4.91 seconds direct and 9.50 versus 9.07
  seconds via English. This single trial gave mixed results. Pairing would
  also delay partial output and change the per-segment timeout boundary.
  The app keeps one segment in flight.
- The worker uses one blocking Bergamot service. Linux thread counters
  showed one primary inference thread alongside V8 and file I/O workers.
  A second inference worker would require another WebAssembly instance
  and model allocation. The release runs used about one CPU during
  translation. No extra inference threads or runtime flags were added.
- Lowering the V8 Wasm tiering budget to 1,000,000, 100,000 or 10,000
  increased median first-response time in three direct trials per setting.
  The packaged runtime defaults remain in effect.
- Bergamot’s internal sentence cache can accelerate repeats. Its
  [upstream lookup](https://github.com/browsermt/bergamot-translator/blob/main/src/translator/request.cpp)
  uses a token hash. The existing Rust cache verifies the exact source
  and language pair, so the helper keeps the internal cache disabled.

## Reproduction

Use the [baseline procedure](performance.md#how-to-reproduce) after refreshing
the helper with `tools/prepare-firefox.sh`. Compare the same cache state,
hardware and inputs. Use each revision's own helper and binary together.
Run the regular tests and the model-backed regression tests separately
from timing runs to avoid competition for CPU.

```sh
cargo test --locked --release -- --include-ignored --skip translation::benchmark::baseline --test-threads=1
```
