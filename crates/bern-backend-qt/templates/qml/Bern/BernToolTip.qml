// Bern Qt 6 native tooltip card shared by generated Tooltip() and native controls.
// A single-stage Popup: title + optional shortcut + optional detail, delayed as a whole.
import QtQuick
import QtQuick.Controls

Popup {
    id: root

    property string labelText: ""
    property string detailText: ""
    property string shortcutText: ""
    property Item anchorItem: null
    property string placement: "above"
    property real showDelay: 500

    property bool _hasDetail: detailText.trim().length > 0
    property bool _hasKeys: shortcutText.length > 0
    property var _scheduledAnchor: null
    property string _scheduledLabel: ""
    property string _scheduledDetail: ""
    property string _scheduledKeys: ""

    padding: 0
    focus: false
    modal: false
    dim: false
    closePolicy: Popup.CloseOnEscape

    readonly property color surfaceColor: palette.alternateBase
    readonly property color textColor: palette.windowText
    readonly property color mutedColor: Qt.rgba(textColor.r, textColor.g, textColor.b, 0.72)
    readonly property color borderColor: palette.mid
    readonly property color keySurface: palette.base

    implicitWidth: card.implicitWidth
    implicitHeight: card.implicitHeight
    width: implicitWidth
    height: implicitHeight

    function positionAtAnchor() {
        if (!anchorItem || !parent) return
        if (parent.width <= 0 || parent.height <= 0) return
        var p = anchorItem.mapToItem(parent, 0, 0)
        var margin = 8
        var gap = 6
        var w = Math.max(root.width, root.implicitWidth)
        var h = Math.max(root.height, root.implicitHeight)
        var x = Math.max(margin, Math.min(p.x, parent.width - w - margin))
        var above = root.placement !== "below"
        var y = above ? p.y - h - gap : p.y + anchorItem.height + gap
        if (above && y < margin) {
            y = p.y + anchorItem.height + gap
        } else if (!above && y + h > parent.height - margin
                   && p.y - h - gap >= margin) {
            y = p.y - h - gap
        }
        y = Math.max(margin, Math.min(y, parent.height - h - margin))
        root.x = x
        root.y = y
    }

    function present() {
        var same = root._scheduledAnchor === root.anchorItem
            && root._scheduledLabel === root.labelText
            && root._scheduledDetail === root.detailText
            && root._scheduledKeys === root.shortcutText
        if (root.opened && same) {
            root.positionAtAnchor()
            return
        }
        if (showTimer.running && same) return
        showTimer.stop()
        if (root.opened) root.close()
        root._scheduledAnchor = root.anchorItem
        root._scheduledLabel = root.labelText
        root._scheduledDetail = root.detailText
        root._scheduledKeys = root.shortcutText
        if (root.showDelay <= 0) {
            root.open()
            root.positionAtAnchor()
        } else {
            showTimer.restart()
        }
    }

    function hideNow() {
        showTimer.stop()
        _scheduledAnchor = null
        if (opened) close()
    }

    Timer {
        id: showTimer
        interval: Math.max(0, root.showDelay)
        repeat: false
        onTriggered: {
            if (!root.anchorItem || !root.anchorItem.visible || !root.parent) return
            root.open()
            root.positionAtAnchor()
        }
    }

    onOpened: Qt.callLater(root.positionAtAnchor)
    onWidthChanged: if (opened) positionAtAnchor()
    onHeightChanged: if (opened) positionAtAnchor()
    onClosed: {
        showTimer.stop()
        _scheduledAnchor = null
    }

    Connections {
        target: root.parent
        ignoreUnknownSignals: true
        function onWidthChanged() { if (root.opened) root.positionAtAnchor() }
        function onHeightChanged() { if (root.opened) root.positionAtAnchor() }
    }

    contentItem: Rectangle {
        id: card
        implicitWidth: layout.width + 18
        implicitHeight: layout.implicitHeight + 12
        color: root.surfaceColor
        border.color: root.borderColor
        border.width: 1
        radius: 6

        Column {
            id: layout
            x: 9
            y: 6
            spacing: 4
            width: root._hasDetail
                ? 280
                : Math.min(
                    280,
                    Math.max(
                        (titleText.visible ? titleText.implicitWidth : 0)
                            + (root._hasKeys ? keyCap.width + (titleText.visible ? header.spacing : 0) : 0),
                        0
                    )
                )

            Row {
                id: header
                width: parent.width
                spacing: 6

                Text {
                    id: titleText
                    text: root.labelText
                    visible: text.length > 0
                    color: root.textColor
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    wrapMode: Text.Wrap
                    width: root._hasKeys
                        ? Math.max(0, parent.width - keyCap.width - parent.spacing)
                        : parent.width
                }

                Rectangle {
                    id: keyCap
                    visible: root._hasKeys
                    width: keyLabel.implicitWidth + 10
                    height: keyLabel.implicitHeight + 2
                    radius: 4
                    color: root.keySurface
                    border.width: 1
                    border.color: root.borderColor

                    Text {
                        id: keyLabel
                        anchors.centerIn: parent
                        text: root.shortcutText
                        color: root.textColor
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }
            }

            Text {
                text: root.detailText
                visible: root._hasDetail
                width: parent.width
                color: root.mutedColor
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
        }
    }
}
