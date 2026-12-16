pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.focuswindowactions.gui

ApplicationWindow {
    id: window

    // The application whose commands are shown, "" if none.
    property string currentApp: ""
    // Whether the commands of currentApp could be read and may be edited.
    property bool editable: false
    readonly property bool modified: activateList.modified || deactivateList.modified

    function select(app) {
        currentApp = app;
        editable = app !== "" && backend.load(app);
        resetCommands();
    }

    function resetCommands() {
        activateList.reset(editable ? backend.activate : []);
        deactivateList.reset(editable ? backend.deactivate : []);
    }

    function addApp(app) {
        if (backend.create(app))
            select(app);
    }

    width: 900
    height: 700
    visible: true
    title: "Focus Window Actions"

    onClosing: close => {
        if (modified) {
            close.accepted = false;
            discardDialog.open();
        }
    }

    Backend {
        id: backend

        onWindowPicked: app => window.addApp(app)
        onLogged: line => focusLog.append(new Date().toLocaleTimeString(Qt.locale(), "hh:mm:ss") + "  " + line)
        onErrorOccurred: message => {
            errorDialog.message = message;
            errorDialog.open();
        }
        onQuitRequested: Qt.quit()
    }

    // The service can also be started and stopped elsewhere.
    Timer {
        interval: 3000
        running: window.active
        repeat: true
        triggeredOnStart: true
        onTriggered: backend.refreshServiceStatus()
    }

    header: ToolBar {
        RowLayout {
            anchors.fill: parent

            Label {
                Layout.leftMargin: 8
                text: "Service: " + backend.serviceStatus
            }
            Item {
                Layout.fillWidth: true
            }
            Button {
                text: "Start"
                icon.name: "media-playback-start"
                enabled: backend.serviceStatus !== "active" && backend.serviceStatus !== "not installed"
                onClicked: backend.controlService("start")
            }
            Button {
                text: "Stop"
                icon.name: "media-playback-stop"
                enabled: backend.serviceStatus === "active"
                onClicked: backend.controlService("stop")
            }
            Button {
                text: "Restart"
                icon.name: "view-refresh"
                enabled: backend.serviceStatus === "active"
                onClicked: backend.controlService("restart")
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 8
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            // Applications
            ColumnLayout {
                Layout.preferredWidth: 280
                Layout.fillHeight: true
                // Switching applications would lose the changes.
                enabled: !window.modified

                Label {
                    text: "Applications"
                    font.bold: true
                }
                Frame {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    padding: 1

                    ListView {
                        anchors.fill: parent
                        clip: true
                        model: backend.apps

                        delegate: ItemDelegate {
                            id: appDelegate

                            required property string modelData

                            width: ListView.view.width
                            text: modelData
                            highlighted: modelData === window.currentApp
                            onClicked: window.select(appDelegate.modelData)
                        }
                    }
                }
                Button {
                    Layout.fillWidth: true
                    text: backend.picking ? "Click a window…" : "Pick window"
                    icon.name: "crosshairs"
                    enabled: !backend.picking
                    onClicked: backend.pickWindow()
                    ToolTip.text: "Click a window to add its application"
                    ToolTip.visible: hovered
                }
                RowLayout {
                    Layout.fillWidth: true

                    Button {
                        Layout.fillWidth: true
                        text: "Add…"
                        icon.name: "list-add"
                        onClicked: addDialog.open()
                    }
                    Button {
                        Layout.fillWidth: true
                        text: "Remove…"
                        icon.name: "edit-delete"
                        enabled: window.currentApp !== ""
                        onClicked: removeDialog.open()
                    }
                }
            }

            // Commands of the selected application
            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Label {
                    text: window.currentApp !== "" ? window.currentApp : "Select an application"
                    font.bold: true
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    enabled: window.editable

                    CommandList {
                        id: activateList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        title: "Run when the application gains focus"
                    }
                    CommandList {
                        id: deactivateList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        title: "Run when the application loses focus"
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        opacity: 0.7
                        text: "Commands are run with sh -c, one after another. End long-running commands with &, otherwise all following commands wait for them."
                    }
                    RowLayout {
                        Button {
                            text: "Save"
                            icon.name: "document-save"
                            enabled: window.modified
                            onClicked: {
                                if (backend.save(window.currentApp, activateList.commands(), deactivateList.commands()))
                                    window.resetCommands();
                            }
                        }
                        Button {
                            text: "Revert"
                            icon.name: "edit-undo"
                            enabled: window.modified
                            onClicked: window.resetCommands()
                        }
                    }
                }
            }
        }

        Label {
            text: "Focus log"
            font.bold: true
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.preferredHeight: 140

            TextArea {
                id: focusLog
                readOnly: true
                wrapMode: TextEdit.Wrap
                font.family: "monospace"
                placeholderText: "Switch to another application to see its ID here."
                onTextChanged: cursorPosition = length
            }
        }
    }

    Dialog {
        id: addDialog
        anchors.centerIn: Overlay.overlay
        modal: true
        title: "Add application"
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAboutToShow: {
            appIdField.clear();
            appIdField.forceActiveFocus();
        }
        onAccepted: window.addApp(appIdField.text.trim())

        ColumnLayout {
            Label {
                text: "Application ID (window class), as shown in the focus log:"
            }
            TextField {
                id: appIdField
                Layout.fillWidth: true
                placeholderText: "e.g. firefox"
                onAccepted: addDialog.accept()
            }
        }
    }

    Dialog {
        id: removeDialog
        anchors.centerIn: Overlay.overlay
        modal: true
        title: "Remove application"
        standardButtons: Dialog.Yes | Dialog.No
        onAccepted: {
            if (backend.remove(window.currentApp))
                window.select("");
        }

        // In a layout, a changing text causes no binding loop.
        ColumnLayout {
            Label {
                text: "Delete the configuration file of " + window.currentApp + "?"
            }
        }
    }

    Dialog {
        id: discardDialog
        anchors.centerIn: Overlay.overlay
        modal: true
        title: "Unsaved changes"
        standardButtons: Dialog.Discard | Dialog.Cancel
        onDiscarded: {
            window.resetCommands();
            window.close();
        }

        ColumnLayout {
            Label {
                text: "The changes to " + window.currentApp + " have not been saved."
            }
        }
    }

    Dialog {
        id: errorDialog

        property string message

        anchors.centerIn: Overlay.overlay
        modal: true
        title: "Error"
        standardButtons: Dialog.Ok

        ColumnLayout {
            Label {
                Layout.maximumWidth: window.width - 80
                wrapMode: Text.Wrap
                text: errorDialog.message
            }
        }
    }
}
