import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// The details of a repeat: how often, on which days of the week and until
/// when. What kind of repeat it is, is chosen elsewhere.
Flow {
    id: root

    property string rule
    /// The first day, if there is one. That one always counts.
    property string day

    readonly property var parts: Items.readRule(rule)
    readonly property bool valid: isCount(every.text) && until.valid && !(Items.isDay(until.text) && Items.isDay(day) && until.text < day)
    readonly property string startCode: Items.isDay(day) ? Items.ruleDay(day) : ""

    signal chosen(string rule)

    spacing: Theme.px(8)

    onPartsChanged: showParts()
    Component.onCompleted: showParts()

    function isCount(text) {
        return /^[1-9]\d{0,2}$/.test(text);
    }

    /// Fills in the fields, except for the one that is being typed in.
    function showParts() {
        if (!every.input.activeFocus)
            every.text = String(parts.interval);
        if (!until.input.activeFocus)
            until.text = parts.until;
    }

    function change(more) {
        chosen(Items.writeRule(Object.assign({}, parts, more)));
    }

    function toggle(code) {
        // Without any days, a weekly repeat is on the day it starts.
        const old = parts.days.length ? parts.days : startCode ? [startCode] : [];
        const days = old.includes(code) ? old.filter(d => d !== code) : old.concat([code]);
        if (startCode && !days.includes(startCode))
            days.push(startCode);
        change({ days: days.length === 1 && days[0] === startCode ? [] : days });
    }

    Label {
        height: Theme.control
        text: "Every"
        color: Theme.subtext
    }

    Field {
        id: every

        implicitWidth: Theme.px(56)
        invalid: !root.isCount(text)
        input.horizontalAlignment: TextEdit.AlignHCenter
        onEdited: if (root.isCount(text))
            root.change({ interval: Number(text) })
        onStepped: count => {
            text = String(Math.max(1, Math.min(999, root.parts.interval + count)));
            edited();
        }
    }

    Label {
        height: Theme.control
        rightPadding: Theme.px(8)
        text: Items.ruleUnit(root.parts)
        color: Theme.subtext
    }

    Row {
        visible: root.parts.freq === "WEEKLY"
        spacing: Theme.px(3)

        Repeater {
            model: Items.monthDays(Planner.today, Planner.settings.week_start).slice(0, 7)

            Btn {
                required property string modelData
                readonly property string code: Items.ruleDay(modelData)

                implicitWidth: Theme.px(38)
                text: Items.weekday(modelData).slice(0, 2)
                textSize: 13
                on: root.parts.days.length ? root.parts.days.includes(code) : code === root.startCode
                Accessible.name: Items.weekday(modelData)
                onClicked: root.toggle(code)
            }
        }
    }

    // Together on one line.
    Row {
        spacing: root.spacing

        Label {
            height: Theme.control
            leftPadding: Theme.px(4)
            text: "until"
            color: Theme.subtext
        }

        DayField {
            id: until

            optional: true
            placeholder: root.parts.count ? root.parts.count + " times" : "Forever"
            // Not before it starts.
            invalid: !valid || Items.isDay(text) && Items.isDay(root.day) && text < root.day
            onEdited: if (valid)
                root.change({ until: text, count: text ? null : root.parts.count })
        }
    }
}
