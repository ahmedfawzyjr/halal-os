// Background of the lock screen: a picture, the next prayer and today's times. It shows no
// personal data, because anyone in front of a locked computer can read it.
import QtQuick 2.15
import org.kde.plasma.core 2.0 as PlasmaCore

Image {
    id: root
    source: wallpaper.configuration.Image
    sourceSize: Qt.size(width, height)
    fillMode: Image.PreserveAspectCrop

    readonly property bool arabic: Qt.locale().name.indexOf("ar") === 0
    readonly property var names: ({ Fajr: "الفجر", Shuruq: "الشروق", Dhuhr: "الظهر", Asr: "العصر", Maghrib: "المغرب", Isha: "العشاء" })
    property var today: null

    function prayerName(name) { return arabic ? names[name] || name : name; }

    // The lock screen gives QML no network, so a fixed command asks the local service
    PlasmaCore.DataSource {
        engine: "executable"
        interval: 60000
        connectedSources: ["curl -fsS -m 5 http://127.0.0.1:8088/api/v1/today"]
        onNewData: {
            try { root.today = JSON.parse(data.stdout); } catch (e) { root.today = null; }
        }
    }

    Column {
        visible: !!root.today
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: PlasmaCore.Units.gridUnit * 4 }
        spacing: PlasmaCore.Units.smallSpacing

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            color: "#e8c65a"
            font.pointSize: PlasmaCore.Theme.defaultFont.pointSize * 1.8
            text: root.today ? root.prayerName(root.today.next_prayer.name) + " " + root.today.next_prayer.time : ""
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            color: "white"
            text: root.today ? (root.arabic ? root.today.hijri.formatted_ar : root.today.hijri.formatted_en) : ""
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            LayoutMirroring.enabled: root.arabic
            spacing: PlasmaCore.Units.gridUnit
            Repeater {
                model: root.today ? Object.keys(root.today.prayers) : []
                Column {
                    Text { anchors.horizontalCenter: parent.horizontalCenter; color: "#cfe3dc"; text: root.prayerName(modelData) }
                    Text { anchors.horizontalCenter: parent.horizontalCenter; color: "white"; text: root.today ? root.today.prayers[modelData] : "" }
                }
            }
        }
    }
}
