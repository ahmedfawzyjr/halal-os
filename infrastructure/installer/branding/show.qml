/* ☪ Halal OS - shown while Calamares copies the system */
import QtQuick 2.0;
import calamares.slideshow 1.0;

Presentation
{
    id: presentation

    Rectangle { anchors.fill: parent; color: "#0b1a14"; z: -1 }

    Timer {
        interval: 8000
        running: presentation.activatedInCalamares
        repeat: true
        onTriggered: presentation.goToNextSlide()
    }

    Slide {
        Column {
            anchors.centerIn: parent
            spacing: 24
            Image { anchors.horizontalCenter: parent.horizontalCenter; source: "logo.png"; width: 160; height: 160; fillMode: Image.PreserveAspectFit }
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: "#d4af37"; font.pixelSize: 26; text: "بسم الله — جارٍ تثبيت نظام حلال" }
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: "#e6f4ea"; font.pixelSize: 18; text: "Installing Halal OS" }
        }
    }

    Slide {
        Column {
            anchors.centerIn: parent
            spacing: 24
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: "#d4af37"; font.pixelSize: 26; text: "المواقيت والقرآن والمساعد يعملون بدون إنترنت" }
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: "#e6f4ea"; font.pixelSize: 18; text: "Prayer times, Quran and the assistant work offline" }
        }
    }

    function onActivate() { presentation.currentSlide = 0; }
    function onLeave() { }
}
