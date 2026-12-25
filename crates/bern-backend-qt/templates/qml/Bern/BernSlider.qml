// Bern Qt 6 native Slider wrapper supporting horizontal/vertical orientation
// and non-interfering hover value reporting.
import QtQuick
import QtQuick.Controls

Slider {
    id: root

    property real hoveredPosValue: value
    property bool isHovered: hoverHandler.hovered
    property bool hasAccentColor: false
    property color accentColor: "transparent"

    signal hoveredValue(real value, bool hovered)

    Component.onCompleted: _applyColors()
    onHasAccentColorChanged: _applyColors()
    onAccentColorChanged: _applyColors()

    function _applyColors() {
        if (hasAccentColor) {
            if ("accent" in palette) palette.accent = accentColor
            palette.highlight = accentColor
        }
    }

    function _valueForPoint(pt) {
        var frac = 0.0
        if (orientation === Qt.Vertical) {
            var spanY = Math.max(1.0, availableHeight)
            frac = 1.0 - (pt.y - topPadding) / spanY
        } else {
            var spanX = Math.max(1.0, availableWidth)
            frac = (pt.x - leftPadding) / spanX
        }
        frac = Math.max(0.0, Math.min(1.0, frac))
        var raw = from + frac * (to - from)
        if (stepSize > 0) {
            raw = from + Math.round((raw - from) / stepSize) * stepSize
            raw = Math.max(Math.min(from, to), Math.min(Math.max(from, to), raw))
        }
        return raw
    }

    HoverHandler {
        id: hoverHandler
        onPointChanged: {
            if (hovered) {
                root.hoveredPosValue = root._valueForPoint(point.position)
                root.hoveredValue(root.hoveredPosValue, true)
            }
        }
        onHoveredChanged: {
            if (hovered) {
                root.hoveredPosValue = root._valueForPoint(point.position)
            }
            root.hoveredValue(root.hoveredPosValue, hovered)
        }
    }
}
