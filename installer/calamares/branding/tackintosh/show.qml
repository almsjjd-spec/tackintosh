import QtQuick 2.0;
import calamares.slideshow 1.0;

Presentation
{
    id: presentation

    function nextSlide() {
        presentation.goToNextSlide();
    }

    Timer {
        id: advanceTimer
        interval: 8000
        running: presentation.activatedInCalamares
        repeat: true
        onTriggered: nextSlide()
    }

    Slide {
        centeredText: qsTr("Installing tackintosh...<br/>This takes a few minutes. You can leave the computer alone.")
    }
    Slide {
        centeredText: qsTr("tackintosh is a Mac-like desktop built on Arch Linux.")
    }
    Slide {
        centeredText: qsTr("Use System Settings > Appearance > Global Theme to switch between the light and the dark look.")
    }

    function onActivate() {
        presentation.currentSlide = 0;
    }
    function onLeave() {
    }
}
