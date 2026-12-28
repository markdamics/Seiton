import QtQuick
import QtQuick.Shapes
import qs.services
import "../common/logo.js" as Shapes

/// The logo in the theme's colors, `height` high.
Item {
    id: root

    property bool symbolOnly: false
    /// The shapes have a margin of 8 around them that isn't shown.
    readonly property real unit: height / 80

    implicitWidth: unit * (symbolOnly ? 80 : 308)
    implicitHeight: Theme.px(40)

    Accessible.role: Accessible.Graphic
    Accessible.name: "Seiton"

    component Part: ShapePath {
        property alias path: svg.path

        strokeWidth: -1

        PathSvg {
            id: svg
        }
    }

    Shape {
        x: -8 * root.unit
        y: -8 * root.unit
        scale: root.unit
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        Part {
            path: Shapes.upper
            fillColor: Theme.logo.upper
        }

        Part {
            path: Shapes.lower
            fillColor: Theme.logo.lower
        }

        Part {
            path: Shapes.middle
            fillColor: Theme.logo.middle
        }
    }

    Shape {
        visible: !root.symbolOnly
        x: 96 * root.unit
        y: 62 * root.unit
        scale: root.unit
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        Part {
            path: Shapes.name
            fillColor: Theme.logo.name
        }
    }
}
