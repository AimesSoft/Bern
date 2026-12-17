// Bern Qt 6 native Dialog wrapper for modals and alerts.
// Supports dim overlay, full-cover mode, adaptive sizing, and Esc dismissal.
import QtQuick
import QtQuick.Controls

Dialog {
    id: root

    property bool cover: false
    property bool closeOnEscape: true
    property bool closeOnOutsideClick: false
    property real contentPadding: 12
    property real preferredWidth: 0
    property real preferredHeight: 0
    property bool hasCustomBg: false
    property color bgColor: "transparent"
    property color borderColor: "transparent"
    property real borderWidth: 1
    property real cornerRadius: 10

    readonly property alias contentHost: dialogContent

    signal closedByUser()

    property bool _programmaticClose: false
    property Item _nativeBackground: null
    property Item _customBgInstance: null

    modal: true
    dim: true
    focus: true
    anchors.centerIn: Overlay.overlay
    padding: cover ? 0 : contentPadding

    width: cover
        ? (Overlay.overlay ? Overlay.overlay.width : 640)
        : Math.min(Overlay.overlay ? Math.max(280, Overlay.overlay.width - 32) : 1200,
                   preferredWidth > 0 ? preferredWidth : Math.max(280, dialogContent.implicitWidth + leftPadding + rightPadding))
    height: cover
        ? (Overlay.overlay ? Overlay.overlay.height : 480)
        : Math.min(Overlay.overlay ? Math.max(120, Overlay.overlay.height - 32) : 900,
                   preferredHeight > 0 ? preferredHeight : Math.max(120, dialogContent.implicitHeight + topPadding + bottomPadding))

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

    onClosed: {
        if (!_programmaticClose) {
            closedByUser()
        }
    }

    Component {
        id: customDialogBg
        Rectangle {
            radius: root.cover ? 0 : root.cornerRadius
            color: root.hasCustomBg ? root.bgColor : root.palette.window
            border.color: root.cover ? "transparent" : (root.borderColor.a > 0 ? root.borderColor : root.palette.mid)
            border.width: root.cover ? 0 : root.borderWidth
        }
    }

    function _syncBackground() {
        if (!_nativeBackground) return
        if (hasCustomBg || cover) {
            if (!_customBgInstance) {
                _customBgInstance = customDialogBg.createObject(root)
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
    onCoverChanged: _syncBackground()

    contentItem: Item {
        id: dialogContent
        clip: true
        implicitWidth: childrenRect.width
        implicitHeight: childrenRect.height
    }
}
