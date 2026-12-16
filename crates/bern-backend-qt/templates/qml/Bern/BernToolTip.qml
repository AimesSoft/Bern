// Bern Qt 6 native ToolTip wrapper with optional keyboard shortcut hint.
import QtQuick
import QtQuick.Controls

ToolTip {
    id: root

    property string labelText: ""
    property string shortcutText: ""

    delay: 500
    timeout: 5000

    function _syncText() {
        if (labelText.length === 0 && shortcutText.length === 0) return
        if (shortcutText.length > 0) {
            text = labelText.length > 0 ? (labelText + "  (" + shortcutText + ")") : shortcutText
        } else {
            text = labelText
        }
    }

    Component.onCompleted: _syncText()
    onLabelTextChanged: _syncText()
    onShortcutTextChanged: _syncText()
}
