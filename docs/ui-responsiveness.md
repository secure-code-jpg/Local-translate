# UI responsiveness and idle usage

The measurements below are historical Vulkan-build results. The CPU-only Wayland backend requires a fresh idle, input-latency and resource comparison before these figures can be used for the new build.

## Idle window

Measured on 2026-12-12 against Step 3 (`32c9b7d`) using the [baseline
host](performance.md#scope-and-host) and locked release builds. No hardware
GPU was available. Disposable benchmark builds selected Mesa Lavapipe
25.0.7 on a headless Weston 14 Wayland compositor at 920 × 620. The shipping
build still requires hardware Vulkan. The benchmark supplied keyboard focus
to the source editor and counted calls to the app's UI method. The editor
was empty and no model was running. These numbers include CPU rendering.

| Focused editor after seven seconds to settle | Step 3 | Step 4 |
| --- | ---: | ---: |
| Idle observation | 61.003 s | 61.010 s |
| Process CPU time | 1,995.8 ms | 12.5 ms |
| Mean CPU, one logical core = 100% | 3.27% | 0.021% |
| UI passes | 122 | 0 |
| Wayland surface commits | 122 | 0 |
| UI thread voluntary switches | 711 | 0 |
| All threads, voluntary switches | 2,703 | 122 |

CPU time is the sum of per-thread runtime deltas from Linux
`/proc/PID/task/TID/schedstat`. Voluntary context switches from each
thread's `status` are a proxy for wakeups. In the updated run, only the
`blocking-1` thread woke regularly. A separate syscall trace showed a
500 ms futex timeout matching the blocking pool in the AccessKit/zbus
dependency chain. Accessibility remains enabled. The UI thread slept.
The surface counts come from client-side Wayland protocol traces.

The unfocused baseline already committed zero frames in 61 seconds.
With focus, the caret now stops blinking after five seconds without
input and stays visible. Input restores the usual blink. No new timer
is needed. After a separate short translation the model helper exited
at the existing 60-second idle timeout. During the following 61 seconds
only the blocking pool ran, consuming 4.8 ms of CPU.

## Input while translating

Run from the repository root after preparing the Firefox models.

~~~sh
cargo test --release --locked ui::translator::benchmark::responsiveness -- --ignored --nocapture
~~~

The test starts a real 20,000-byte Dutch to English translation. It drives
60 egui frames from 540 to 894 points wide, six points per step, with
16 ms between frames. After partial output arrives, it types one character,
checks that stale output disappears, and performs 50 Swap clicks. Each
odd-numbered click interrupts a newly started request. The final short
translation must succeed on the original route.

Each row reports the median of three runs. The comparison uses the same
Step 4 code with the text layout width fixed to the available width on
every pass. Timings cover egui event handling and layout. They exclude
GPU presentation, compositor latency and the interval between frames.

| Operation | Without width reuse | With width reuse |
| --- | ---: | ---: |
| Resize pass, median | 6.71 ms | 0.31 ms |
| Resize pass, p95 | 20.29 ms | 17.14 ms |
| Edit after first partial result | 0.59 ms | 0.70 ms |
| Swap click, median across 50 clicks | 0.12 ms | 0.12 ms |
| Swap click, p95 | 0.31 ms | 0.40 ms |

When every paragraph fits, a single wrap width lets egui reuse its cached
layout as the window changes size. The panels retain only two width
estimates. Each layout checks the actual intrinsic width and falls back
to wrapping as needed. Long lines still require reflow. The slowest
updated resize pass was 35.84 ms, so a 60 Hz frame budget is not guaranteed.
A regression test compares rows and styling with a standard multiline
editor across narrow and wide sizes, mixed scripts and edits.

## Event loop and worker lifetime

- Eframe already waits for input or a scheduled repaint. The app leaves
  surface, texture and font lifetime to eframe and egui. No per-frame
  GPU setup or idle render loop was found.
- Eframe skips painting hidden windows and uses a logic-only pass if
  the Wayland compositor withholds a requested frame. The app never
  requests painting while hidden. A hidden translator leaves its latest
  update pending, which coalesces subsequent notifications. Desktop
  minimization and physical GPU frame pacing still need a hardware run.
- WordNet loads off the UI thread. The dictionary reuses the last lookup.
  Clicking a suggestion restores focus and sets an empty selection at the
  end of the new text, using character offsets.
- A worker publishes the first partial output immediately and subsequent
  partials at most once per 500 ms (2 Hz). Final results bypass the limit.
  The reply socket blocks until data, shutdown or the original 30-second
  segment deadline. Cancellation shuts down the active exchange.
- In three Wayland runs the app received a close command on the first
  partial result of a 20,000-byte translation. The process exited in
  64, 64 and 117 ms. None of the recorded Node child PIDs survived.
