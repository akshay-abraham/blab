# Launch notes

Planning notes, checked 2026-11-29. 0.3.0 is published; review the README and wording before the next announcement. No social posts or newsletter submissions have been sent.

## Before the next announcement

- [ ] Review the TUI wording together. Use short, specific messages that explain what happened or what to do.
- [ ] Rewrite the README together. Keep installation easy to find and retain the measured-memory source.
- [ ] Release that wording update with the existing features.
- [ ] Record a short hold, speak, release, paste demonstration with no credentials or private speech visible.
- [x] Verify 0.3.0 publication: Cargo, GitHub, Fedora 44/45 COPR builds, signed Arch/APT metadata and provenance.
- [ ] Recheck the [install commands](PACKAGING.md) and linked feeds immediately before the announcement.
- [ ] Link the testing checklist and issue form. Ask for exact desktop/session reports.

## Where to share

| Channel | Purpose | Preparation |
| --- | --- | --- |
| [r/linuxapps](https://www.reddit.com/r/linuxapps/) | Linux users trying the app | First Reddit candidate. Check current rules/flair in the logged-in UI; the rules did not render fully during this research. |
| [Rust Forum announcements](https://users.rust-lang.org/c/announcements/6) | Rust contributors and implementation feedback | Describe the process separation, measured memory and open testing work. The forum explicitly provides a project-announcement category. |
| [Show HN](https://news.ycombinator.com/showhn.html) | Broader technical feedback | Share the runnable project, a demo, installation and its API-key requirement. Write the post yourself: HN prohibits generated text. |
| [Fedora Discussion](https://discussion.fedoraproject.org/) / [KDE Discuss](https://discuss.kde.org/) | Testers for desktop integration | Frame this as a community testing request in an appropriate category; check local posting rules. Blab is an independent project. |
| Mastodon | A short demo and a request for Linux testers | Use your existing account and relevant Linux/Rust/FOSS tags; follow that instance's rules. |

Start with a small number of communities where you can answer questions. Tailor each post to its audience.

## What the post needs

- Your reason for building it, in your own words.
- What happens: hold a shortcut, speak, release, copy/paste.
- Linux-only, Rust application, GPLv3; cloud transcription goes to the selected provider.
- Groq is the default. Extra provider and desktop combinations have experimental or untested status where documented.
- Idle/active RAM figures with the exact measurement link and scope. There is no matched competitor benchmark yet.
- A direct install/repository link and one request: test your configuration, update the checklist, report bugs.

Installation order: Cargo (recommended), DNF/COPR, Arch, APT. The latter two carry a small experimental label. Link the signed-repository setup rather than suggesting an unconfigured `pacman` or `apt` can find Blab. Extra provider labels belong beside those providers, not beside the app name.

whisper.cpp installation/adapters are the next milestone, not a current feature. No models or inference runtimes are bundled with the default app. The README and UI text remain for our joint review; this document is a fact list, not a finished social post.

## Later option: This Week in Rust

A concrete contributor task could fit its Call for Participation section. Its current rules require a public, clearly scoped issue and contribution instructions; generic Project/Tooling Update PR submissions are not accepted. It also declines LLM-written articles. Prepare a specific task first and follow the current submission route.

Sources: [Rust categories](https://users.rust-lang.org/categories), [Show HN](https://news.ycombinator.com/showhn.html), [HN posting rules](https://news.ycombinator.com/newsguidelines.html), [KDE categories](https://discuss.kde.org/categories), [TWiR contribution rules](https://github.com/rust-lang/this-week-in-rust/blob/main/README.md).
