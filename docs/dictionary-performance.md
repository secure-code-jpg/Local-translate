# Dictionary and text performance

Measured on 2026-12-12 on the [baseline host](performance.md#scope-and-host).
The comparison uses Step 4 (`155678b`) and Step 5 with the same prepared
WordNet 2025 files. Each of 41 pairs ran in two fresh processes with warm
filesystem caches. The starting revision alternated between pairs. Each
binary used the same test module compiled with Rust 1.100.1, edition 2024,
`rustc -O --test`, in isolation from the window and translation engine.

[Raw results](dictionary-results.jsonl) contain nanoseconds and KiB. The
table gives median / nearest-rank p95. The first lookup is “train” after
open. Memory is Linux proportional set size for the whole test process
immediately after that lookup, before preparing the benchmark inputs.
All timing rows below memory are totals for 1,000 operations each.

| Measurement | Step 4 | Step 5 |
| --- | ---: | ---: |
| WordNet open, ms | 71.748 / 101.154 | 59.019 / 82.025 |
| First lookup, µs | 52.816 / 119.263 | 80.198 / 205.857 |
| Process PSS, MiB | 26.946 / 26.966 | 7.256 / 7.271 |
| Repeat, ms | 18.557 / 20.774 | 0.025 / 0.162 |
| Distinct valid nouns, ms | 7.622 / 8.998 | 7.272 / 10.059 |
| Unknown words, ms | 1.723 / 2.499 | 0.921 / 1.281 |
| Distinct inflections, ms | 7.135 / 8.511 | 6.501 / 8.355 |
| Repeated inflections, ms | 32.897 / 40.022 | 0.598 / 1.332 |
| Long and malformed, ms | 1.168 / 1.679 | 0.111 / 0.219 |
| Prefix typing, ms | 6.495 / 8.693 | 1.050 / 1.292 |

The first lookup now pays for positional reads and owned result strings.
Its median increased by 27 µs and one run took 4.90 ms. The p95 for
1,000 different nouns also increased. Median open time fell by 12.7 ms
and process PSS fell by 73%. Repeat timings measure dictionary calls.
The UI already retained the last displayed search in Step 4.

## Workloads and correctness

- Repeat uses the first word. The valid sample selects 1,000 evenly
  spaced noun lemmas. Unknown words use 1,000 distinct numbered misses.
  Inflections use the first 1,000 sorted unique noun exceptions, then
  ten common forms cycled 100 times to measure reuse.
- Invalid inputs include a 512-byte key, a 60,000-byte Unicode string,
  an embedded NUL, separators alone and a replacement character.
  Separate tests reject invalid UTF-8, oversized and truncated records,
  bad member references, counts and offsets.
- Prefix typing cycles through ten prefixes and edits of “ice cream”,
  requesting both suggestions and meanings for each. This test runs
  every query without UI coalescing.
- An independent comparison serialized the ordered suggestions and each
  sense's part of speech, lemma, definition, examples, synonyms and
  antonyms. Across 131,104 distinct queries covering all indexed lemmas,
  exception keys and extra Unicode and phrase cases, the two 35,314,880-byte
  outputs were identical. Their SHA-256 was
  `6823b9b75b2cbdf35c4011122bf440e7dcbfff3facfb25851f04e731ca4f2bd6`.

## Search controls and translation text

Five release runs drove egui keyboard events with no inter-key delay.
Each run typed “ice cream” or “German” 50 times with backspaces between
repetitions. Median frame time and the median of per-run p95 values were
37 / 282 µs for the dictionary (891 frames) and 66 / 282 µs for the
language picker (594 frames). These measure input processing and layout.
They exclude presentation and time waiting for a background result. The
dictionary test waits for the correct final entry and both tests exercise
50,000-character pastes.

Filtering the 31 built-in languages already compares borrowed byte windows
without allocating. A 64-character cap bounds the filter. The source and
dictionary editors keep at most one character beyond their respective
numeric limits so an oversized paste still triggers validation. The
workers enforce byte limits. The translation worker now rejects oversized
text before trimming it.

Segmentation already uses borrowed slices and UTF-8 boundaries. With four
recent results and at most 20,000 input bytes per request, the existing
range comparisons avoid storing duplicate source segments. The engine,
history size and 60-second model timeout are unchanged. Tests exercise
exact byte reconstruction, edited passage reuse, cancellation and
maximum-length input during language changes.

## Reproduction

Prepare WordNet using `tools/prepare-wordnet.sh`. From the repository root,
run the following for the current revision. For the isolated comparison,
compile each revision's dictionary module alongside the same
`src/dictionary/benchmark.rs` test module, declaring it in Step 4 too.
Each invocation of the test binary is one sample.

~~~sh
cargo test --locked --release dictionary::benchmark::workload -- --ignored --nocapture
cargo test --locked --release rapid_ -- --ignored --nocapture --test-threads=1
~~~
