import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Window 2.15
import SddmComponents 2.0

Rectangle {
    id: root
    width: Screen.width
    height: Screen.height
    color: "#090d14"
    focus: true
    property string errorText: ""
    property int selectedSession: sessionBox.currentIndex < 0 ? 0 : sessionBox.currentIndex

    Image {
        id: logo
        source: "logo.svg"
        width: 112; height: 112
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.5 - height * 0.5
        opacity: 0; scale: 0.82
        fillMode: Image.PreserveAspectFit
        Behavior on y { NumberAnimation { duration: 900; easing.type: Easing.InOutCubic } }
        Behavior on width { NumberAnimation { duration: 750; easing.type: Easing.InOutCubic } }
        Behavior on height { NumberAnimation { duration: 750; easing.type: Easing.InOutCubic } }
        Behavior on opacity { NumberAnimation { duration: 350 } }
        Behavior on scale { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
    }

    Rectangle {
        id: progressTrack
        width: Math.min(root.width * 0.34, 420)
        height: 3; radius: 2
        color: "#28313d"
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.35 + 88
        opacity: 0
        Rectangle {
            id: progressFill
            width: 0; height: parent.height; radius: parent.radius
            gradient: Gradient {
                GradientStop { position: 0; color: "#48c6c2" }
                GradientStop { position: 1; color: "#f08b79" }
            }
        }
    }

    Column {
        id: credentials
        width: Math.min(root.width * 0.82, 360)
        spacing: 12
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.5 + 10
        opacity: 0; scale: 0.97
        Behavior on y { NumberAnimation { duration: 850; easing.type: Easing.InOutCubic } }
        Behavior on opacity { NumberAnimation { duration: 500 } }
        Behavior on scale { NumberAnimation { duration: 650; easing.type: Easing.OutCubic } }

        TextField {
            id: userField
            width: parent.width; height: 2; opacity: 0
            placeholderText: qsTr("Username")
            text: userModel.lastUser
            color: "#f2f5f8"; palette.placeholderText: "#8793a3"
            font.pixelSize: 16; leftPadding: 18
            background: Rectangle {
                radius: 12; color: "#151d28"
                border.width: userField.activeFocus ? 1.5 : 1
                border.color: userField.activeFocus ? "#55c9c3" : "#293545"
            }
            onAccepted: passwordField.forceActiveFocus()
        }
        TextField {
            id: passwordField
            width: parent.width; height: 2; opacity: 0
            placeholderText: qsTr("Password")
            echoMode: TextInput.Password
            color: "#f2f5f8"; palette.placeholderText: "#8793a3"
            font.pixelSize: 16; leftPadding: 18
            background: Rectangle {
                radius: 12; color: "#151d28"
                border.width: passwordField.activeFocus ? 1.5 : 1
                border.color: passwordField.activeFocus ? "#55c9c3" : "#293545"
            }
            onAccepted: root.doLogin()
        }
        ComboBox {
            id: sessionBox
            width: parent.width; height: 40
            model: sessionModel
            textRole: "name"
            visible: count > 1
            currentIndex: sessionModel.lastIndex
            background: Rectangle { radius: 10; color: "#111923"; border.color: "#293545" }
            contentItem: Text {
                leftPadding: 14; text: sessionBox.displayText
                color: "#b9c4d1"; verticalAlignment: Text.AlignVCenter
                font.pixelSize: 13
            }
        }
        Text {
            width: parent.width; text: root.errorText
            color: "#f08b79"; font.pixelSize: 13
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap; visible: text.length > 0
        }
        Button {
            width: parent.width; height: 48
            text: qsTr("Sign in")
            onClicked: root.doLogin()
            contentItem: Text {
                text: parent.text; color: "#071116"
                font.pixelSize: 15; font.weight: Font.DemiBold
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 12
                gradient: Gradient {
                    GradientStop { position: 0; color: "#59d0c7" }
                    GradientStop { position: 1; color: "#e99182" }
                }
            }
        }
    }

    Text {
        id: brand
        text: "tackintosh"; color: "#f2f5f8"
        font.pixelSize: 21; font.weight: Font.Medium
        anchors.horizontalCenter: parent.horizontalCenter
        y: logo.y + 118; opacity: logo.opacity
        Behavior on y { NumberAnimation { duration: 850; easing.type: Easing.InOutCubic } }
        Behavior on opacity { NumberAnimation { duration: 450 } }
    }

    Row {
        id: systemControls
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 42
        spacing: 28
        opacity: 0; y: root.height + 20
        Behavior on opacity { NumberAnimation { duration: 550 } }
        Behavior on y { NumberAnimation { duration: 850; easing.type: Easing.OutCubic } }
        Repeater {
            model: [
                { label: qsTr("Switch user"), action: "switch" },
                { label: qsTr("Sleep"), action: "sleep" },
                { label: qsTr("Restart"), action: "restart" },
                { label: qsTr("Shut down"), action: "poweroff" }
            ]
            delegate: Button {
                required property var modelData
                text: modelData.label
                flat: true
                onClicked: {
                    if (modelData.action === "switch") {
                        userField.text = ""; passwordField.text = ""
                        userField.forceActiveFocus()
                    } else if (modelData.action === "sleep") sddm.suspend()
                    else if (modelData.action === "restart") sddm.reboot()
                    else if (modelData.action === "poweroff") sddm.powerOff()
                }
                contentItem: Text {
                    text: parent.text
                    color: parent.hovered ? "#59d0c7" : "#aab6c4"
                    font.pixelSize: 13
                    horizontalAlignment: Text.AlignHCenter
                }
            }
        }
    }

    function doLogin() {
        if (!userField.text.length || !passwordField.text.length) {
            errorText = qsTr("Enter your username and password.")
            return
        }
        errorText = ""
        sddm.login(userField.text, passwordField.text, selectedSession)
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.errorText = qsTr("Login failed. Check your credentials and try again.")
            passwordField.text = ""
            passwordField.forceActiveFocus()
        }
    }

    SequentialAnimation {
        running: true
        ScriptAction { script: { logo.opacity = 1; progressTrack.opacity = 1 } }
        PauseAnimation { duration: 350 }
        NumberAnimation {
            target: progressFill; property: "width"
            to: progressTrack.width; duration: 1500
            easing.type: Easing.InOutSine
        }
        ParallelAnimation {
            NumberAnimation { target: progressTrack; property: "y"; to: root.height * 0.42 + 26; duration: 500; easing.type: Easing.InOutCubic }
            NumberAnimation { target: progressTrack; property: "opacity"; to: 0; duration: 550 }
            NumberAnimation { target: userField; property: "height"; to: 52; duration: 650; easing.type: Easing.OutCubic }
            NumberAnimation { target: passwordField; property: "height"; to: 52; duration: 750; easing.type: Easing.OutCubic }
            NumberAnimation { target: userField; property: "opacity"; to: 1; duration: 450 }
            NumberAnimation { target: passwordField; property: "opacity"; to: 1; duration: 550 }
            ScriptAction {
                script: {
                    logo.width = 76; logo.height = 76
                    logo.y = root.height * 0.14; logo.scale = 1
                    brand.opacity = 1
                    credentials.opacity = 1; credentials.scale = 1
                    credentials.y = root.height * 0.42
                    systemControls.opacity = 1
                    systemControls.y = root.height - systemControls.height - 42
                }
            }
        }
        PauseAnimation { duration: 650 }
        ScriptAction { script: userField.forceActiveFocus() }
    }

    Keys.onReturnPressed: {
        if (passwordField.activeFocus) root.doLogin()
        else if (userField.activeFocus) passwordField.forceActiveFocus()
    }
    Component.onCompleted: {
        if (sessionModel.lastIndex >= 0)
            sessionBox.currentIndex = sessionModel.lastIndex
    }
}
