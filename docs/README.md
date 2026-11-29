# Documentation

Installation, configuration, testing and contribution guides.

| You want to… | Go here |
| --- | --- |
| Review the architecture and boundaries | [Reviewer map](ARCHITECTURE.md) |
| Install, configure, recover a recording | [The guide](GUIDE.md) |
| See shipped features and remaining validation | [Release status](STATUS.md) |
| Configure desktop integration | [Desktop adapters](PLATFORMS.md) |
| Choose a speech provider | [Provider guide](PROVIDERS.md) |
| Install through Cargo, DNF, Arch or APT; update an existing install | [Packages and signed repositories](PACKAGING.md) |
| See what has actually worked | [System and language checklist](SUPPORT.md) |
| Understand the speed decisions and measurements | [Performance](PERFORMANCE.md) |
| Test your Linux configuration | [Contributor test checklist](TESTING.md) |
| Review release evidence and remaining manual checks | [Release checklist](RELEASE-CHECKLIST.md) |
| Release a new version or configure CI publishing | [Releasing](RELEASING.md) |
| See the next update and feature milestone | [Roadmap](ROADMAP.md) |
| Prepare the next announcement | [Launch notes](LAUNCH.md) |
| Send a fix or a compatibility report | [Contributing](../CONTRIBUTING.md) |
| Understand keys, recordings, and clipboard privacy | [Security and privacy](../SECURITY.md) |

## The whole idea

```text
keyboard held → your voice → selected provider → clipboard → optional paste
keyboard idle → listener sleeps
control center → separate process, opened with blab
```

Groq is the default. 0.3.0 is published; start with the [README installation section](../README.md#-install). Setup saves desktop adapters once. Cloud-only operation does not start a local inference server. Guided whisper.cpp setup is the next feature milestone.

## Honest labels

- **Checked:** the named feature or system has implementation/evidence described beside it.
- **Not yet tested:** please help establish whether that exact combination works.
- **Planned:** code or integration work is still needed.

One working laptop is a starting point. Test your setup, check its box when the core flow passes, and open a PR with versions, notes, and bug links. Small fixes and a little polish count too.
