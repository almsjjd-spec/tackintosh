import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

Rectangle {
    id: root
    width: 1600
    height: 900
    color: "#101416"
    property real revealProgress: 0
    property int sessionIndex: sessionPicker.currentIndex

    function authenticate() {
        if (usernameInput.text.length === 0 || passwordInput.text.length === 0)
            return
        sddm.login(usernameInput.text, passwordInput.text, sessionIndex)
    }

    Image {
        anchors.fill: parent
        source: config.background
        fillMode: Image.PreserveAspectCrop
        opacity: 0.30
        asynchronous: true
    }

    Rectangle {
        anchors.fill: parent
        color: "#d90b1013"
    }

    // The intro is a visual hand-off, not a reading of the kernel's boot progress.
    SequentialAnimation {
        id: intro
        running: true
        PauseAnimation { duration: 350 }
        NumberAnimation {
            target: root
            property: "revealProgress"
            to: 1
            duration: 1050
            easing.type: Easing.InOutCubic
        }
    }

    Column {
        id: brand
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.5 - 160 - (root.revealProgress * 95)
        spacing: 12

        Behavior on y {
            NumberAnimation { duration: 1050; easing.type: Easing.InOutCubic }
        }

        Image {
            id: logo
            anchors.horizontalCenter: parent.horizontalCenter
            source: "logo.svg"
            width: 112 - (root.revealProgress * 42)
            height: width
            fillMode: Image.PreserveAspectFit
            Behavior on width {
                NumberAnimation { duration: 1050; easing.type: Easing.InOutCubic }
            }
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "tackintosh"
            color: "#f3f5f5"
            font.family: "Inter"
            font.pixelSize: 26 - (root.revealProgress * 4)
            font.weight: Font.Medium
            opacity: 0.96
        }
    }

    // The boot-style line contracts as the two credential rules appear.
    Rectangle {
        id: bootLine
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.5 + 12 - (root.revealProgress * 4)
        width: 330 * (1 - root.revealProgress)
        height: 3
        radius: 2
        color: "#51bfc0"
        opacity: 1 - root.revealProgress
    }

    Column {
        id: loginForm
        width: Math.min(390, root.width * 0.78)
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.5 - 15
        spacing: 13
        opacity: root.revealProgress
        enabled: root.revealProgress > 0.92

        TextField {
            id: usernameInput
            width: parent.width
            height: 54
            text: userModel.lastUser
            placeholderText: qsTr("Username")
            color: "#f5f7f7"
            font.family: "Inter"
            font.pixelSize: 16
            selectByMouse: true
            leftPadding: 18
            background: Rectangle {
                color: "#55252d30"
                radius: 12
                border.width: 1
                border.color: usernameInput.activeFocus ? "#65c8c5" : "#557d898b"
            }
            onAccepted: passwordInput.forceActiveFocus()
        }

        TextField {
            id: passwordInput
            width: parent.width
            height: 54
            placeholderText: qsTr("Password")
            echoMode: TextInput.Password
            color: "#f5f7f7"
            font.family: "Inter"
            font.pixelSize: 16
            selectByMouse: true
            leftPadding: 18
            background: Rectangle {
                color: "#55252d30"
                radius: 12
                border.width: 1
                border.color: passwordInput.activeFocus ? "#65c8c5" : "#557d898b"
            }
            onAccepted: root.authenticate()
        }

        Text {
            id: message
            width: parent.width
            text: ""
            color: "#ff9b85"
            font.family: "Inter"
            font.pixelSize: 13
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
        }

        Rectangle {
            width: parent.width
            height: 48
            radius: 12
            color: loginMouse.containsMouse ? "#247f83" : "#176c72"
            Text {
                anchors.centerIn: parent
                text: qsTr("Log In")
                color: "white"
                font.family: "Inter"
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }
            MouseArea {
                id: loginMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: root.authenticate()
            }
        }
    }

    Row {
        id: systemControls
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 42
        spacing: 14
        opacity: root.revealProgress
        enabled: root.revealProgress > 0.92

        ComboBox {
            id: userPicker
            width: 150
            height: 42
            model: userModel
            textRole: "name"
            currentIndex: userModel.lastIndex
            onActivated: usernameInput.text = currentText
        }

        ComboBox {
            id: sessionPicker
            width: 155
            height: 42
            model: sessionModel
            textRole: "name"
            currentIndex: sessionModel.lastIndex
        }

        Rectangle {
            width: 112
            height: 42
            radius: 10
            color: powerOffMouse.containsMouse ? "#49302f" : "#33252b2d"
            Text {
                anchors.centerIn: parent
                text: "⏻  " + qsTr("Shut down")
                color: "#e8eeee"
                font.family: "Inter"
                font.pixelSize: 12
            }
            MouseArea {
                id: powerOffMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: if (sddm.canPowerOff) sddm.powerOff()
            }
        }

        Rectangle {
            width: 100
            height: 42
            radius: 10
            color: rebootMouse.containsMouse ? "#284243" : "#33252b2d"
            Text {
                anchors.centerIn: parent
                text: "↻  " + qsTr("Restart")
                color: "#e8eeee"
                font.family: "Inter"
                font.pixelSize: 12
            }
            MouseArea {
                id: rebootMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: if (sddm.canReboot) sddm.reboot()
            }
        }

        Rectangle {
            width: 90
            height: 42
            radius: 10
            color: sleepMouse.containsMouse ? "#284243" : "#33252b2d"
            Text {
                anchors.centerIn: parent
                text: "◐  " + qsTr("Sleep")
                color: "#e8eeee"
                font.family: "Inter"
                font.pixelSize: 12
            }
            MouseArea {
                id: sleepMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: if (sddm.canSuspend) sddm.suspend()
            }
        }
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            message.text = qsTr("Login failed. Check your username and password.")
            passwordInput.text = ""
            passwordInput.forceActiveFocus()
        }
        function onLoginSucceeded() {
            message.text = ""
        }
        function onInformationMessage(messageText) {
            message.text = messageText
        }
    }

    Component.onCompleted: {
        if (usernameInput.text.length > 0)
            passwordInput.forceActiveFocus()
        else
            usernameInput.forceActiveFocus()
    }
}
