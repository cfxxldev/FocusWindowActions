pragma ComponentBehavior: Bound

import QtCore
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

    // Texts that the backend passes in English, listed here for lupdate.
    readonly property var backendTexts: [
        QT_TR_NOOP("active"),
        QT_TR_NOOP("inactive"),
        QT_TR_NOOP("activating"),
        QT_TR_NOOP("deactivating"),
        QT_TR_NOOP("failed"),
        QT_TR_NOOP("not installed"),
        QT_TR_NOOP("The application ID is empty."),
        QT_TR_NOOP("No window was picked: %1"),
        QT_TR_NOOP("Could not start the service: %1"),
        QT_TR_NOOP("Could not stop the service: %1"),
        QT_TR_NOOP("Could not restart the service: %1"),
        QT_TR_NOOP("The focus log is not available: %1"),
        QT_TR_NOOP("KWin exited, the focus log stopped.")
    ]

    // Translates a text of the backend and inserts the detail, "" if it has none.
    function backendText(text, detail) {
        return detail !== "" ? qsTr(text).arg(detail) : qsTr(text);
    }

    // The buttons would otherwise use the language of the desktop.
    function translateButtons(dialog) {
        const texts = [
            [Dialog.Ok, qsTr("OK")],
            [Dialog.Cancel, qsTr("Cancel")],
            [Dialog.Yes, qsTr("Yes")],
            [Dialog.No, qsTr("No")],
            [Dialog.Discard, qsTr("Discard")]
        ];
        for (const [which, text] of texts) {
            const button = dialog.standardButton(which);
            if (button)
                button.text = text;
        }
    }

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

    Component.onCompleted: {
        if (settings.language !== "")
            Qt.uiLanguage = settings.language;
    }

    Settings {
        id: settings

        // "en" or "de", "" for the language of the desktop.
        property string language: ""

        location: StandardPaths.writableLocation(StandardPaths.GenericConfigLocation) + "/focuswindowactions-gui.conf"
    }

    Backend {
        id: backend

        onWindowPicked: app => window.addApp(app)
        onLogged: (text, detail) => focusLog.append(new Date().toLocaleTimeString(Qt.locale(), "hh:mm:ss") + "  " + window.backendText(text, detail))
        onErrorOccurred: (text, detail) => {
            errorDialog.message = window.backendText(text, detail);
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
                text: qsTr("Service: %1").arg(qsTr(backend.serviceStatus))
            }
            Item {
                Layout.fillWidth: true
            }
            Button {
                text: qsTr("Start")
                icon.name: "media-playback-start"
                enabled: backend.serviceStatus !== "active" && backend.serviceStatus !== "not installed"
                onClicked: backend.controlService("start")
            }
            Button {
                text: qsTr("Stop")
                icon.name: "media-playback-stop"
                enabled: backend.serviceStatus === "active"
                onClicked: backend.controlService("stop")
            }
            Button {
                text: qsTr("Restart")
                icon.name: "view-refresh"
                enabled: backend.serviceStatus === "active"
                onClicked: backend.controlService("restart")
            }
            ComboBox {
                model: ["English", "Deutsch"]
                currentIndex: Qt.uiLanguage.startsWith("de") ? 1 : 0
                onActivated: index => {
                    settings.language = index === 1 ? "de" : "en";
                    Qt.uiLanguage = settings.language;
                }
                Accessible.name: qsTr("Language")
                ToolTip.text: qsTr("Language")
                ToolTip.visible: hovered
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
                    text: qsTr("Applications")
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
                    text: backend.picking ? qsTr("Click a window…") : qsTr("Pick window")
                    icon.name: "crosshairs"
                    enabled: !backend.picking
                    onClicked: backend.pickWindow()
                    ToolTip.text: qsTr("Click a window to add its application")
                    ToolTip.visible: hovered
                }
                RowLayout {
                    Layout.fillWidth: true

                    Button {
                        Layout.fillWidth: true
                        text: qsTr("Add…")
                        icon.name: "list-add"
                        onClicked: addDialog.open()
                    }
                    Button {
                        Layout.fillWidth: true
                        text: qsTr("Remove…")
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
                    text: window.currentApp !== "" ? window.currentApp : qsTr("Select an application")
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
                        title: qsTr("Run when the application gains focus")
                    }
                    CommandList {
                        id: deactivateList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        title: qsTr("Run when the application loses focus")
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        opacity: 0.7
                        text: qsTr("Commands are run with sh -c, one after another. End long-running commands with &, otherwise all following commands wait for them.")
                    }
                    RowLayout {
                        Button {
                            text: qsTr("Save")
                            icon.name: "document-save"
                            enabled: window.modified
                            onClicked: {
                                if (backend.save(window.currentApp, activateList.commands(), deactivateList.commands()))
                                    window.resetCommands();
                            }
                        }
                        Button {
                            text: qsTr("Revert")
                            icon.name: "edit-undo"
                            enabled: window.modified
                            onClicked: window.resetCommands()
                        }
                    }
                }
            }
        }

        Label {
            text: qsTr("Focus log")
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
                placeholderText: qsTr("Switch to another application to see its ID here.")
                onTextChanged: cursorPosition = length
            }
        }
    }

    Dialog {
        id: addDialog
        anchors.centerIn: Overlay.overlay
        modal: true
        // Otherwise the width does not follow a changing text.
        contentWidth: addContent.implicitWidth
        title: qsTr("Add application")
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAboutToShow: {
            window.translateButtons(addDialog);
            appIdField.clear();
            appIdField.forceActiveFocus();
        }
        onAccepted: window.addApp(appIdField.text.trim())

        ColumnLayout {
            id: addContent

            Label {
                text: qsTr("Application ID (window class), as shown in the focus log:")
            }
            TextField {
                id: appIdField
                Layout.fillWidth: true
                placeholderText: qsTr("e.g. firefox")
                onAccepted: addDialog.accept()
            }
        }
    }

    Dialog {
        id: removeDialog
        anchors.centerIn: Overlay.overlay
        modal: true
        contentWidth: removeContent.implicitWidth
        title: qsTr("Remove application")
        standardButtons: Dialog.Yes | Dialog.No
        onAboutToShow: window.translateButtons(removeDialog)
        onAccepted: {
            if (backend.remove(window.currentApp))
                window.select("");
        }

        // In a layout, a changing text causes no binding loop.
        ColumnLayout {
            id: removeContent

            Label {
                text: qsTr("Delete the configuration file of %1?").arg(window.currentApp)
            }
        }
    }

    Dialog {
        id: discardDialog
        anchors.centerIn: Overlay.overlay
        modal: true
        contentWidth: discardContent.implicitWidth
        title: qsTr("Unsaved changes")
        standardButtons: Dialog.Discard | Dialog.Cancel
        onAboutToShow: window.translateButtons(discardDialog)
        onDiscarded: {
            window.resetCommands();
            window.close();
        }

        ColumnLayout {
            id: discardContent

            Label {
                text: qsTr("The changes to %1 have not been saved.").arg(window.currentApp)
            }
        }
    }

    Dialog {
        id: errorDialog

        property string message

        anchors.centerIn: Overlay.overlay
        modal: true
        contentWidth: errorContent.implicitWidth
        title: qsTr("Error")
        standardButtons: Dialog.Ok
        onAboutToShow: window.translateButtons(errorDialog)

        ColumnLayout {
            id: errorContent

            Label {
                Layout.maximumWidth: window.width - 80
                wrapMode: Text.Wrap
                text: errorDialog.message
            }
        }
    }
}
