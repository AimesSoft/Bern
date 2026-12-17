// Bern Qt 6 native Window shell with layered hosts (content, overlay, modal,
// toast) and system edge resize handles for borderless windows.
import QtQuick
import QtQuick.Window
import QtQuick.Controls

Window {
    id: root
    visible: false
    color: palette.window

    property bool frameless: false
    property bool resizable: true
    property bool showFramelessBorder: false
    property color framelessBorderColor: palette.mid
    property int resizeBorderWidth: 4
    property int resizeCornerSize: 6

    readonly property alias contentHost: contentLayer
    readonly property alias overlayHost: overlayLayer
    readonly property alias modalHost: modalLayer
    readonly property alias toastHost: toastLayer

    readonly property bool _edgeResizeActive: frameless && resizable && visibility === Window.Windowed

    Item {
        id: contentLayer
        anchors.fill: parent
        z: 0
    }

    Item {
        id: overlayLayer
        anchors.fill: parent
        z: 100
    }

    Item {
        id: modalLayer
        anchors.fill: parent
        z: 200
    }

    Item {
        id: toastLayer
        anchors.fill: parent
        z: 300
    }

    // Subtle 1px hairline border for unified frameless windows in normal state
    // so window edges remain legible on Wayland compositors without SSD shadows.
    Rectangle {
        id: framelessBorder
        anchors.fill: parent
        z: 350
        visible: root.frameless && root.showFramelessBorder && root.visibility === Window.Windowed
        color: "transparent"
        border.width: 1
        border.color: root.framelessBorderColor
        enabled: false
    }

    // Frameless edge and corner system resize handles.
    Item {
        id: resizeHandles
        anchors.fill: parent
        z: 400
        visible: root._edgeResizeActive

        // Top edge
        MouseArea {
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: root.resizeCornerSize
            anchors.rightMargin: root.resizeCornerSize
            height: root.resizeBorderWidth
            cursorShape: Qt.SizeVerCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.TopEdge)
        }
        // Bottom edge
        MouseArea {
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: root.resizeCornerSize
            anchors.rightMargin: root.resizeCornerSize
            height: root.resizeBorderWidth
            cursorShape: Qt.SizeVerCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.BottomEdge)
        }
        // Left edge
        MouseArea {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.topMargin: root.resizeCornerSize
            anchors.bottomMargin: root.resizeCornerSize
            width: root.resizeBorderWidth
            cursorShape: Qt.SizeHorCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.LeftEdge)
        }
        // Right edge
        MouseArea {
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.topMargin: root.resizeCornerSize
            anchors.bottomMargin: root.resizeCornerSize
            width: root.resizeBorderWidth
            cursorShape: Qt.SizeHorCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.RightEdge)
        }
        // Top-left corner
        MouseArea {
            anchors.top: parent.top
            anchors.left: parent.left
            width: root.resizeCornerSize
            height: root.resizeCornerSize
            cursorShape: Qt.SizeFDiagCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.TopEdge | Qt.LeftEdge)
        }
        // Top-right corner
        MouseArea {
            anchors.top: parent.top
            anchors.right: parent.right
            width: root.resizeCornerSize
            height: root.resizeCornerSize
            cursorShape: Qt.SizeBDiagCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.TopEdge | Qt.RightEdge)
        }
        // Bottom-left corner
        MouseArea {
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            width: root.resizeCornerSize
            height: root.resizeCornerSize
            cursorShape: Qt.SizeBDiagCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.BottomEdge | Qt.LeftEdge)
        }
        // Bottom-right corner
        MouseArea {
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            width: root.resizeCornerSize
            height: root.resizeCornerSize
            cursorShape: Qt.SizeFDiagCursor
            acceptedButtons: Qt.LeftButton
            onPressed: root.startSystemResize(Qt.BottomEdge | Qt.RightEdge)
        }
    }
}
