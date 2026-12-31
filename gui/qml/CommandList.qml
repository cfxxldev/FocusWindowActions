pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Editable list of shell commands, one text field per command.
ColumnLayout {
    id: root

    property alias title: titleLabel.text
    // Whether the commands were edited since the last reset().
    property bool modified: false

    function reset(commands) {
        commandModel.clear();
        for (const command of commands)
            commandModel.append({ command: command });
        modified = false;
    }

    function commands() {
        const result = [];
        for (let i = 0; i < commandModel.count; ++i)
            result.push(commandModel.get(i).command);
        return result;
    }

    ListModel {
        id: commandModel
    }

    Label {
        id: titleLabel
        font.bold: true
    }

    ListView {
        id: listView
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumHeight: 40
        clip: true
        spacing: 4
        model: commandModel

        delegate: RowLayout {
            id: row

            required property int index
            required property string command

            width: ListView.view.width

            TextField {
                Layout.fillWidth: true
                text: row.command
                font.family: "monospace"
                placeholderText: qsTr("Shell command")
                onTextEdited: {
                    commandModel.setProperty(row.index, "command", text);
                    root.modified = true;
                }
            }
            ToolButton {
                icon.name: "list-remove"
                text: qsTr("Remove command")
                display: AbstractButton.IconOnly
                ToolTip.text: text
                ToolTip.visible: hovered
                onClicked: {
                    commandModel.remove(row.index);
                    root.modified = true;
                }
            }
        }
    }

    Button {
        text: qsTr("Add command")
        icon.name: "list-add"
        onClicked: {
            commandModel.append({ command: "" });
            root.modified = true;
            listView.positionViewAtEnd();
        }
    }
}
