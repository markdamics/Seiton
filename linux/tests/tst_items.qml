import QtQuick
import QtTest
import "../app/common/items.js" as Items

// Run with: qmltestrunner6 -input linux/tests -platform offscreen
TestCase {
    name: "Items"

    readonly property var settings: ({ task_minutes: 30 })
    readonly property string today: "2026-12-28"

    function local(text) {
        const [day, time] = text.split(" ");
        return Items.at(day, time);
    }

    function task(title, start, more) {
        return Object.assign({
            id: title, title, notes: "", due: null, minutes: null, steps: [], repeat: null,
            planned_at: start ? local(start).toISOString() : null, completed_at: null
        }, more);
    }

    function entry(title, start, minutes) {
        return Items.taskEntry(task(title, start, { minutes }), settings, today);
    }

    function test_days() {
        compare(Items.addDays("2026-12-31", 1), "2027-01-01");
        // Over both clock changes.
        compare(Items.daysBetween("2026-03-01", "2026-04-01"), 31);
        compare(Items.daysBetween("2026-10-01", "2026-11-01"), 31);
        compare(Items.startOfWeek("2026-12-28", "monday"), "2026-12-28");
        compare(Items.startOfWeek("2027-01-03", "monday"), "2026-12-28");
        compare(Items.startOfWeek("2027-01-03", "sunday"), "2027-01-03");
        compare(Items.weekRange("2026-12-28"), "28 Dec to 3 Jan");
        verify(Items.isDay("2028-02-29"));
        verify(!Items.isDay("2027-02-29"));
        verify(!Items.isDay("tomorrow"));
        verify(Items.isTime("9:05") && Items.isTime("23:59"));
        verify(!Items.isTime("24:00") && !Items.isTime("9"));
    }

    function test_names() {
        compare(Items.relativeDay("2026-12-29", today), "Tomorrow");
        compare(Items.relativeDay("2027-01-03", today), "Sunday");
        compare(Items.relativeDay("2027-01-04", today), "Mon 4 January");
        compare(Items.dueText("2026-12-27", today), "Was due yesterday");
        compare(Items.dueText("2026-12-30", today), "Due Wednesday");
        compare(Items.length(5), "5m");
        compare(Items.length(60), "1h");
        compare(Items.length(65), "1h 05m");
        compare(Items.reminderName(0), "When it starts");
        compare(Items.reminderName(2880), "2 days before");
        compare(Items.shortStart(local("2026-12-29 09:00"), today), "Tue 09:00");
        compare(Items.shortStart(local("2026-12-20 09:00"), today), "20 Dec 09:00");
    }

    function test_all_day_tasks() {
        const whole = Items.taskEntry(task("Clean up", null, { planned_day: today }), settings, today);
        verify(whole.allDay);
        compare(Items.dayOf(whole.start), today);
        compare(Items.dayOf(whole.end), "2026-12-29");
        compare(Items.entryStart(whole, today), "Today");
        compare(Items.entryStart(whole, "2026-12-27"), "Mon");
        compare(Items.entryStart(whole, "2026-12-29"), "28 Dec");
        const groups = Items.taskGroups([task("Clean up", null, { planned_day: today })], [], settings, today);
        compare(groups.map(g => g.name), ["Today"]);
        // An exact time wins.
        verify(!Items.taskEntry(task("Gym", "2026-12-28 08:00", { planned_day: today }), settings, today).allDay);
    }

    function test_minutes_until() {
        compare(Items.minutesUntil(local("2026-12-28 09:00"), "10:35"), 95);
        compare(Items.minutesUntil(local("2026-12-28 23:00"), "00:30"), 90);
    }

    function test_event_times() {
        const text = "2026-12-28T09:00:00-05:00[America/New_York]";
        compare(Items.parse(text).toISOString(), "2026-12-28T14:00:00.000Z");
        compare(Items.zoneOf(text), "America/New_York");
        const start = (time, replaces) => Items.originalStart({ event: { replaces }, time });
        compare(start({ type: "timed", start: text }, null), "2026-12-28T09:00:00");
        compare(start({ type: "all_day", start: today }, null), "2026-12-28T00:00:00");
        compare(start({ type: "timed", start: text }, { original_start: "2026-12-27T08:00:00" }), "2026-12-27T08:00:00");
        const holiday = Items.interval({ type: "all_day", start: "2027-01-01", days: 2 });
        compare(Items.dayOf(holiday.end), "2027-01-03");
    }

    function test_entries_hide_what_is_hidden() {
        const occurrence = (title, calendar_id, time) => ({
            event: { id: title, title, calendar_id, notes: "", location: "", repeat: null }, time
        });
        const agenda = {
            occurrences: [
                occurrence("Hidden", "b", { type: "all_day", start: today, days: 1 }),
                occurrence("Holiday", "a", { type: "all_day", start: today, days: 1 })
            ],
            tasks: [task("Gym", "2026-12-28 08:00")]
        };
        const calendars = [{ id: "a", name: "A", color: "#000000", visible: true }, { id: "b", visible: false }];
        const titles = show => Items.entries(agenda, calendars, settings, today, show).map(e => e.title);
        compare(titles(true), ["Holiday", "Gym"]);
        compare(titles(false), ["Holiday"]);
    }

    function test_a_day() {
        const all = [entry("Late", "2026-12-27 23:30", 60), entry("Gym", "2026-12-28 08:00", 45),
            entry("Next", "2026-12-29 00:00", 30)];
        compare(Items.onDay(all, today).map(e => e.title), ["Late", "Gym"]);
    }

    function test_now_and_next() {
        const all = [entry("Long", "2026-12-28 09:00", 180), entry("Short", "2026-12-28 10:00", 60),
            entry("Later", "2026-12-28 13:00", 30)];
        compare(Items.current(all, local("2026-12-28 10:30")).title, "Short");
        compare(Items.current(all, local("2026-12-28 11:00")).title, "Long");
        compare(Items.current(all, local("2026-12-28 12:00")), null);
        compare(Items.upcoming(all, local("2026-12-28 11:00")).map(e => e.title), ["Later"]);
    }

    function test_gaps() {
        const all = [entry("A", "2026-12-28 09:00", 180), entry("Inside", "2026-12-28 09:30", 30),
            entry("B", "2026-12-28 13:00", 60), entry("C", "2026-12-28 14:10", 30)];
        const gaps = now => Items.withGaps(all, local(now)).filter(r => r.gap).map(r => r.gap);
        compare(gaps("2026-12-28 08:00"), ["1h free"]);
        compare(gaps("2026-12-28 12:20"), ["40m free"]);
        compare(gaps("2026-12-28 12:50"), []);
    }

    function test_lanes() {
        const all = [entry("A", "2026-12-28 09:00", 60), entry("B", "2026-12-28 09:30", 60),
            entry("C", "2026-12-28 10:00", 60), entry("D", "2026-12-28 12:00", 60)];
        const placed = Items.lanes(all).map(i => [i.entry.title, i.lane, i.lanes]);
        compare(placed, [["A", 0, 2], ["B", 1, 2], ["C", 0, 2], ["D", 0, 1]]);
    }

    function test_task_groups() {
        const open = [task("Loose"), task("Old", "2026-12-20 09:00"), task("Now", "2026-12-28 23:00"),
            task("Far", "2027-01-20 09:00")];
        const groups = Items.taskGroups(open, [task("Did", null, { completed_at: "x" })], settings, today);
        compare(groups.map(g => g.name), ["Needs a time", "Earlier", "Today", "Later", "Done today"]);
    }

    function test_unfinished() {
        const open = [task("Loose"), task("Whole day", null, { planned_day: "2026-12-27" }),
            task("Old", "2026-12-20 09:00"), task("Past midnight", "2026-12-27 23:45"),
            task("Until midnight", "2026-12-27 23:30"), task("This morning", "2026-12-28 00:00"),
            task("Today", null, { planned_day: today })];
        compare(Items.unfinished(open, settings, today).map(e => e.title), ["Old", "Whole day", "Until midnight"]);
    }

    function test_done_groups() {
        const done = (title, when) => task(title, null, { completed_at: local(when).toISOString() });
        const all = [done("Old", "2026-12-20 09:00"), done("Early", "2026-12-28 00:00"),
            done("Late", "2026-12-27 23:59"), done("Now", "2026-12-28 10:00")];
        const groups = Items.doneGroups(all, settings, today);
        compare(groups.map(g => g.name), ["Today", "Yesterday", "Sun 20 December"]);
        compare(groups[0].entries.map(e => e.title), ["Now", "Early"]);
        verify(groups[0].entries[0].done);
        compare(Items.doneGroups([], settings, today), []);
    }

    function test_repeats() {
        compare(Items.repeatName("FREQ=WEEKLY"), "Every week");
        compare(Items.repeatName("FREQ=DAILY;COUNT=9"), "Every day, 9 times");
        compare(Items.repeatName("FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,WE;UNTIL=20270303"), "Every 3 weeks on Mon, Wed until 3 Mar 2027");
        compare(Items.repeatName("FREQ=MONTHLY;BYMONTHDAY=-1"), "Every month, custom");
        const repeat = { rule: "FREQ=DAILY", except: ["2026-12-29T09:00:00"] };
        compare(Items.withRule(repeat, "FREQ=DAILY"), repeat);
        compare(Items.withRule(repeat, "FREQ=WEEKLY").except, []);
        compare(Items.withRule(repeat, ""), null);
        // What was cancelled stays so when only the end is changed.
        compare(Items.withRule(repeat, "FREQ=DAILY;UNTIL=20270101").except, repeat.except);
    }

    function test_rules() {
        // Nothing gets lost, whatever is in it.
        for (const rule of ["FREQ=DAILY", "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE,SU;UNTIL=20270303", "FREQ=WEEKLY;COUNT=4",
            "FREQ=MONTHLY;BYDAY=2MO;BYSETPOS=1", ""])
            compare(Items.writeRule(Items.readRule(rule)), rule);
        for (const known of Items.REPEATS)
            compare(Items.endlessRule(known.rule), known.rule);
        const parts = Items.readRule("FREQ=WEEKLY;BYDAY=SU,MO;COUNT=4");
        compare(Items.writeRule(Object.assign(parts, { until: "2027-03-03" })), "FREQ=WEEKLY;BYDAY=MO,SU;UNTIL=20270303");
        compare(Items.changeRule("FREQ=DAILY;UNTIL=20270303", "FREQ=YEARLY"), "FREQ=YEARLY;UNTIL=20270303");
        compare(Items.changeRule("FREQ=DAILY;UNTIL=20270303", ""), "");
        const until = local("2027-03-03 12:00").toISOString().replace(/[-:]|\.000/g, "");
        compare(Items.readRule("FREQ=DAILY;UNTIL=" + until).until, "2027-03-03");
        compare(Items.ruleDay(today), "MO");
    }

    function test_months() {
        compare(Items.addMonths("2026-12-31", 2), "2027-02-28");
        compare(Items.addMonths("2026-03-31", -1), "2026-02-28");
        compare(Items.addMonths("2026-01-15", -1), "2025-12-15");
        compare(Items.addMonths("2028-02-29", 12), "2029-02-28");
        const december = Items.monthDays(today, "monday");
        compare([december[0], december[december.length - 1], december.length], ["2026-11-30", "2027-01-03", 35]);
        // Exactly four weeks.
        compare(Items.monthDays("2027-02-10", "monday").length, 28);
        compare(Items.monthDays("2027-02-10", "sunday")[0], "2027-01-31");
        compare(Items.monthDays("2026-08-10", "monday").length, 42);
    }

    function test_ids() {
        verify(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(Items.newId()));
    }
}
