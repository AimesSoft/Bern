// Bern Qt 6 native Button wrapper. Inherits org.kde.desktop (Breeze) / Fusion
// native visuals by default and only overrides background/contentItem when
// explicit Bern style! overrides or custom child content are provided.
import QtQuick
import QtQuick.Controls

Button {
    id: root

    property string iconName: ""
    property url iconSource: ""
    property int iconPx: 16
    property string prominence: "standard" // "standard" | "primary" | "accent" | "quiet" | "subtle" | "destructive"
    property bool capsule: false
    property bool flatStyle: false
    property bool hasCustomBg: false
    property color bgColor: "transparent"
    property bool hasCustomFg: false
    property color fgColor: "transparent"
    property color borderColor: "transparent"
    property real borderWidth: 0
    property real cornerRadius: -1
    property real hoverScale: 1.0
    property real pressScale: 1.0
    property bool hasCustomContent: false

    readonly property alias contentHost: customContentHost

    property Item _nativeBackground: null
    property Item _nativeContentItem: null
    property bool _initialized: false
    property bool _nativeBgHidden: false
    property Item _customBgInstance: null
    property Item _styledContentInstance: null

    readonly property bool isPrimary: prominence === "primary" || prominence === "prominent" || prominence === "accent"
    readonly property bool isDestructive: prominence === "destructive"
    readonly property bool hasIconUrl: iconSource.toString().length > 0
    readonly property bool useCustomContent: hasCustomContent || customContentHost.children.length > 0
    readonly property bool useCustomBg: hasCustomBg || useCustomContent || capsule || borderWidth > 0 || cornerRadius >= 0 || isDestructive
    readonly property bool useStyledContent: !useCustomContent && (useCustomBg || hasIconUrl || hasCustomFg)

    highlighted: isPrimary
    flat: flatStyle || prominence === "quiet" || prominence === "subtle"

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: useCustomContent ? 0 : (useCustomBg ? (text.length > 0 ? 8 : 2) : 8)
    rightPadding: useCustomContent ? 0 : (useCustomBg ? (text.length > 0 ? 8 : 2) : 8)
    topPadding: useCustomContent ? 0 : (useCustomBg ? 2 : 4)
    bottomPadding: useCustomContent ? 0 : (useCustomBg ? 2 : 4)

    icon.name: iconName
    icon.source: iconSource
    icon.color: hasCustomFg ? fgColor : "transparent"

    scale: pressed ? pressScale : (hovered ? hoverScale : 1.0)
    Behavior on scale {
        enabled: root.hoverScale !== 1.0 || root.pressScale !== 1.0
        NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
    }

    Item {
        id: customContentHost
        visible: root.useCustomContent
        implicitWidth: childrenRect.width
        implicitHeight: childrenRect.height
        onChildrenChanged: root._syncContentItem()
    }

    Component {
        id: styledContentComponent
        Item {
            implicitWidth: contentRow.implicitWidth
            implicitHeight: contentRow.implicitHeight
            Row {
                id: contentRow
                anchors.centerIn: parent
                spacing: (root.hasIconUrl && root.text.length > 0) ? 5 : 0
                Image {
                    visible: root.hasIconUrl
                    source: root.iconSource
                    width: root.iconPx
                    height: root.iconPx
                    sourceSize.width: Math.max(16, root.iconPx * 2)
                    sourceSize.height: Math.max(16, root.iconPx * 2)
                    fillMode: Image.PreserveAspectFit
                    anchors.verticalCenter: parent.verticalCenter
                    mipmap: true
                    smooth: true
                }
                Text {
                    visible: root.text.length > 0
                    text: root.text
                    font: root.font
                    color: {
                        if (root.hasCustomFg) return root.fgColor
                        if (root.isDestructive) return "#ffffff"
                        if (root.isPrimary) return root.palette.highlightedText
                        return root.enabled ? root.palette.buttonText : root.palette.placeholderText
                    }
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight
                }
            }
        }
    }

    Component {
        id: customBgComponent
        Rectangle {
            implicitWidth: 0
            implicitHeight: 0
            radius: root.capsule ? (height / 2) : (root.cornerRadius >= 0 ? root.cornerRadius : 5)
            color: {
                if ((root.flat || root.useCustomContent) && !root.hasCustomBg && !root.isPrimary && !root.isDestructive) {
                    if (root.down) return Qt.rgba(root.palette.windowText.r, root.palette.windowText.g, root.palette.windowText.b, 0.14)
                    if (root.hovered) return Qt.rgba(root.palette.windowText.r, root.palette.windowText.g, root.palette.windowText.b, 0.08)
                    return "transparent"
                }
                var base = root.hasCustomBg
                    ? root.bgColor
                    : (root.isDestructive ? Qt.rgba(0.84, 0.22, 0.22, 1.0)
                       : (root.isPrimary ? root.palette.highlight : root.palette.button))
                if (!root.enabled) return Qt.rgba(base.r, base.g, base.b, base.a * 0.5)
                if (root.down) return base.a < 0.01
                    ? Qt.rgba(root.palette.windowText.r, root.palette.windowText.g, root.palette.windowText.b, 0.14)
                    : Qt.darker(base, 1.12)
                if (root.hovered) return base.a < 0.01
                    ? Qt.rgba(root.palette.windowText.r, root.palette.windowText.g, root.palette.windowText.b, 0.08)
                    : Qt.lighter(base, 1.08)
                return base
            }
            border.color: root.borderWidth > 0 ? root.borderColor : ((!root.flat && !root.useCustomContent && !root.isPrimary && !root.isDestructive && !root.hasCustomBg) ? root.palette.mid : "transparent")
            border.width: root.borderWidth > 0 ? root.borderWidth : ((!root.flat && !root.useCustomContent && !root.isPrimary && !root.isDestructive && !root.hasCustomBg) ? 1 : 0)
        }
    }

    function _syncBackground() {
        if (!_initialized) return
        if (useCustomBg) {
            if (!_customBgInstance) {
                _customBgInstance = customBgComponent.createObject(root)
            }
            if (_nativeBackground) {
                _nativeBackground.visible = false
                _nativeBgHidden = true
            }
            if (_customBgInstance) {
                _customBgInstance.visible = true
                if (background !== _customBgInstance) background = _customBgInstance
            }
        } else {
            if (_customBgInstance) _customBgInstance.visible = false
            if (_nativeBackground) {
                if (_nativeBgHidden) {
                    _nativeBackground.visible = Qt.binding(function() {
                        return !root.flat || root.down || root.checked || root.highlighted
                    })
                    _nativeBgHidden = false
                }
                if (background !== _nativeBackground) background = _nativeBackground
            }
        }
    }

    function _syncContentItem() {
        if (!_initialized) return
        if (useCustomContent) {
            if (_nativeContentItem) _nativeContentItem.visible = false
            if (_styledContentInstance) _styledContentInstance.visible = false
            customContentHost.visible = true
            if (contentItem !== customContentHost) {
                contentItem = customContentHost
            }
        } else if (useStyledContent) {
            if (!_styledContentInstance) {
                _styledContentInstance = styledContentComponent.createObject(root)
            }
            if (_nativeContentItem) _nativeContentItem.visible = false
            customContentHost.visible = false
            if (_styledContentInstance) {
                _styledContentInstance.visible = true
                if (contentItem !== _styledContentInstance) contentItem = _styledContentInstance
            }
        } else {
            if (_styledContentInstance) _styledContentInstance.visible = false
            customContentHost.visible = false
            if (_nativeContentItem) {
                _nativeContentItem.visible = true
                if (contentItem !== _nativeContentItem) contentItem = _nativeContentItem
            }
        }
    }

    Component.onCompleted: {
        _nativeBackground = background
        _nativeContentItem = contentItem
        _initialized = true
        _syncBackground()
        _syncContentItem()
    }

    onUseCustomBgChanged: { _syncBackground(); _syncContentItem() }
    onUseCustomContentChanged: _syncContentItem()
    onUseStyledContentChanged: _syncContentItem()
    onHasCustomFgChanged: _syncContentItem()
    onFgColorChanged: _syncContentItem()
}
