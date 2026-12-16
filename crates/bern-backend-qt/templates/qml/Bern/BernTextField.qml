// Bern Qt 6 native TextField / TextArea wrapper. Keeps native Qt Quick Controls 2
// input styling by default and only overrides background/color when style! sets it.
import QtQuick
import QtQuick.Controls

Item {
    id: root

    property bool multiline: false
    property int echoMode: TextInput.Normal
    property string placeholderText: ""
    property bool readOnly: false
    property bool selectByMouse: true
    property string text: ""
    property int wrapMode: TextEdit.Wrap
    property bool hasCustomBg: false
    property color bgColor: "transparent"
    property bool hasCustomFg: false
    property color fgColor: "transparent"
    property color borderColor: "transparent"
    property real borderWidth: 0
    property real cornerRadius: -1
    property font font: singleLine.font

    readonly property Item activeEditor: multiline ? multiLine : singleLine
    readonly property bool editorActiveFocus: multiline ? multiLine.activeFocus : singleLine.activeFocus

    signal accepted()
    signal textEditedByUser(string value)

    property bool _syncing: false

    implicitWidth: multiline ? 240 : singleLine.implicitWidth
    implicitHeight: multiline ? 96 : singleLine.implicitHeight

    function focusEditor() {
        activeEditor.forceActiveFocus()
    }

    function selectAll() {
        activeEditor.selectAll()
    }

    function clear() {
        text = ""
    }

    onTextChanged: {
        if (_syncing) return
        _syncing = true
        if (singleLine.text !== text) singleLine.text = text
        if (multiLine.text !== text) multiLine.text = text
        _syncing = false
    }

    TextField {
        id: singleLine
        anchors.fill: parent
        visible: !root.multiline
        enabled: root.enabled && !root.multiline
        echoMode: root.echoMode
        placeholderText: root.placeholderText
        readOnly: root.readOnly
        selectByMouse: root.selectByMouse
        font: root.font

        property Item nativeBg: null
        property Item customBg: null
        readonly property bool wantCustomBg: root.hasCustomBg || root.borderWidth > 0 || root.cornerRadius >= 0

        Component {
            id: singleCustomBg
            Rectangle {
                radius: root.cornerRadius >= 0 ? root.cornerRadius : 6
                color: root.hasCustomBg ? root.bgColor : singleLine.palette.base
                border.color: root.borderWidth > 0
                    ? root.borderColor
                    : (singleLine.activeFocus ? singleLine.palette.highlight : singleLine.palette.mid)
                border.width: root.borderWidth > 0 ? root.borderWidth : 1
            }
        }

        function syncStyle() {
            if (nativeBg) {
                if (wantCustomBg) {
                    if (!customBg) customBg = singleCustomBg.createObject(singleLine)
                    nativeBg.visible = false
                    if (customBg) {
                        customBg.visible = true
                        if (background !== customBg) background = customBg
                    }
                } else {
                    if (customBg) customBg.visible = false
                    nativeBg.visible = true
                    if (background !== nativeBg) background = nativeBg
                }
            }
            if (root.hasCustomFg) {
                color = root.fgColor
            }
        }

        Component.onCompleted: {
            nativeBg = background
            syncStyle()
            if (text !== root.text) text = root.text
        }
        onWantCustomBgChanged: syncStyle()

        onTextChanged: {
            if (root._syncing || root.multiline) return
            root._syncing = true
            root.text = text
            root._syncing = false
            root.textEditedByUser(text)
        }
        onAccepted: root.accepted()
    }

    ScrollView {
        id: multiScroll
        anchors.fill: parent
        visible: root.multiline
        enabled: root.enabled && root.multiline
        clip: true

        TextArea {
            id: multiLine
            placeholderText: root.placeholderText
            readOnly: root.readOnly
            selectByMouse: root.selectByMouse
            wrapMode: root.wrapMode
            font: root.font

            property Item nativeBg: null
            property Item customBg: null
            readonly property bool wantCustomBg: root.hasCustomBg || root.borderWidth > 0 || root.cornerRadius >= 0

            Component {
                id: multiCustomBg
                Rectangle {
                    radius: root.cornerRadius >= 0 ? root.cornerRadius : 6
                    color: root.hasCustomBg ? root.bgColor : multiLine.palette.base
                    border.color: root.borderWidth > 0
                        ? root.borderColor
                        : (multiLine.activeFocus ? multiLine.palette.highlight : multiLine.palette.mid)
                    border.width: root.borderWidth > 0 ? root.borderWidth : 1
                }
            }

            function syncStyle() {
                if (nativeBg) {
                    if (wantCustomBg) {
                        if (!customBg) customBg = multiCustomBg.createObject(multiLine)
                        nativeBg.visible = false
                        if (customBg) {
                            customBg.visible = true
                            if (background !== customBg) background = customBg
                        }
                    } else {
                        if (customBg) customBg.visible = false
                        nativeBg.visible = true
                        if (background !== nativeBg) background = nativeBg
                    }
                }
                if (root.hasCustomFg) {
                    color = root.fgColor
                }
            }

            Component.onCompleted: {
                nativeBg = background
                syncStyle()
                if (text !== root.text) text = root.text
            }
            onWantCustomBgChanged: syncStyle()

            onTextChanged: {
                if (root._syncing || !root.multiline) return
                root._syncing = true
                root.text = text
                root._syncing = false
                root.textEditedByUser(text)
            }
        }
    }

    onHasCustomFgChanged: {
        singleLine.syncStyle()
        multiLine.syncStyle()
    }
    onFgColorChanged: {
        singleLine.syncStyle()
        multiLine.syncStyle()
    }
}
