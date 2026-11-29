# Security and privacy

Blab has not had an independent security audit. AI-assisted development and automated tests do not establish an audited security boundary.

The microphone is read during an active take. Audio is sent only to the selected transcription provider. Groq, Sarvam, OpenAI, and remote Ollama endpoints use verified HTTPS; HTTP is allowed only for loopback local servers. Blab does not start or download an inference server. Explicit key/model checks may contact the selected provider without uploading audio. No telemetry, analytics, update ping, or Blab cloud service exists.

Credentials, audio, partial results, provider snapshots, and transcripts live in private local files. Directories/files use 0700/0600. They are **not encrypted by Blab**; your user and privileged local processes can read them. Clipboard delivery intentionally shares text with the desktop; clipboard managers may retain copies independently.

New setups use copy only. Optional automatic paste requests **keyboard-only** desktop portal access, with no screen/pointer access or extra input daemon. The approved restore token stays in a private local file. Disabling paste opens no keyboard-control session. Existing approved settings are preserved on upgrade. New holds and screen lock invalidate pending paste; unknown lock state blocks it. Paste goes to the focused application, and Blab cannot prove which field consumed it.

Hold shortcuts use the desktop portal, a native X11 shortcut grab, or explicit compositor bindings. Blab does not require root, read raw input devices, or change device permissions. X11 itself provides weaker client isolation than Wayland. On sessions without a supported lock-state service, connect `blab stop` to the compositor's lock/suspend hook. [Desktop details](docs/PLATFORMS.md).

Transcripts are never executed as commands or interpolated into shell commands. Credential-bearing requests disable redirects. Endpoint validation rejects embedded credentials, query strings, and fragments. Logs exclude full keys, audio, transcripts, and API response bodies. Opening the TUI makes no network request or automatic desktop probe.

Each take stores its provider/model/language without credentials. Retry uses that original provider, rather than silently uploading old audio to a newly selected engine. Old recordings without a provider snapshot remain Groq recordings. The provider's own data-handling and billing terms still apply.

Successful and failed audio is retained for **at least 15 days** from original recording. The storage ceiling stops new capture instead of evicting protected takes. Device/filesystem failure, power loss, and audio that never reached disk remain outside recovery guarantees. Limits and cleanup reduce resource growth; they do not replace OS-level quotas or encrypted storage.

Native package repositories use signature verification: COPR signs its RPMs, Arch signs packages and the database, and APT verifies signed metadata and package hashes. The [installation guide](docs/PACKAGING.md) checks the Arch/APT key fingerprint and uses a dedicated APT keyring. Keep signature and metadata-expiry checks enabled. Package signatures establish provenance, not an independent code audit.

Report vulnerabilities through the hosting platform's private reporting feature when available; keep exploit details and private data out of public issues. Revoke exposed credentials through the relevant provider immediately. Review areas include microphone shutdown, credential isolation, URL validation, file permissions, recovery bounds, and desktop input permissions.
