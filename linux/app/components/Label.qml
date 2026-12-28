import QtQuick
import qs.services

Text {
    property real size: 15

    color: Theme.text
    font.family: Theme.font
    font.pixelSize: Theme.px(size)
    // Titles come from the user, so they are never markup.
    textFormat: Text.PlainText
    elide: Text.ElideRight
    verticalAlignment: Text.AlignVCenter
}
