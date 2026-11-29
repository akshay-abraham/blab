# Speed is the feature

Voice typing should feel like another key on your keyboard. Here is what we measured, and where the complexity goes.

## Measured RAM

Optimized **0.3.0**, app source `952e7a5`, measured 2026-11-29. Intel i3-4005U, about 3.7 GiB RAM, Fedora 45 / KDE Plasma 6.8.3 / Wayland, Linux 7.3.4, PipeWire 1.6.12. Rust 1.100.1, optimization level 3, thin LTO. New-install copy-only behavior.

| Phase | RSS | PSS |
| --- | --- | --- |
| Idle, 10 seconds | **5.9 MiB** | **4.0 MiB** |
| Active trial 1, sampled peak | 24.2 MiB | 11.9 MiB |
| Active trial 2, sampled peak | 22.9 MiB | 10.9 MiB |
| Active trial 3, sampled peak | 22.7 MiB | 10.7 MiB |

Idle: one process, one thread, **0 observed CPU ticks over 10 seconds**. Active totals include the listener plus recording/API worker and native helpers observed in its cgroup. These are samples from one machine, not universal limits. RSS counts resident shared pages in each process; PSS apportions shared pages and better estimates their combined physical share.

### Method

- Sample `/proc/*/smaps_rollup` and CPU counters every **100 ms** with the standalone [Rust sampler](../tools/memory.rs). It is outside the measured process set.
- Idle uses the real KDE hotkey listener with automatic paste disabled. The owner's approved paste preference was restored afterward.
- Three active takes feed a **33-second public JFK speech sample** through a private PipeWire virtual microphone into the actual optimized worker. Groq Turbo receives real API requests. Each take produces two chunks and a completed transcript; its first result is saved **before release** in all three trials.
- The worker has isolated configuration/state and a private Xvfb/Xsel clipboard. No physical microphone, user clipboard, or real key injection is used. The real KDE listener is included in each active total.
- Active sampling uses listener descendants plus the worker's transient service cgroup, including `pw-record`, `notify-send`, and `xsel` when observed. A helper shorter than 100 ms may be missed. Totals stop when the worker service finishes.
- Shared desktop, PipeWire, Xvfb, network services, test playback, sampler, and any external model server are excluded. They are existing infrastructure or test fixtures, rather than processes launched by Blab. This is a controlled PipeWire/X11-clipboard worker measurement, not a full Wayland clipboard or automatic-paste benchmark.

[Raw CSVs and summary](benchmarks/2026-11-29-v0.3.0/) include exact KiB values, sample counts, process names, chunk counts, and the binary hash. [Public sample source](https://github.com/ggml-org/whisper.cpp/blob/master/samples/jfk.wav). API time, long/offline workloads, local model-server RAM, and a matched comparison with other apps need separate measurements.

To sample your own listener:

```sh
rustc --edition 2024 -O tools/memory.rs -o /tmp/blab-memory
/tmp/blab-memory 10 /tmp/blab-idle.csv "$(systemctl --user show blab.service --property=MainPID --value)"
```

For active totals, supply the worker PID too or its cgroup `cgroup.procs` file as the optional fourth argument. Do not report listener-only memory as active app memory.

## The short trip

```text
hold     → native capture → bounded chunks → provider, while you keep speaking
release  → finish tail → join in order → clipboard → optional paste → exit
between  → one listener, asleep until an event arrives
```

## Decisions for speed

| Decision | Purpose and limit |
| --- | --- |
| Rust and native tools | No browser/webview runtime; capture and clipboard helpers remain real dependencies. |
| One event-driven listener thread | No idle polling, recorder, API worker, TUI, or model loaded by Blab. |
| Separate worker per take | Release active memory after work; process startup still has a cost. |
| Capture before HTTP setup and notifications | Put the mic first after key/configuration/storage checks. Startup latency still needs a controlled benchmark. |
| Pause-aware 25s targets | Cheap 20ms energy windows, quiet search from 23s, hard cut at 28s. No VAD model. |
| Transcribe during capture | Work ahead of release; a slow network can still create a disk backlog. |
| Bounded buffers and disk journal | Long speeches need not fill RAM; disk writes protect recovery. |
| Append transcript progress | Avoid rereading the entire take after every chunk; rebuild once for retry. |
| Timestamp overlap where available | Merge boundaries locally. OpenAI/Ollama use adjacent chunks when word timing is unavailable. |
| Saved desktop adapters | Setup chooses audio, shortcuts, clipboard, startup; recording does not repeatedly detect the distribution. |
| Copy-only default | No keyboard-control session or permission flow unless paste is enabled. |
| Separate event-driven Ratatui control center | Native cells and static waveform; no image decoder, browser, idle animation, or automatic network probes. |
| 5 ms release grace (next update) | A tiny release/repress keeps the same recording. No idle timer; screen lock and explicit stop bypass the grace. Published 0.3.0 stops on release immediately. |
| Cleanup on activity | No idle housekeeping timer; expired files may remain until the next activity. |

The code is one Rust binary with separate process roles and on-demand clients. It is not a dynamic plugin loader. Local model servers run separately and can keep their own models in RAM.

Cargo installation and the published native package recipes use optimized release builds. The measurements above describe the exact sampled binary and configuration, not a separate benchmark of every package channel or desktop. [Installation methods](PACKAGING.md).

Requested PipeWire latency is 20 ms; that is not a measured keypress-to-audio time. End-to-end startup, completion, automatic paste, and adverse-network latency still need controlled benchmarks. Reproducible performance patches are welcome.
