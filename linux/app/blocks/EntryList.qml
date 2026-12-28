import QtQuick
import qs.components
import qs.services

/// Rows of entries, and of gaps between them.
Column {
    id: root

    property var rows: []
    property string lead: "check"
    property string empty
    /// The key of the entry to fill in.
    property string highlighted

    width: parent ? parent.width : 0

    Label {
        visible: root.rows.length === 0
        width: parent.width
        height: Theme.row
        leftPadding: Theme.px(18)
        text: root.empty
        color: Theme.subtext
    }

    Repeater {
        model: root.rows

        Loader {
            required property var modelData
            required property int index

            width: root.width
            sourceComponent: modelData.gap ? gap : row

            Component {
                id: gap

                Item {
                    implicitHeight: Theme.px(36)

                    Line {}

                    Label {
                        x: Theme.px(136)
                        height: parent.height
                        text: modelData.gap
                        size: 14
                        color: Theme.faint
                    }
                }
            }

            Component {
                id: row

                EntryRow {
                    entry: modelData
                    lead: root.lead
                    first: index === 0
                    highlight: root.highlighted === modelData.key
                }
            }
        }
    }
}
