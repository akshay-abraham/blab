# Desktop adapters

Blab selects capabilities during setup and saves them. Recording uses the saved choices. Change them in **Settings → Desktop adapters**, or rerun onboarding after changing your desktop session.

The same adapters ship through [Cargo, DNF/COPR, Arch and APT](PACKAGING.md). Installing a package does not grant desktop permissions or prove a compositor implements the required portal. Setup checks those capabilities in your session and suggests missing tools for your distribution.

| Job | Adapters |
| --- | --- |
| Capture | PipeWire (`pw-record`), PulseAudio (`parec`), ALSA (`arecord`) |
| Clipboard | Wayland (`wl-copy`), X11 (`xclip` or `xsel`) |
| Hold shortcut | Global Shortcuts portal, native X11/XKB, compositor press/release bindings |
| Login | systemd user service, XDG autostart |
| Sounds | PipeWire (`pw-play`), PulseAudio (`paplay`), ALSA (`aplay`); on demand |
| Tray | StatusNotifierItem on Plasma; optional, no GUI toolkit |
| Notifications | Desktop notification service through `notify-send` |
| Lock state | freedesktop ScreenSaver, GNOME ScreenSaver, logind |

The audio worker starts capture before constructing the HTTP client or sending notifications. None of these adapters loads a local speech model into the listener.

## Portal desktops

KDE, GNOME, COSMIC, and other desktops can use the same Global Shortcuts portal adapter when their backend implements it. GNOME added that portal in GNOME 48. Setup checks the actual interface instead of accepting or rejecting a distribution name.

Automatic paste is optional. Copy only creates no keyboard-control session. Enabling paste requests keyboard access through the desktop portal; no screen or pointer access is requested. If that backend cannot grant the requested session, clipboard delivery remains available.

## X11

The native adapter grabs only the configured shortcut. XKB detectable autorepeat prevents a held key from appearing released on each repeat. Modifier-release order, Caps Lock, and repeated presses are exercised against a private Xvfb display in CI. Layout/mapping changes stop the listener so it can register against the new map on restart.

The tests do not press keys on the user's real desktop. Application-specific paste behavior still depends on the desktop portal and target application.

## Compositor bindings

Choose **External** as the shortcut adapter when your compositor handles press/release itself. Start Blab from the control center first; these commands then use its private local socket.

### Sway

For Meta+Space, merge these bindings into your own configuration:

```text
bindsym --no-repeat Mod4+space exec blab start
bindsym --release Mod4+space exec blab stop
```

### Hyprland

For current Lua configuration:

```lua
hl.bind("SUPER + SPACE", hl.dsp.exec_cmd("blab start"))
hl.bind("SUPER + SPACE", hl.dsp.exec_cmd("blab stop"), { release = true })
```

For older `hyprland.conf` configuration:

```text
bind = SUPER, SPACE, exec, blab start
bindr = SUPER, SPACE, exec, blab stop
```

### Niri and other compositors

Niri's development documentation includes paired press/release actions. Use this only on versions that provide that feature:

```kdl
binds {
    Mod+Space {
        press { spawn "blab" "start"; }
        release { spawn "blab" "stop"; }
    }
}
```

For other compositors, connect their native press action to `blab start` and release action to `blab stop`. A desktop that supplies neither the portal nor release bindings needs another native integration; Blab does not bypass Wayland isolation or read raw keyboard devices.

If the session has no supported lock-state service, add `blab stop` to its lock/suspend hook. Automatic paste stays blocked while lock state is unknown. Test modifier-release order and suspend separately on the real compositor.

## Non-systemd sessions

Setup can install an XDG autostart entry instead of a systemd service. The same listener and private control socket are used. Sessions without `XDG_RUNTIME_DIR` use an owner-only runtime directory; pre-existing symlinks and shared directories are rejected.

## Build checks and physical tests

CI builds and runs Rust/PTY/Xvfb checks in Debian, Alpine/musl, Fedora, Arch, and openSUSE userspaces. That proves those automated checks, rather than a physical desktop session. Add exact desktop versions, devices, language results, and any issues in [SUPPORT.md](SUPPORT.md).

References: [GNOME 48 portals](https://release.gnome.org/48/developers/), [Sway bindings](https://github.com/swaywm/sway/blob/master/sway/sway.5.scd), [Hyprland bindings](https://wiki.hypr.land/configuring/core/binds/), [Niri bindings](https://github.com/niri-wm/niri/blob/main/docs/wiki/Configuration%3A-Key-Bindings.md).
