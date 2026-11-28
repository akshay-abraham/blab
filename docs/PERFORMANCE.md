# Performance notes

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

End-to-end keypress-to-audio latency, release-to-clipboard latency, and recording/upload peak memory still need a controlled benchmark. The requested PipeWire latency is 20 ms; that is not a claim of measured startup latency. The TUI renders its SVG only in setup and does not probe or read terminal input to detect image support.
