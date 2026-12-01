# focuswindowactions

Runs shell commands when an application gains or loses focus. Supports KDE Plasma 6.

## Configuration

One file per application, named `<application ID>.jsonc`, in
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
- The application ID is the window class reported by KWin. It is case-sensitive and is logged on
  every change, e.g. `focus: "org.kde.konsole" -> "firefox"`.
- `--silent` suppresses the log of changes and executed commands. Warnings, errors and the output of
  the commands themselves are still logged.
- On a change, the `deactivate` commands of the old application run first, then the `activate`
  commands of the new one.
- Commands are run with `sh -c`, one after another. **End long-running commands with `&`**,
  otherwise all following commands wait for them.
- Switching between windows of the same application triggers nothing.
- The application focused at startup is activated; stopping the program runs no `deactivate` commands.

## Installation as a systemd user service

```sh
cargo install --path .
mkdir -p ~/.config/systemd/user ~/.local/share/focuswindowactions/actions
cp focuswindowactions.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now focuswindowactions
```

Log output: `journalctl --user -u focuswindowactions -f`
