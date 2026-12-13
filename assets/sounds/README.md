# Feedback sounds

The three user-supplied cues are prepared as 48 kHz, mono, signed 16-bit PCM WAV.
They require no MP3 decoder or FFmpeg at runtime. The original durations and fades
are retained; the filenames describe the source assets, not an extra stop event.

| Asset | Event |
| --- | --- |
| `enter_voice_mode.wav` | Microphone samples have started arriving |
| `exit_voice_mode.wav` | Transcript has reached the clipboard |
| `disconnected.wav` | A detected error, once per failure episode |

`tool_approval_needed` is intentionally unused. The listener materializes the
bundled WAVs in its private runtime directory once at startup, then invokes only
one bounded playback helper at a time. Recording and clipboard delivery never
wait for playback. See `docs/GUIDE.md` for settings and hardware limitations.
