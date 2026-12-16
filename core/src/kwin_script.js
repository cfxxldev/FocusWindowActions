// Loaded into KWin by focuswindowactions; reports the focused application via D-Bus.
// The program that loads the script fills in its own D-Bus service below.
function report(window) {
    callDBus(
        "%SERVICE%",
        "/org/focuswindowactions",
        "org.focuswindowactions.Tracker",
        "FocusChanged",
        window ? String(window.resourceClass) : ""
    );
}

workspace.windowActivated.connect(report);
report(workspace.activeWindow);
