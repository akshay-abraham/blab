# Speed is the feature

Your voice should feel like another key on the keyboard. This is where Blab spends its complexity budget.

## The short trip

```text
hold       → native capture → bounded chunks → Groq, while you keep speaking
release    → finish the tail → join in order → clipboard → worker exits
between    → one listener, asleep until an event arrives
```

## Decisions we made for performance

| Decision | Purpose | Trade-off / limit |
| --- | --- | --- |
| Rust core and native PipeWire recorder | Keep a browser runtime out of dictation | Runtime utilities still need to be installed |
| One event-driven listener thread | Avoid timers and polling at idle | Something must stay alive to receive hold/release events |
| Capture before HTTP initialization, notifications, and metadata flushing | Put the microphone ahead of setup work | End-to-end capture latency still needs a controlled benchmark |
| A worker per recording, exiting afterward | Release active-processing memory after the job | A small process startup cost remains |
| 25-second targets with a 20 ms energy envelope | Find quiet cuts with arithmetic, without another model | Hard cuts remain necessary during continuous speech |
| Sequential uploads while recording | Keep useful work ahead of release without a request burst | A slow network can still build a disk backlog |
| Bounded audio buffers and a disk queue | Keep long speeches from filling RAM | Disk writes are intentional; recovery is worth the I/O |
| Word timestamps and local paragraph formatting | Stitch text without another LLM request | Formatting is heuristic; important text needs review |
| Remote Groq inference | Avoid local model RAM, GPU work, and heat | Internet, provider latency, quotas, and charges apply |
| Fixed current platform helpers | Avoid repeated OS/display-server branching in capture | Broader platform selection is future setup work |
| Native Ratatui cards, waveform, and key hints | Keep the control center visual without an image or browser runtime | All visuals use ordinary terminal cells |
| Event-driven TUI redraws, with a blocking idle event read | Avoid idle timers, animation loops, and image-protocol probes | Task-result polling runs only during an explicitly requested task |
| Separate TUI process; no automatic probes on opening | Keep terminal rendering and diagnostics out of the listener's event loop | Checks and service actions run only when requested |
| Stop capture directly on shortcut release | Avoid an intentional wait before finishing the recording | A brief accidental release ends the take too |
| Cleanup at startup/after work | Avoid a permanent cleanup timer | Expired files can remain until the next activity |

These are deliberate choices, not a claim that every instruction is optimal. Performance patches with reproducible measurements are welcome.

## What we measured

Measured on 2026-11-28, Fedora 45 KDE Plasma Wayland, x86_64. Release build with Rust 1.100.1, optimization level 3 and thin LTO. One local sample, with the shortcut registered and no recording active. These are observations, not universal guarantees.

| Listener measurement | Result |
| --- | --- |
| Resident memory (RSS) | 6560 KiB (6.41 MiB) |
| Proportional memory (PSS) | 4086 KiB (3.99 MiB) |
| Anonymous memory | 556 KiB |
| Threads | 1 |
| User + kernel CPU ticks during 10 seconds | 0 |

Read from `/proc/PID/smaps_rollup` and the process CPU counters in `/proc/PID/stat`. RSS includes shared and file-backed pages; PSS apportions shared pages. The recording/API worker and native recorder exit after use and were absent during this sample.

Measured binary SHA-256: `991bbc5fd31786ce1ed081b5d0f9bab58b3a7755635b9c34bf7e01adae1fbeac`. Later builds can differ.

Audio capture starts before HTTP-client initialization, notifications, and synchronous session-metadata flushing. Chunk boundaries use a 20 ms energy envelope near a 25-second target, searching for a pause from 23 seconds and forcing a boundary at 28 seconds. Completed chunks are transcribed while the user continues speaking.

End-to-end keypress-to-audio latency, release-to-clipboard latency, and recording/upload peak memory still need a controlled benchmark. The requested PipeWire latency is 20 ms; that is not a claim of measured startup latency. The TUI runs in a separate process and uses terminal cells, without an image renderer or image-protocol probes. Its static waveform redraws on interaction, without a permanent animation loop.
