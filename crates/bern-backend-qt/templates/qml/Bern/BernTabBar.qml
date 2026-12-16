// Bern Qt 6 native TabBar wrapper with dynamic icon/title/badge TabButtons
// and a trailing accessory host.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: root

    // Array of { title: string, iconName?: string, iconSource?: url, badge?: string, enabled?: bool, closable?: bool }
    property var tabs: []
    property int currentIndex: 0

    readonly property alias tabBar: nativeTabBar
    readonly property alias accessoryHost: rightAccessory

    signal tabSelected(int index)
    signal tabClosed(int index)

    property bool _syncing: false

    implicitWidth: row.implicitWidth
    implicitHeight: Math.max(nativeTabBar.implicitHeight, rightAccessory.implicitHeight)

    onCurrentIndexChanged: {
        if (_syncing) return
        if (currentIndex >= 0 && currentIndex < nativeTabBar.count && nativeTabBar.currentIndex !== currentIndex) {
            _syncing = true
            nativeTabBar.currentIndex = currentIndex
            _syncing = false
        }
    }

    RowLayout {
        id: row
        anchors.fill: parent
        spacing: 4

        TabBar {
            id: nativeTabBar
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignVCenter

            onCurrentIndexChanged: {
                if (root._syncing) return
                if (currentIndex !== root.currentIndex) {
                    root._syncing = true
                    root.currentIndex = currentIndex
                    root._syncing = false
                    root.tabSelected(currentIndex)
                }
            }

            Repeater {
                model: root.tabs

                TabButton {
                    id: tabBtn
                    required property var modelData
                    required property int index

                    width: implicitWidth
                    enabled: modelData && modelData.enabled !== undefined ? !!modelData.enabled : true
                    text: {
                        var title = (modelData && modelData.title) ? String(modelData.title) : ""
                        var badge = (modelData && modelData.badge) ? String(modelData.badge) : ""
                        return badge.length > 0 ? (title + " (" + badge + ")") : title
                    }
                    icon.name: (modelData && modelData.iconName) ? String(modelData.iconName) : ""
                    icon.source: (modelData && modelData.iconSource) ? modelData.iconSource : ""

                    onClicked: {
                        if (root.currentIndex !== index) {
                            root._syncing = true
                            root.currentIndex = index
                            root._syncing = false
                        }
                        root.tabSelected(index)
                    }
                }
            }
        }

        Item {
            id: rightAccessory
            visible: children.length > 0
            Layout.alignment: Qt.AlignVCenter
            implicitWidth: childrenRect.width
            implicitHeight: childrenRect.height
        }
    }
}
