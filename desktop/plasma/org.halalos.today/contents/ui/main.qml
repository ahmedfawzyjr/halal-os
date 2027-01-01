// Next prayer, verse and hadith of the day, a line to Amina, and the state of the protection.
// Everything comes from the services of this computer: ai (8088) and the desktop window (3000).
import QtQuick 2.15
import QtQuick.Layouts 1.15
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as PlasmaCore
import org.kde.plasma.components 3.0 as PC3

Item {
    id: root

    readonly property bool arabic: Qt.locale().name.indexOf("ar") === 0
    readonly property var names: ({ Fajr: "الفجر", Shuruq: "الشروق", Dhuhr: "الظهر", Asr: "العصر", Maghrib: "المغرب", Isha: "العشاء" })
    property var today: null
    property var guards: null
    property string answer: ""
    property bool showHadith: false

    function t(en, ar) { return arabic ? ar : en; }
    function prayerName(name) { return arabic ? names[name] || name : name; }

    function call(method, url, body, done) {
        const xhr = new XMLHttpRequest();
        xhr.onreadystatechange = function () {
            if (xhr.readyState !== XMLHttpRequest.DONE) return;
            try { done(xhr.status === 200 ? JSON.parse(xhr.responseText) : null); } catch (e) { done(null); }
        };
        xhr.open(method, url);
        if (body) xhr.setRequestHeader("Content-Type", "application/json");
        xhr.send(body ? JSON.stringify(body) : undefined);
    }
    function refresh() {
        call("GET", "http://127.0.0.1:8088/api/v1/today", null, function (data) { root.today = data; });
        call("GET", "http://127.0.0.1:3000/api/system/info", null, function (data) { root.guards = data ? data.protections : null; });
    }
    function ask(text) {
        if (!text.trim()) return;
        root.answer = "…";
        call("POST", "http://127.0.0.1:8088/api/v1/voice/command", { text: text, push_to_talk: true }, function (data) {
            root.answer = data && data.response ? data.response : t("Amina does not answer now.", "أمينة لا تجيب الآن.");
            if (data && data.data && /^halal-settings:/.test(data.data.open || "")) Qt.openUrlExternally(data.data.open);
        });
    }

    Timer { interval: 30000; running: true; repeat: true; triggeredOnStart: true; onTriggered: root.refresh() }

    Plasmoid.icon: "preferences-system-time"
    Plasmoid.backgroundHints: PlasmaCore.Types.DefaultBackground | PlasmaCore.Types.ConfigurableBackground
    Plasmoid.toolTipMainText: today ? prayerName(today.next_prayer.name) + " " + today.next_prayer.time : t("Prayer times", "مواقيت الصلاة")
    Plasmoid.toolTipSubText: today ? (arabic ? today.hijri.formatted_ar : today.hijri.formatted_en) : ""

    Plasmoid.compactRepresentation: PC3.Label {
        Layout.minimumWidth: implicitWidth + PlasmaCore.Units.largeSpacing
        horizontalAlignment: Text.AlignHCenter
        text: root.today ? "☪ " + root.prayerName(root.today.next_prayer.name) + " " + root.today.next_prayer.time : "☪"
        MouseArea { anchors.fill: parent; onClicked: plasmoid.expanded = !plasmoid.expanded }
    }

    Plasmoid.fullRepresentation: ColumnLayout {
        Layout.preferredWidth: PlasmaCore.Units.gridUnit * 20
        Layout.minimumWidth: PlasmaCore.Units.gridUnit * 15
        Layout.preferredHeight: PlasmaCore.Units.gridUnit * 22
        Layout.minimumHeight: PlasmaCore.Units.gridUnit * 20
        LayoutMirroring.enabled: root.arabic
        LayoutMirroring.childrenInherit: true
        spacing: PlasmaCore.Units.smallSpacing * 2

        PC3.Label {
            Layout.fillWidth: true
            visible: !root.today
            wrapMode: Text.Wrap
            text: root.t("The Amina service does not answer.", "خدمة أمينة لا تجيب.")
        }

        RowLayout {
            visible: !!root.today
            Layout.fillWidth: true
            PC3.Label {
                font.pointSize: PlasmaCore.Theme.defaultFont.pointSize * 1.5
                font.bold: true
                text: root.today ? root.prayerName(root.today.next_prayer.name) + " " + root.today.next_prayer.time : ""
            }
            Item { Layout.fillWidth: true }
            PC3.Label { opacity: 0.8; text: root.today ? (root.arabic ? root.today.hijri.formatted_ar : root.today.hijri.formatted_en) : "" }
        }
        PC3.Label {
            visible: !!root.today
            opacity: 0.8
            text: {
                if (!root.today) return "";
                const m = root.today.next_prayer.minutes_remaining, h = Math.floor(m / 60);
                return root.t("in " + h + " h " + (m % 60) + " min", "بعد " + h + " س " + (m % 60) + " د");
            }
        }
        GridLayout {
            visible: !!root.today
            columns: 6
            Layout.fillWidth: true
            Repeater {
                model: root.today ? Object.keys(root.today.prayers) : []
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    PC3.Label { Layout.alignment: Qt.AlignHCenter; font: PlasmaCore.Theme.smallestFont; text: root.prayerName(modelData) }
                    PC3.Label { Layout.alignment: Qt.AlignHCenter; font.bold: root.today && root.today.next_prayer.name === modelData; text: root.today ? root.today.prayers[modelData] : "" }
                }
            }
        }

        PlasmaCore.SvgItem { Layout.fillWidth: true; implicitHeight: 1; svg: PlasmaCore.Svg { imagePath: "widgets/line" } elementId: "horizontal-line" }

        // A long verse or hadith scrolls, so the widget keeps its size
        PC3.ScrollView {
            id: reading
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            Column {
                width: reading.availableWidth
                spacing: PlasmaCore.Units.smallSpacing
                PC3.Label {
                    width: parent.width
                    LayoutMirroring.enabled: false
                    horizontalAlignment: Text.AlignRight
                    wrapMode: Text.Wrap
                    font.family: "Amiri"
                    font.pointSize: PlasmaCore.Theme.defaultFont.pointSize * 1.4
                    text: root.today ? (root.showHadith ? root.today.hadith.ar : root.today.verse.ar) : ""
                }
                PC3.Label {
                    width: parent.width
                    visible: !root.arabic
                    wrapMode: Text.Wrap
                    opacity: 0.8
                    text: root.today ? (root.showHadith ? root.today.hadith.en : root.today.verse.en).replace(/^\(\d+\)\s*/, "") : ""
                }
            }
        }
        RowLayout {
            visible: !!root.today
            Layout.fillWidth: true
            PC3.Label {
                Layout.fillWidth: true
                elide: Text.ElideRight
                font: PlasmaCore.Theme.smallestFont
                text: {
                    if (!root.today) return "";
                    const v = root.today.verse, h = root.today.hadith;
                    return root.showHadith ? (root.arabic ? h.book_ar : h.book) + " " + h.ref : (root.arabic ? v.name_ar : v.name_en) + " " + v.surah + ":" + v.ayah;
                }
            }
            PC3.ToolButton { text: root.showHadith ? root.t("Verse", "الآية") : root.t("Hadith", "الحديث"); onClicked: root.showHadith = !root.showHadith }
        }

        PC3.Label { visible: root.answer !== ""; Layout.fillWidth: true; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: root.answer }
        PC3.TextField {
            Layout.fillWidth: true
            placeholderText: root.t("Ask Amina", "اسأل أمينة")
            onAccepted: { root.ask(text); text = ""; }
        }

        Flow {
            Layout.fillWidth: true
            spacing: PlasmaCore.Units.smallSpacing * 2
            Repeater {
                model: [["firewall", root.t("Firewall", "الجدار الناري")], ["filter", root.t("Web filter", "مرشّح الويب")], ["kernel_module", root.t("Kernel guard", "حارس النواة")], ["apparmor", root.t("App limits", "قيود التطبيقات")]]
                // A state that cannot be read is not shown as good
                Row {
                    readonly property var on: root.guards ? root.guards[modelData[0]] : null
                    spacing: 2
                    PlasmaCore.IconItem {
                        width: PlasmaCore.Units.iconSizes.small; height: width
                        source: parent.on === true ? "security-high" : parent.on === false ? "security-low" : "question"
                    }
                    PC3.Label { font: PlasmaCore.Theme.smallestFont; text: modelData[1] + (parent.on === false ? root.t(": off", ": متوقف") : parent.on === true ? "" : ": ?") }
                }
            }
        }
    }
}
