# Security and privacy

Blab has not had an independent security audit. AI-assisted development is not a substitute for review. It is an early desktop utility, not a hardened security boundary.

Blab reads the microphone only during an active recording, sends that audio to Groq over verified HTTPS, and intentionally writes completed text to your desktop clipboard. Credentials, recordings, partial results, and transcripts live in private files under your user profile. They are not encrypted by Blab. Your desktop clipboard manager may store copies independently.

The app's network client contacts Groq for audio transcription and explicit API-key/model health checks. There is no telemetry, analytics, update ping, or Blab cloud service. Audio requests include the configured model and language options. The TUI's **Privacy & permissions** page links to the GPLv3 source and explains these boundaries; opening the control center does not make network requests or probe the listener.

Blab never executes transcript text as commands. The 0.2.0 candidate attempts a Paste key through an explicitly authorized desktop keyboard portal after clipboard delivery, only when the listener allows it. New recording holds and screen lock invalidate pending paste requests. That can insert text into the focused application; Blab cannot verify which field receives it. Blab does not require root, read raw keyboard devices, or change input-device permissions. Keyboard portal access is approved through the desktop, and its restore token is stored in an owner-only local file. Its hold shortcut uses the desktop portal. HTTP redirects are disabled for credential-bearing API requests. API response bodies and full credentials are excluded from diagnostic logs.

Recordings and transcripts are retained for at least 15 days, including successful audio. The storage ceiling stops new capture instead of deleting protected takes early. Audio is not encrypted; anyone with access to your user or privileged local processes can read it. Filesystem failure, physical storage loss, and audio that never reached disk remain outside the recovery guarantee.

Report suspected vulnerabilities privately to the project maintainer through the hosting platform's private vulnerability-reporting feature when available. Until a public upstream and private contact are established, do not publish exploit details or private data in public issues. Revoke exposed API keys immediately through Groq.

Useful review areas include microphone shutdown, key handling, filesystem permissions and recovery, memory/disk bounds, and desktop portal behavior. Broader Linux/desktop support must be tested separately before being advertised as supported.
