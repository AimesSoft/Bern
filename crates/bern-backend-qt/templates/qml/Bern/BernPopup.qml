// Bern Qt 6 native Popup wrapper for popovers and dropdown menus.
// Preserves org.kde.desktop (Breeze) / Fusion popup surface by default;
// applies custom translucent/bordered background only when hasCustomBg is true.
import QtQuick
import QtQuick.Controls

Popup {
    id: root

    property bool hasCustomBg: false
    property color bgColor: "transparent"
    property color borderColor: "transparent"
    property real borderWidth: 1
    property real cornerRadius: 8
    property bool closeOnEscape: true
    property bool closeOnOutsideClick: true

    readonly property alias contentHost: popupContent

    signal closedByUser()

    property bool _programmaticClose: false
    property Item _nativeBackground: null
    property Item _customBgInstance: null

    padding: 0
    focus: true
    dim: false
    modal: false

    closePolicy: {
        var policy = Popup.NoAutoClose
        if (closeOnEscape) policy |= Popup.CloseOnEscape
        if (closeOnOutsideClick) policy |= Popup.CloseOnPressOutside
        return policy
    }

    function dismissProgrammatically() {
        _programmaticClose = true
        close()
        _programmaticClose = false
    }

    function clampToOverlay() {
        var ov = parent
        if (!ov) return
        var ow = ov.width
        var oh = ov.height
        if (ow <= 0 || oh <= 0) return
        var margin = 8
        var pw = Math.max(width, implicitWidth)
        var ph = Math.max(height, implicitHeight)
        if (pw > 0) {
            var maxX = Math.max(margin, ow - pw - margin)
            var clampedX = Math.max(margin, Math.min(x, maxX))
            if (Math.abs(x - clampedX) >= 0.5) x = clampedX
        }
        if (ph > 0) {
            var maxY = Math.max(margin, oh - ph - margin)
            var clampedY = Math.max(margin, Math.min(y, maxY))
            if (Math.abs(y - clampedY) >= 0.5) y = clampedY
        }
    }

    onOpened: clampToOverlay()
    onWidthChanged: if (opened) clampToOverlay()
    onHeightChanged: if (opened) clampToOverlay()
    onImplicitWidthChanged: if (opened) clampToOverlay()
    onImplicitHeightChanged: if (opened) clampToOverlay()

    Connections {
        target: root.parent
        ignoreUnknownSignals: true
        function onWidthChanged() { if (root.opened) root.clampToOverlay() }
        function onHeightChanged() { if (root.opened) root.clampToOverlay() }
    }

    onClosed: {
        if (!_programmaticClose) {
            closedByUser()
        }
    }

    Component {
        id: customPopupBg
        Rectangle {
            radius: root.cornerRadius
            color: root.hasCustomBg ? root.bgColor : root.palette.window
            border.color: root.borderColor.a > 0 ? root.borderColor : root.palette.mid
            border.width: root.borderWidth
        }
    }

    function _syncBackground() {
        if (!_nativeBackground) return
        if (hasCustomBg) {
            if (!_customBgInstance) {
                _customBgInstance = customPopupBg.createObject(root)
            }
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
        id: popupContent
        implicitWidth: Math.max(48, childrenRect.width)
        implicitHeight: Math.max(24, childrenRect.height)
    }
}
