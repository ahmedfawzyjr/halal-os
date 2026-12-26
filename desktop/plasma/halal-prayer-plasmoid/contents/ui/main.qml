import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents

PlasmoidItem {
    id: root
    property string nextPrayerText: "الصلاة القادمة: جاري التحديث..."
    property string city: "cairo"
    property string apiUrl: "http://127.0.0.1:8088/api/v1/prayer?city=" + city

    function refreshPrayers() {
        var xhr = new XMLHttpRequest();
        xhr.open("GET", root.apiUrl, true);
        xhr.onreadystatechange = function() {
            if (xhr.readyState === XMLHttpRequest.DONE) {
                if (xhr.status === 200) {
                    try {
                        var data = JSON.parse(xhr.responseText);
                        if (data.next_prayer) {
                            root.nextPrayerText = data.next_prayer.name + " • " + data.next_prayer.time + " (" + data.next_prayer.formatted_remaining + ")";
                        }
                    } catch (e) {
                        root.nextPrayerText = "Amina AI: parse error";
                    }
                } else {
                    root.nextPrayerText = "Amina AI غير متصل (:8088)";
                }
            }
        };
        xhr.send();
    }

    Timer {
        interval: 60000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: root.refreshPrayers()
    }

    compactRepresentation: PlasmaComponents.Label {
        text: "☪ " + root.nextPrayerText
        color: "#d4a017"
        horizontalAlignment: Text.AlignHCenter
    }

    fullRepresentation: ColumnLayout {
        Layout.preferredWidth: 260
        Layout.preferredHeight: 120
        spacing: 8
        PlasmaComponents.Label {
            text: "☪ مواقيت الصلاة (محلي)"
            font.bold: true
            color: "#d4a017"
        }
        PlasmaComponents.Label {
            text: root.nextPrayerText
        }
        PlasmaComponents.Button {
            text: "تحديث الآن"
            onClicked: root.refreshPrayers()
        }
    }
}
