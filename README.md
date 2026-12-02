# focuswindowactions

Runs shell commands when an application gains or loses focus.

> [!IMPORTANT]
> At the moment, **only KDE Plasma 6** (Wayland) is supported. The program relies on KWin
> and does not work with other desktop environments, window managers or older Plasma versions.

## Configuration

One file per application, named `<application ID>.jsonc` (see
[Finding the application ID](#finding-the-application-id)), in
`~/.local/share/focuswindowactions/actions/` (or the directory given with `--config <DIR>`):

```jsonc
// firefox.jsonc
{
  // run when Firefox gains focus
  "activate": ["notify-send 'hello'"],
  // run when Firefox loses focus
  "deactivate": ["notify-send 'bye'"]
}
```

- Both keys are optional. Files are read on every application change, so edits apply immediately.
- On a change, the `deactivate` commands of the old application run first, then the `activate`
  commands of the new one.
- Commands are run with `sh -c`, one after another. **End long-running commands with `&`**,
  otherwise all following commands wait for them.
- Switching between windows of the same application triggers nothing.
- The application focused at startup is activated; stopping the program runs no `deactivate` commands.

## Finding the application ID

The application ID is the window class (`resourceClass`) that KWin reports for the application's
windows. It is case-sensitive and often differs from the program or package name, for example:

| Application     | Application ID                | Configuration file                  |
|-----------------|-------------------------------|-------------------------------------|
| Firefox         | `firefox`                     | `firefox.jsonc`                     |
| Thunderbird ESR | `org.mozilla.thunderbird_esr` | `org.mozilla.thunderbird_esr.jsonc` |
| RustRover       | `jetbrains-rustrover`         | `jetbrains-rustrover.jsonc`         |

There are two ways to find it.

### From the log

Every application change is logged with the IDs of the old and the new application:

```
focus: "org.kde.konsole" -> "firefox"
```

The quotes are not part of the ID. `""` means that no window has the focus.

The log is not written with `--silent`. Only one instance can run at a time, so if the service is
running, stop it and start the program in a terminal:

```sh
systemctl --user stop focuswindowactions
focuswindowactions
# switch to the application, then stop the program with Ctrl+C
systemctl --user start focuswindowactions
```

If the service runs without `--silent`, you can watch its log instead:
`journalctl --user -u focuswindowactions -f`.

### By clicking a window

Run the following, then click a window of the application with the crosshair cursor:

```sh
focuswindowactions --find-app-id
```

The ID of the clicked window's application is printed, e.g. `firefox`. This also works while the
service is running.

If the application has no configuration file yet, you are asked whether to create one without
actions, e.g. `~/.local/share/focuswindowactions/actions/firefox.jsonc` (use `--config <DIR>` for
another directory). This is only offered when run in a terminal, not when the output is piped.

## Command line options

| Option            | Description |
|-------------------|-------------|
| `--config <DIR>`  | Directory with the configuration files. Default: `~/.local/share/focuswindowactions/actions/` |
| `--silent`        | Do not log application changes and executed commands. Warnings, errors and the output of the commands themselves are still logged. |
| `--find-app-id`   | Print the application ID of the window clicked next, offer to create its configuration file if there is none, then exit. See [Finding the application ID](#finding-the-application-id). |
| `-h`, `--help`    | Print help |
| `-V`, `--version` | Print version |

## Installation

Both ways install the program as a systemd user service that starts with the Plasma session.

### Arch Linux

The PKGBUILD builds and installs the latest release (requires `base-devel` and `git`):

```sh
git clone https://github.com/cfxxldev/FocusWindowActions.git
cd FocusWindowActions/packaging/arch
makepkg -si
mkdir -p ~/.local/share/focuswindowactions/actions
systemctl --user daemon-reload
systemctl --user enable --now focuswindowactions
```

To update, pull and run `makepkg -si` again, then `systemctl --user restart focuswindowactions`.

### Other distributions

With Rust installed, run in a clone of this repository:

```sh
cargo install --path .
mkdir -p ~/.config/systemd/user ~/.local/share/focuswindowactions/actions
cp focuswindowactions.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now focuswindowactions
```

Log output: `journalctl --user -u focuswindowactions -f`

## Development

This tool was developed using [Claude Code](https://claude.com/claude-code).
