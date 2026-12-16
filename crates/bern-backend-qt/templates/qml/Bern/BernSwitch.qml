// Bern Qt 6 native Switch wrapper. Keeps org.kde.desktop (Breeze) / Fusion
// native rendering by default; overrides accent/knob palette only when set.
import QtQuick
import QtQuick.Controls

Switch {
    id: root

    property bool hasAccentColor: false
    property color accentColor: "transparent"
    property bool hasKnobColor: false
    property color knobColor: "transparent"

    Component.onCompleted: _applyColors()
    onHasAccentColorChanged: _applyColors()
    onAccentColorChanged: _applyColors()
    onHasKnobColorChanged: _applyColors()
    onKnobColorChanged: _applyColors()

    function _applyColors() {
        if (hasAccentColor) {
            if ("accent" in palette) palette.accent = accentColor
            palette.highlight = accentColor
        }
        if (hasKnobColor) {
            palette.button = knobColor
        }
    }
}
