// Bern Qt 6 native ComboBox wrapper. Preserves org.kde.desktop (Breeze) / Fusion
// native dropdown appearance while exposing placeholderText and activatedIndex.
import QtQuick
import QtQuick.Controls

ComboBox {
    id: root

    property string placeholderText: ""

    signal activatedIndex(int index)

    displayText: (currentIndex >= 0 || editable) ? currentText : placeholderText

    onActivated: function(index) {
        root.activatedIndex(index)
    }

    Component.onCompleted: {
        if (editable && contentItem && contentItem.hasOwnProperty("placeholderText")) {
            contentItem.placeholderText = Qt.binding(function() { return root.placeholderText })
        }
    }
}
