import QtQuick
import QtQuick.Shapes

/// The logo's symbol for small sizes, in one color like the bar's other icons.
Item {
    id: root

    property color color
    property real size: 16

    implicitWidth: Math.round(size)
    implicitHeight: Math.round(size)

    Shape {
        width: 96
        height: 96
        scale: root.width / 96
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeWidth: -1
            fillColor: root.color

            PathSvg {
                path: "M13 25A13 13 0 0 1 26 12L79 12A4 4 0 0 1 83 16L83 23A4 4 0 0 1 79 27L32 27A4 4 0 0 0 28 31L28 36.5A4 4 0 0 0 32 40.5L40 40.5A4 4 0 0 1 44 44.5L44 51.5A4 4 0 0 1 40 55.5L26 55.5A13 13 0 0 1 13 42.5Z"
            }
        }

        ShapePath {
            strokeWidth: -1
            fillColor: root.color

            PathSvg {
                path: "M52 44.5A4 4 0 0 1 56 40.5L70 40.5A13 13 0 0 1 83 53.5L83 71A13 13 0 0 1 70 84L17 84A4 4 0 0 1 13 80L13 73A4 4 0 0 1 17 69L64 69A4 4 0 0 0 68 65L68 59.5A4 4 0 0 0 64 55.5L56 55.5A4 4 0 0 1 52 51.5Z"
            }
        }
    }
}
