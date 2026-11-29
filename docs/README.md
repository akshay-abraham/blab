# Documentation

Installation, configuration, testing and contribution guides.

| You want to… | Go here |
| --- | --- |
| Review the architecture and boundaries | [Reviewer map](ARCHITECTURE.md) |
| Install, configure, recover a recording | [The guide](GUIDE.md) |
| See shipped features and remaining validation | [Release status](STATUS.md) |
| Configure desktop integration | [Desktop adapters](PLATFORMS.md) |
| Choose a speech provider | [Provider guide](PROVIDERS.md) |
| Follow package-channel progress | [Packaging](PACKAGING.md) |
| See what has actually worked | [System and language checklist](SUPPORT.md) |
| Understand the speed decisions and measurements | [Performance](PERFORMANCE.md) |
| Test your Linux configuration | [Contributor test checklist](TESTING.md) |
| Test the next candidate and see remaining work | [Release checklist](RELEASE-CHECKLIST.md) |
| Release a new version or configure CI publishing | [Releasing](RELEASING.md) |
| See the next update and feature milestone | [Roadmap](ROADMAP.md) |
| Prepare the next announcement | [Launch notes](LAUNCH.md) |
| Send a fix or a compatibility report | [Contributing](../CONTRIBUTING.md) |
| Understand keys, recordings, and clipboard privacy | [Security and privacy](../SECURITY.md) |

## The whole idea

```text
keyboard held → your voice → Groq → clipboard → Ctrl+V
keyboard idle → listener sleeps
```

## Honest labels

- **Checked:** the named feature or system has implementation/evidence described beside it.
- **Not yet tested:** please help establish whether that exact combination works.
- **Planned:** code or integration work is still needed.

One working laptop is a starting point. Test your setup, check its box when the core flow passes, and open a PR with versions, notes, and bug links. Small fixes and a little polish count too.
