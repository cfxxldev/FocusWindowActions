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

There are three ways to find it: the two below, and the [GUI](#gui), which shows the IDs in its
focus log and can add an application by clicking one of its windows.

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

## GUI

`focuswindowactions-gui` is a Qt application to edit the configuration files and to control the
service:

- List, add and remove applications. **Pick window** adds the application of the window clicked next.
- Edit the `activate` and `deactivate` commands. Saving keeps comments in the configuration file and
  changes only the commands that were edited.
- Start, stop and restart the service, and see whether it is running.
- A focus log shows the ID of every application that gains focus. It works while the service is
  running.
- Switch between English and German at the top right. The default is the language of the desktop.

![The GUI with the commands for Firefox](gui/screenshot.png)

The GUI uses the default configuration directory, `~/.local/share/focuswindowactions/actions/`.

## Installation

Both ways install the program as a systemd user service that starts with the Plasma session.

### Arch Linux

The PKGBUILD builds the latest release as two packages, `focuswindowactions` and
`focuswindowactions-gui` (the [GUI](#gui)), and `makepkg -si` installs both (requires `base-devel`
and `git`; Qt is installed as a build dependency):

```sh
git clone https://github.com/cfxxldev/FocusWindowActions.git
cd FocusWindowActions/packaging/arch
makepkg -si
mkdir -p ~/.local/share/focuswindowactions/actions
systemctl --user daemon-reload
systemctl --user enable --now focuswindowactions
```

To update, pull and run `makepkg -si` again, then `systemctl --user restart focuswindowactions`.

To install only the command line program, run `makepkg -s` instead of `makepkg -si`, then
`sudo pacman -U focuswindowactions-<version>-1-x86_64.pkg.tar.zst`.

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

### GUI

On Arch Linux, the PKGBUILD installs the GUI. Elsewhere, building it requires Qt 6 (Qt Base and
Qt Declarative, e.g. `qt6-declarative-dev` and `qt6-declarative-dev-tools` on Debian and Ubuntu)
and a C++ compiler. In a clone of this repository, run:

```sh
cargo install --path gui
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps
cp gui/focuswindowactions-gui.desktop ~/.local/share/applications/
cp gui/focuswindowactions-gui.svg ~/.local/share/icons/hicolor/scalable/apps/
```

## Development

The repository is a Cargo workspace: the command line program in `src/`, the code shared with the
GUI in `core/`, and the GUI in `gui/`. `cargo build` and `cargo test` leave out the GUI, as it needs
Qt; use `-p focuswindowactions-gui` or `--workspace` to include it.

The translations of the GUI are in `gui/qml/i18n/`. After changing texts, update `qml_de.ts`,
translate the new texts and create `qml_de.qm`, which is built into the GUI (`lupdate` and `lrelease`
are part of the Qt tools, on Arch Linux in `/usr/lib/qt6/bin/`):

```sh
lupdate -locations none gui/qml/*.qml -ts gui/qml/i18n/qml_de.ts
lrelease gui/qml/i18n/qml_de.ts
```

This tool was developed using [Claude Code](https://claude.com/claude-code).
