# Engines for your yapping

Choose an engine during onboarding or in **Settings → Provider**. Groq is recommended by default. The other adapters ship in 0.3.0 and are marked experimental until live testing establishes what works. Switching installation methods does not change the available providers.

| Provider | Default | Credentials | Notes |
| --- | --- | --- | --- |
| Groq | `whisper-large-v3-turbo` | `GROQ_API_KEY` | Live audio tested; word timestamps and overlap |
| Ollama · experimental | Choose an installed audio model | Optional `OLLAMA_API_KEY` | Audio-capable server required; HTTP allowed on localhost, remote servers require HTTPS |
| Sarvam · experimental | `saaras:v4` | `SARVAM_API_KEY` | Native-script languages, word timestamps; REST clips stay below 30 seconds |
| OpenAI · experimental | `gpt-transcribe` | `OPENAI_API_KEY` | Current transcription endpoint; API billing is separate from ChatGPT |

Change model names and the local-server URL in Settings. Blab never downloads a model or starts an inference server. An ordinary chat-only Ollama model cannot transcribe audio. Local server/model RAM is additional to Blab's own memory.

Cloud-only users do not need local-model packages or a running model server. Guided whisper.cpp installation, model selection and automatic connection are the [next local-model milestone](ROADMAP.md#next-feature-whispercpp-adapters); no whisper.cpp or Parakeet runtime is bundled or set up by 0.3.0.

## Keys and onboarding

Get a [Groq key](https://console.groq.com/keys) for its free tier. Limits apply; it is not an unlimited service. Groq is the inference company, not Elon Musk's Grok. Groq's NVIDIA arrangement is a non-exclusive licensing agreement; its announcement says the company remains independent.

Cloud-key entry can be skipped. The listener can start, but trying to record without that provider's key shows a notification and keeps the microphone off. Add the key from the control center when ready.

Keys live in private local files. Adding/removing one provider's keys preserves the others. A random eligible key is selected per request; rejection/cooldown affects that key. The UI exposes adding, removing, importing, and checking keys, without presenting scheduling as a feature.

Health checks never upload audio silently. Groq/OpenAI/Ollama can check model access; Sarvam has no validation-only path implemented here, so its health report says saved but unverified until a transcription is tried.

## Chunking and retries

Capture uses pause-aware targets around 25 seconds. Groq and Sarvam request word timestamps and retain a short overlap. Providers without word timing use adjacent chunks so merging does not guess away deliberately repeated speech. Check boundary quality on long continuous speech.

Each recording saves its provider/model/language configuration without credentials. Retry uses that saved provider rather than silently sending old audio to whichever provider is currently selected. Pre-0.3 recordings remain Groq recordings. Successful chunks are reused and the partial transcript is rebuilt in order.

## Validation

Request schemas, authentication isolation, timestamp normalization, and failure handling have local mock coverage. Groq also has live-audio evidence. Other providers need real account/model/language tests before their support-matrix entries are checked.

References: [Groq speech](https://console.groq.com/docs/speech-to-text), [free-tier limits](https://console.groq.com/docs/rate-limits), [Groq/NVIDIA announcement](https://groq.com/newsroom/groq-and-nvidia-enter-non-exclusive-inference-technology-licensing-agreement-to-accelerate-ai-inference-at-global-scale), [Ollama audio API](https://docs.ollama.com/api/openai-compatibility), [Sarvam STT](https://docs.sarvam.ai/api-reference/speech-to-text/transcribe), [OpenAI transcription](https://developers.openai.com/api/docs/guides/speech-to-text).
