import QtQuick
import qs.services

/// A text field. `invalid` marks text that can't be used.
Rectangle {
    id: root

    property alias text: input.text
    property alias input: input
    property string placeholder
    property bool invalid: false
    property bool multiline: false
    property real size: 15
    property int leftSpace: Theme.px(14)
    property int rightSpace: Theme.px(14)

    /// Whether Tab does something else than going to the next field.
    property bool tabHandled: false

    signal accepted
    signal tabbed
    signal edited
    /// Up (1) or Down (-1) was pressed.
    signal stepped(int count)

    implicitWidth: Theme.px(160)
    implicitHeight: multiline ? Math.max(Theme.px(84), input.implicitHeight + Theme.px(22)) : Theme.control
    radius: Theme.innerRadius
    color: "transparent"
    border.width: 1
    border.color: invalid ? Theme.error : input.activeFocus ? Theme.accent : Theme.border

    function focusInput() {
        input.forceActiveFocus();
    }

    TextEdit {
        id: input

        anchors {
            fill: parent
            leftMargin: root.leftSpace
            rightMargin: root.rightSpace
            topMargin: root.multiline ? Theme.px(10) : 0
        }
        verticalAlignment: root.multiline ? TextEdit.AlignTop : TextEdit.AlignVCenter
        wrapMode: root.multiline ? TextEdit.Wrap : TextEdit.NoWrap
        clip: true
        color: Theme.text
        selectionColor: Theme.accent
        selectedTextColor: Theme.accentText
        selectByMouse: true
        textFormat: TextEdit.PlainText
        font.family: Theme.font
        font.pixelSize: Theme.px(root.size)
        activeFocusOnTab: true
        Accessible.name: root.placeholder

        onTextChanged: {
            // Pasted text can have line breaks.
            if (!root.multiline && /[\r\n]/.test(text))
                text = text.replace(/[\r\n]+/g, " ");
        }
        onTextEdited: root.edited()

        Keys.onPressed: event => {
            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
            if (enter && (!root.multiline || event.modifiers & Qt.ControlModifier)) {
                root.accepted();
                event.accepted = true;
            } else if (!root.multiline && (event.key === Qt.Key_Up || event.key === Qt.Key_Down)) {
                root.stepped(event.key === Qt.Key_Up ? 1 : -1);
                input.cursorPosition = input.length;
                event.accepted = true;
            } else if (root.tabHandled && event.key === Qt.Key_Tab) {
                root.tabbed();
                event.accepted = true;
            } else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) {
                // Not a character here, but the way to the next field.
                const next = input.nextItemInFocusChain(event.key === Qt.Key_Tab);
                if (next) {
                    next.forceActiveFocus();
                    if (next.selectAll)
                        next.selectAll();
                }
                event.accepted = true;
            }
        }

        HoverHandler {
            cursorShape: Qt.IBeamCursor
        }
    }

    Label {
        anchors {
            fill: input
        }
        verticalAlignment: root.multiline ? Text.AlignTop : Text.AlignVCenter
        visible: input.text === "" && input.preeditText === ""
        text: root.placeholder
        size: root.size
        color: Theme.faint
    }
}
