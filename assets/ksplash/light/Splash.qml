// tackintosh splash screen (light): the pin from your splash video, pulsing on a plain
// background, with a thin progress bar under it that fills as the desktop starts.
// The pin is the video cut into 120 frames (pin.png) and played back at 30 frames a second.
import QtQuick

Rectangle {
    id: root
    color: "#ffffff"

    // Set by KDE while the desktop starts: 1 (just started) ... 6 (desktop ready).
    property int stage: 0

    // The video is 1920x1080; everything here scales with the screen's height.
    readonly property real s: Math.max(0.3, height / 1080)

    // The pin, where it sits in the video (68x82 px at 932,495 on the 1920x1080 picture).
    AnimatedSprite {
        id: pin
        source: Qt.resolvedUrl("images/pin.png")
        frameWidth: 160
        frameHeight: 160
        frameCount: 120
        frameRate: 30
        interpolate: false
        loops: AnimatedSprite.Infinite
        running: true
        width: 160 * root.s
        height: 160 * root.s
        smooth: true
        x: root.width  / 2 + (966 - 960) * root.s - width  / 2
        y: root.height / 2 + (536 - 540) * root.s - height / 2
    }

    // Progress bar, like the one under the logo when a Mac starts.
    Rectangle {
        id: track
        width: 200 * root.s
        height: Math.max(3, 4 * root.s)
        radius: height / 2
        color: "#d6d6d6"
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height / 2 + 150 * root.s
        opacity: root.stage > 0 ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 500 } }

        Rectangle {
            height: parent.height
            radius: height / 2
            color: "#1d1d1f"
            width: parent.width * root.progress
            Behavior on width { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
        }
    }

    readonly property real progress: [0, 0.12, 0.35, 0.55, 0.75, 0.92, 1][Math.max(0, Math.min(6, stage))]
}
