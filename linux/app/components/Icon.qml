import QtQuick
import QtQuick.Shapes
import qs.services

/// A line icon from the design, drawn on a grid of 24.
Item {
    id: root

    property string name
    property color color: Theme.text
    property int size: Theme.px(20)
    property real stroke: 2

    readonly property var paths: ({
            agenda: "M5 4v16M10 5h9a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM10 14h5a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z",
            calendar: "M6 5h12a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM4 10h16M9 3v4M15 3v4",
            tasks: "M4 7l2 2 3-4M4 17l2 2 3-4M13 7h7M13 17h7",
            settings: "M4 7h10M18 7h2M4 17h2M10 17h10M18 7a2 2 0 1 1-4 0a2 2 0 1 1 4 0M10 17a2 2 0 1 1-4 0a2 2 0 1 1 4 0",
            search: "M17 11a6 6 0 1 1-12 0a6 6 0 1 1 12 0M20 20l-4.5-4.5",
            clock: "M20 12a8 8 0 1 1-16 0a8 8 0 1 1 16 0M12 8v4l3 2",
            left: "M19 12H5M11 6l-6 6 6 6",
            right: "M5 12h14M13 6l6 6-6 6",
            down: "M7 10l5 5 5-5",
            plus: "M12 5v14M5 12h14",
            split: "M5 5h14a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM12 5v14",
            check: "M6 12.5l4 4 8-9",
            close: "M6 6l12 12M18 6L6 18"
        })

    implicitWidth: size
    implicitHeight: size

    Shape {
        width: 24
        height: 24
        scale: root.size / 24
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: root.color
            strokeWidth: root.stroke
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg {
                path: root.paths[root.name] ?? ""
            }
        }
    }
}
