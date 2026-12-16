// Bern Qt 6 native ProgressBar and BusyIndicator wrapper.
import QtQuick
import QtQuick.Controls

Item {
    id: root

    property bool indeterminate: false
    property real value: 0.0
    property real from: 0.0
    property real to: 1.0
    property bool circular: false
    property bool hasAccentColor: false
    property color accentColor: "transparent"

    readonly property real _fraction: {
        var span = to - from
        if (span <= 0) return 0
        return Math.max(0, Math.min(1, (value - from) / span))
    }

    implicitWidth: circular ? busy.implicitWidth : bar.implicitWidth
    implicitHeight: circular ? busy.implicitHeight : bar.implicitHeight

    ProgressBar {
        id: bar
        anchors.fill: parent
        visible: !root.circular
        indeterminate: root.indeterminate
        from: root.from
        to: root.to
        value: root.value

        Component.onCompleted: _applyColor()
        function _applyColor() {
            if (root.hasAccentColor) {
                if ("accent" in palette) palette.accent = root.accentColor
                palette.highlight = root.accentColor
            }
        }
    }

    BusyIndicator {
        id: busy
        anchors.centerIn: parent
        width: Math.min(root.width > 0 ? root.width : implicitWidth, root.height > 0 ? root.height : implicitHeight)
        height: width
        visible: root.circular && root.indeterminate
        running: visible && root.visible
    }

    // Determinate circular ring (Qt Quick Controls 2 only provides indeterminate BusyIndicator).
    Canvas {
        id: ring
        anchors.centerIn: parent
        width: Math.min(root.width > 0 ? root.width : 24, root.height > 0 ? root.height : 24)
        height: width
        visible: root.circular && !root.indeterminate

        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var cx = width / 2
            var cy = height / 2
            var stroke = Math.max(2.0, width * 0.12)
            var r = Math.max(1.0, Math.min(cx, cy) - stroke)

            ctx.beginPath()
            ctx.lineWidth = stroke
            ctx.strokeStyle = Qt.rgba(root.palette.mid.r, root.palette.mid.g, root.palette.mid.b, 0.35)
            ctx.arc(cx, cy, r, 0, Math.PI * 2, false)
            ctx.stroke()

            if (root._fraction > 0) {
                ctx.beginPath()
                ctx.lineWidth = stroke
                ctx.lineCap = "round"
                ctx.strokeStyle = root.hasAccentColor ? root.accentColor : root.palette.highlight
                var start = -Math.PI / 2
                ctx.arc(cx, cy, r, start, start + Math.PI * 2 * root._fraction, false)
                ctx.stroke()
            }
        }
    }

    onValueChanged: if (ring.visible) ring.requestPaint()
    onFromChanged: if (ring.visible) ring.requestPaint()
    onToChanged: if (ring.visible) ring.requestPaint()
    onCircularChanged: if (ring.visible) ring.requestPaint()
    onIndeterminateChanged: if (ring.visible) ring.requestPaint()
    onHasAccentColorChanged: {
        bar._applyColor()
        if (ring.visible) ring.requestPaint()
    }
    onAccentColorChanged: {
        bar._applyColor()
        if (ring.visible) ring.requestPaint()
    }
}
