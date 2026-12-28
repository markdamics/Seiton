import QtQuick
import qs.components
import qs.services

Field {
    id: root

    placeholder: "Search"
    leftSpace: Theme.px(46)
    rightSpace: Theme.px(44)
    text: Ui.searchText
    onTextChanged: {
        if (text === Ui.searchText)
            return;
        Ui.searchText = text;
        if (text)
            Ui.go("search");
    }
    onAccepted: Ui.edit(Ui.entry)
    onStepped: count => Ui.move(0, -count)

    Connections {
        target: Ui
        function onFocusSearch() {
            root.focusInput();
            root.input.selectAll();
        }
        function onSearchTextChanged() {
            if (root.text !== Ui.searchText)
                root.text = Ui.searchText;
        }
    }

    Icon {
        x: Theme.px(14)
        anchors.verticalCenter: parent.verticalCenter
        name: "search"
        color: Theme.subtext
    }

    KeyHint {
        visible: root.text === ""
        anchors {
            right: parent.right
            rightMargin: Theme.px(12)
            verticalCenter: parent.verticalCenter
        }
        text: "/"
    }

    Btn {
        visible: root.text !== ""
        anchors {
            right: parent.right
            rightMargin: Theme.px(4)
            verticalCenter: parent.verticalCenter
        }
        implicitHeight: root.height - Theme.px(8)
        flat: true
        icon: "close"
        onClicked: root.text = ""
    }
}
