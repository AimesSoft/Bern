// Bern Qt 6 native ScrollView + Flickable wrapper with scroll telemetry and
// optional drag-scroll / wheel policy control.
import QtQuick
import QtQuick.Controls

ScrollView {
    id: root

    property int horizontalBarPolicy: ScrollBar.AsNeeded
    property int verticalBarPolicy: ScrollBar.AsNeeded
    property bool wheelEnabled: true
    property bool dragScroll: false
    property real contentWidthOverride: -1
    property real contentHeightOverride: -1

    readonly property alias contentHost: innerContent
    readonly property alias flickable: flick

    signal scrollMoved(real cx, real cy, real vw, real vh, real cw, real ch)

    ScrollBar.horizontal.policy: horizontalBarPolicy
    ScrollBar.vertical.policy: verticalBarPolicy
    clip: true

    function scrollTo(x, y) {
        var maxX = Math.max(0, flick.contentWidth - flick.width)
        var maxY = Math.max(0, flick.contentHeight - flick.height)
        flick.contentX = Math.max(0, Math.min(maxX, x))
        flick.contentY = Math.max(0, Math.min(maxY, y))
    }

    function _emitScroll() {
        root.scrollMoved(
            flick.contentX,
            flick.contentY,
            flick.width,
            flick.height,
            flick.contentWidth,
            flick.contentHeight
        )
    }

    Flickable {
        id: flick
        anchors.fill: parent
        interactive: root.dragScroll
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        contentWidth: root.contentWidthOverride >= 0 ? root.contentWidthOverride : Math.max(width, innerContent.width, innerContent.childrenRect.width)
        contentHeight: root.contentHeightOverride >= 0 ? root.contentHeightOverride : Math.max(height, innerContent.height, innerContent.childrenRect.height)

        onContentXChanged: root._emitScroll()
        onContentYChanged: root._emitScroll()
        onWidthChanged: root._emitScroll()
        onHeightChanged: root._emitScroll()
        onContentWidthChanged: root._emitScroll()
        onContentHeightChanged: root._emitScroll()

        Item {
            id: innerContent
            width: Math.max(flick.width, childrenRect.width)
            height: Math.max(flick.height, childrenRect.height)
        }

        WheelHandler {
            enabled: root.wheelEnabled
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: function(event) {
                var dx = 0
                var dy = 0
                if (event.pixelDelta.x !== 0 || event.pixelDelta.y !== 0) {
                    dx = -event.pixelDelta.x
                    dy = -event.pixelDelta.y
                } else {
                    dx = -(event.angleDelta.x / 120.0) * 48.0
                    dy = -(event.angleDelta.y / 120.0) * 48.0
                }
                var maxX = Math.max(0, flick.contentWidth - flick.width)
                var maxY = Math.max(0, flick.contentHeight - flick.height)
                var nextX = maxX > 0 ? Math.max(0, Math.min(maxX, flick.contentX + dx)) : flick.contentX
                var nextY = maxY > 0 ? Math.max(0, Math.min(maxY, flick.contentY + dy)) : flick.contentY
                var movedX = Math.abs(nextX - flick.contentX) > 0.01
                var movedY = Math.abs(nextY - flick.contentY) > 0.01
                if (movedX) flick.contentX = nextX
                if (movedY) flick.contentY = nextY
                event.accepted = movedX || movedY
            }
        }
    }
}
