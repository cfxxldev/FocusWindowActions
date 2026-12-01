// Loaded into KWin by focuswindowactions; reports the focused application via D-Bus.
function report(window) {
    callDBus(
        "org.focuswindowactions",
        "/org/focuswindowactions",
        "org.focuswindowactions.Tracker",
        "FocusChanged",
        window ? String(window.resourceClass) : ""
    );
}

workspace.windowActivated.connect(report);
report(workspace.activeWindow);
