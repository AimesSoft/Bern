// Bern Qt 6 native Drawer wrapper for bottom sheets and side inspectors.
// Supports edge selection, detent snapping, and optional drag indicator.
import QtQuick
import QtQuick.Controls

Drawer {
    id: root

    property bool dragIndicator: true
    // Array of fractions (0..1) or absolute pixel values (> 1)
    property var detents: [0.5, 0.9]
    property int activeDetent: 0
    property real preferredExtent: 0
    property bool hasCustomBg: false
    property color bgColor: "transparent"
    property color borderColor: "transparent"
    property real cornerRadius: 12

    readonly property alias contentHost: drawerContent

    signal closedByUser()
    signal detentSelected(int index)

    property bool _programmaticClose: false
    property Item _nativeBackground: null
    property Item _customBgInstance: null

    readonly property bool _horizontalEdge: edge === Qt.LeftEdge || edge === Qt.RightEdge

    function _detentExtent(parentExtent) {
        if (preferredExtent > 0) return preferredExtent
        if (detents && detents.length > 0) {
            var idx = Math.max(0, Math.min(detents.length - 1, activeDetent))
            var spec = Number(detents[idx])
            if (spec > 0 && spec <= 1.0) return parentExtent * spec
            if (spec > 1.0) return Math.min(parentExtent, spec)
        }
        return _horizontalEdge ? Math.min(360, parentExtent * 0.4) : Math.min(480, parentExtent * 0.5)
    }

    edge: Qt.BottomEdge
    interactive: true
    dragMargin: 0
    width: _horizontalEdge
        ? _detentExtent(Overlay.overlay ? Overlay.overlay.width : 800)
        : (Overlay.overlay ? Overlay.overlay.width : 800)
    height: _horizontalEdge
        ? (Overlay.overlay ? Overlay.overlay.height : 600)
        : _detentExtent(Overlay.overlay ? Overlay.overlay.height : 600)

    function dismissProgrammatically() {
        _programmaticClose = true
        close()
        _programmaticClose = false
    }

    onClosed: {
        if (!_programmaticClose) {
            closedByUser()
        }
    }

    Component {
        id: customDrawerBg
        Rectangle {
            radius: root.cornerRadius
            color: root.hasCustomBg ? root.bgColor : root.palette.window
            border.color: root.borderColor.a > 0 ? root.borderColor : root.palette.mid
            border.width: 1
        }
    }

    function _syncBackground() {
        if (!_nativeBackground) return
        if (hasCustomBg) {
            if (!_customBgInstance) _customBgInstance = customDrawerBg.createObject(root)
            _nativeBackground.visible = false
            if (_customBgInstance) {
                _customBgInstance.visible = true
                if (background !== _customBgInstance) background = _customBgInstance
            }
        } else {
            if (_customBgInstance) _customBgInstance.visible = false
            _nativeBackground.visible = true
            if (background !== _nativeBackground) background = _nativeBackground
        }
    }

    Component.onCompleted: {
        _nativeBackground = background
        _syncBackground()
    }
    onHasCustomBgChanged: _syncBackground()

    contentItem: Item {
        anchors.fill: parent

        Item {
            id: handleArea
            visible: root.dragIndicator && root.edge === Qt.BottomEdge
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: visible ? 20 : 0

            Rectangle {
                anchors.centerIn: parent
                width: 36
                height: 4
                radius: 2
                color: root.palette.mid
                opacity: 0.7
            }

            TapHandler {
                onTapped: {
                    if (root.detents && root.detents.length > 1) {
                        root.activeDetent = (root.activeDetent + 1) % root.detents.length
                        root.detentSelected(root.activeDetent)
                    }
                }
            }
        }

        Item {
            id: drawerContent
            anchors.top: handleArea.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
        }
    }
}
