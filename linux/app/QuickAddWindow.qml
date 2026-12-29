import Quickshell
import Quickshell.Wayland

/// Quick add over everything else on the screen.
PanelWindow {
    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "seiton-quick-add"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    QuickAdd {}
}
