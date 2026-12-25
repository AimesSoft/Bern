// Bern Qt 6 native SplitView wrapper supporting horizontal/vertical orientation,
// ratio sync, and min/max constraints without layout-time feedback loops.
import QtQuick
import QtQuick.Controls

SplitView {
    id: root

    property real ratio: 0.3
    property real firstMinSize: 120
    property real secondMinSize: 160
    property real firstMaxSize: -1
    property real secondMaxSize: -1
    property bool firstCollapsed: false
    property bool secondCollapsed: false

    readonly property alias firstHost: paneFirst
    readonly property alias secondHost: paneSecond

    signal ratioChangedByUser(real ratio)

    property bool _applyingRatio: false
    orientation: Qt.Horizontal

    handle: Item {
        implicitWidth: root.orientation === Qt.Horizontal ? 5 : root.width
        implicitHeight: root.orientation === Qt.Vertical ? 5 : root.height
        Rectangle {
            anchors.centerIn: parent
            width: root.orientation === Qt.Horizontal ? 1 : parent.width
            height: root.orientation === Qt.Vertical ? 1 : parent.height
            color: SplitHandle.pressed
                ? root.palette.highlight
                : (SplitHandle.hovered
                    ? Qt.rgba(root.palette.windowText.r, root.palette.windowText.g, root.palette.windowText.b, 0.28)
                    : Qt.rgba(root.palette.windowText.r, root.palette.windowText.g, root.palette.windowText.b, 0.12))
        }
    }

    function _totalExtent() {
        return orientation === Qt.Horizontal ? width : height
    }

    function _effectiveFirstMin() {
        var total = _totalExtent()
        var handleSize = 5
        var usable = total - handleSize
        var minSum = Math.max(0, firstMinSize) + Math.max(0, secondMinSize)
        if (total > handleSize && usable < minSum && minSum > 0) {
            return Math.max(0, usable * (Math.max(0, firstMinSize) / minSum))
        }
        return Math.max(0, firstMinSize)
    }

    function _effectiveSecondMin() {
        var total = _totalExtent()
        var handleSize = 5
        var usable = total - handleSize
        var minSum = Math.max(0, firstMinSize) + Math.max(0, secondMinSize)
        if (total > handleSize && usable < minSum && minSum > 0) {
            return Math.max(0, usable * (Math.max(0, secondMinSize) / minSum))
        }
        return Math.max(0, secondMinSize)
    }

    function _applyRatio() {
        var total = _totalExtent()
        if (total <= 1 || firstCollapsed || secondCollapsed) return
        var clamped = Math.max(0.05, Math.min(0.95, ratio))
        var handleSize = 5
        var usable = Math.max(1, total - handleSize)
        var effMinA = _effectiveFirstMin()
        var effMinB = _effectiveSecondMin()
        var target = usable * clamped
        if (effMinB > 0) target = Math.min(target, Math.max(effMinA, usable - effMinB))
        if (effMinA > 0) target = Math.max(effMinA, target)
        if (firstMaxSize > 0) target = Math.min(firstMaxSize, target)
        _applyingRatio = true
        if (orientation === Qt.Horizontal) {
            paneFirst.SplitView.preferredWidth = target
        } else {
            paneFirst.SplitView.preferredHeight = target
        }
        _applyingRatio = false
    }

    onRatioChanged: _applyRatio()
    onWidthChanged: if (orientation === Qt.Horizontal) _applyRatio()
    onHeightChanged: if (orientation === Qt.Vertical) _applyRatio()
    onOrientationChanged: _applyRatio()

    Item {
        id: paneFirst
        visible: !root.firstCollapsed
        clip: true
        SplitView.minimumWidth: root.orientation === Qt.Horizontal ? (root.firstCollapsed ? 0 : root._effectiveFirstMin()) : 0
        SplitView.minimumHeight: root.orientation === Qt.Vertical ? (root.firstCollapsed ? 0 : root._effectiveFirstMin()) : 0
        SplitView.maximumWidth: (root.orientation === Qt.Horizontal && root.firstMaxSize > 0) ? root.firstMaxSize : Number.POSITIVE_INFINITY
        SplitView.maximumHeight: (root.orientation === Qt.Vertical && root.firstMaxSize > 0) ? root.firstMaxSize : Number.POSITIVE_INFINITY
        SplitView.preferredWidth: root.orientation === Qt.Horizontal ? Math.max(root.firstMinSize, root.width * root.ratio) : root.width
        SplitView.preferredHeight: root.orientation === Qt.Vertical ? Math.max(root.firstMinSize, root.height * root.ratio) : root.height

        onWidthChanged: {
            if (root._applyingRatio || root.orientation !== Qt.Horizontal || root.width <= 1 || !root.resizing) return
            var next = Math.max(0.05, Math.min(0.95, width / root.width))
            if (Math.abs(next - root.ratio) > 0.002) {
                root._applyingRatio = true
                root.ratio = next
                root._applyingRatio = false
                root.ratioChangedByUser(next)
            }
        }
        onHeightChanged: {
            if (root._applyingRatio || root.orientation !== Qt.Vertical || root.height <= 1 || !root.resizing) return
            var next = Math.max(0.05, Math.min(0.95, height / root.height))
            if (Math.abs(next - root.ratio) > 0.002) {
                root._applyingRatio = true
                root.ratio = next
                root._applyingRatio = false
                root.ratioChangedByUser(next)
            }
        }
    }

    Item {
        id: paneSecond
        visible: !root.secondCollapsed
        clip: true
        SplitView.fillWidth: root.orientation === Qt.Horizontal
        SplitView.fillHeight: root.orientation === Qt.Vertical
        SplitView.minimumWidth: root.orientation === Qt.Horizontal ? (root.secondCollapsed ? 0 : root._effectiveSecondMin()) : 0
        SplitView.minimumHeight: root.orientation === Qt.Vertical ? (root.secondCollapsed ? 0 : root._effectiveSecondMin()) : 0
        SplitView.maximumWidth: (root.orientation === Qt.Horizontal && root.secondMaxSize > 0) ? root.secondMaxSize : Number.POSITIVE_INFINITY
        SplitView.maximumHeight: (root.orientation === Qt.Vertical && root.secondMaxSize > 0) ? root.secondMaxSize : Number.POSITIVE_INFINITY
    }
}
