.pragma library
// Turns what seitond returns into what is shown. No state and no QML types, so
// that the app, the bar popout and the tests can all use it.
//
// Days are strings like "2026-12-28", in the computer's time zone.

const MINUTE = 60000;
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August",
    "September", "October", "November", "December"];

function pad(number) {
    return String(number).padStart(2, "0");
}

// Days

function dayOf(date) {
    return date.getFullYear() + "-" + pad(date.getMonth() + 1) + "-" + pad(date.getDate());
}

/// The start of a day, or a time in it.
function at(day, time) {
    const [y, m, d] = day.split("-").map(Number);
    const [hours, minutes] = (time || "00:00").split(":").map(Number);
    return new Date(y, m - 1, d, hours, minutes);
}

function addDays(day, count) {
    const [y, m, d] = day.split("-").map(Number);
    return dayOf(new Date(y, m - 1, d + count));
}

/// The same day some months later, or the last one of a shorter month.
function addMonths(day, count) {
    const [y, m, d] = day.split("-").map(Number);
    const last = new Date(y, m + count, 0);
    return dayOf(new Date(last.getFullYear(), last.getMonth(), Math.min(d, last.getDate())));
}

/// The whole weeks that a month is in.
function monthDays(day, weekStart) {
    const first = day.slice(0, 8) + "01", next = addMonths(first, 1);
    const days = [];
    for (let d = startOfWeek(first, weekStart); d < next || days.length % 7; d = addDays(d, 1))
        days.push(d);
    return days;
}

function daysBetween(from, to) {
    // Rounded, because a day can have 23 or 25 hours.
    return Math.round((at(to) - at(from)) / (24 * 60 * MINUTE));
}

function startOfWeek(day, weekStart) {
    const first = weekStart === "sunday" ? 0 : 1;
    return addDays(day, -((at(day).getDay() - first + 7) % 7));
}

function isDay(text) {
    return /^\d{4}-\d{2}-\d{2}$/.test(text) && dayOf(at(text)) === text;
}

function isTime(text) {
    return /^([01]?\d|2[0-3]):[0-5]\d$/.test(text);
}

/// `time` some minutes later, but on the same day.
function addMinutes(time, minutes) {
    const [h, m] = time.split(":").map(Number);
    const sum = Math.max(0, Math.min(24 * 60 - 1, h * 60 + m + minutes));
    return pad(Math.floor(sum / 60)) + ":" + pad(sum % 60);
}

function weekday(day) {
    return DAYS[at(day).getDay()];
}

function monthName(day) {
    return MONTHS[at(day).getMonth()];
}

/// "Mon 28"
function shortDay(day) {
    return weekday(day).slice(0, 3) + " " + at(day).getDate();
}

/// "Monday 28 December"
function longDay(day) {
    return weekday(day) + " " + at(day).getDate() + " " + monthName(day);
}

/// "Today", "Tomorrow", "Wednesday" or "Mon 4 January", whichever is clear.
function relativeDay(day, today) {
    const ahead = daysBetween(today, day);
    if (ahead === 0)
        return "Today";
    if (ahead === 1)
        return "Tomorrow";
    if (ahead === -1)
        return "Yesterday";
    if (ahead > 1 && ahead < 7)
        return weekday(day);
    const year = day.slice(0, 4) === today.slice(0, 4) || Math.abs(ahead) < 180 ? "" : " " + day.slice(0, 4);
    return shortDay(day) + " " + monthName(day) + year;
}

/// "28 Dec to 3 Jan"
function weekRange(first) {
    const last = addDays(first, 6);
    const short = day => at(day).getDate() + " " + monthName(day).slice(0, 3);
    return short(first) + " to " + short(last);
}

// Times

function time(date) {
    return pad(date.getHours()) + ":" + pad(date.getMinutes());
}

/// "45m", "1h" or "1h 05m"
function length(minutes) {
    const hours = Math.floor(minutes / 60), rest = Math.round(minutes % 60);
    if (!hours)
        return rest + "m";
    return hours + "h" + (rest ? " " + pad(rest) + "m" : "");
}

function minutesBetween(from, to) {
    return Math.round((to - from) / MINUTE);
}

function later(date, minutes) {
    return new Date(date.getTime() + minutes * MINUTE);
}

/// How long it takes from `start` until the clock shows `end`, which is on the
/// next day if that time has passed.
function minutesUntil(start, end) {
    const day = dayOf(start), sameDay = at(day, end);
    return minutesBetween(start, sameDay > start ? sameDay : at(addDays(day, 1), end));
}

/// Reads "2026-12-28T09:00:00+01:00[Europe/Budapest]". JavaScript doesn't know
/// the part in brackets.
function parse(text) {
    return new Date(text.replace(/\[.*$/, ""));
}

/// The time zone in brackets, or "" if there is none.
function zoneOf(text) {
    const found = /\[(.*)\]$/.exec(text);
    return found ? found[1] : "";
}

/// What names this occurrence when only it is moved: its first planned start on
/// the clock of its own time zone.
function originalStart(occurrence) {
    if (occurrence.event.replaces)
        return occurrence.event.replaces.original_start;
    const { type, start } = occurrence.time;
    return type === "all_day" ? start + "T00:00:00" : /^[^+\-Z]*-..-..T[\d:.]+/.exec(start)[0];
}

/// When an event takes place, as dates.
function interval(eventTime) {
    if (eventTime.type === "all_day")
        return { start: at(eventTime.start), end: at(addDays(eventTime.start, eventTime.days)) };
    const start = parse(eventTime.start);
    return { start, end: new Date(start.getTime() + eventTime.minutes * MINUTE) };
}

/// Array.flatMap, which QML doesn't have.
function flatMap(list, change) {
    return [].concat(...list.map(change));
}

// Entries: tasks and occurrences in one form, for lists and grids

function firstLine(text) {
    return text.trim().split("\n")[0];
}

function stepsText(steps) {
    const done = steps.filter(step => step.done).length;
    return done + " of " + steps.length + (steps.length === 1 ? " step" : " steps");
}

function dueText(due, today) {
    const day = relativeDay(due, today);
    const late = daysBetween(today, due) < 0;
    return (late ? "Was due " : "Due ") + (/^(Today|Tomorrow|Yesterday)$/.test(day) ? day.toLowerCase() : day);
}

function taskEntry(task, settings, today) {
    const allDay = !task.planned_at && !!task.planned_day;
    const start = allDay ? at(task.planned_day) : task.planned_at ? parse(task.planned_at) : null;
    const minutes = task.minutes || settings.task_minutes;
    let note = firstLine(task.notes);
    if (task.steps.length)
        note = stepsText(task.steps);
    if (task.due && !task.completed_at && (!start || daysBetween(today, task.due) <= 0))
        note = dueText(task.due, today);
    if (!note)
        note = task.repeat ? repeatName(task.repeat.rule) : start ? "" : "No deadline";
    return {
        key: "task:" + task.id,
        type: "task",
        title: task.title,
        note: task.completed_at ? "Done" : note,
        start,
        end: allDay ? at(addDays(task.planned_day, 1)) : start ? later(start, minutes) : null,
        allDay,
        done: !!task.completed_at,
        color: "",
        label: "Tasks",
        task
    };
}

function eventEntry(occurrence, calendar) {
    const { event, time } = occurrence;
    const { start, end } = interval(time);
    return {
        // Without the start where possible, so it stays selected when moved.
        key: "event:" + event.id + (event.repeat ? ":" + time.start : ""),
        type: "event",
        title: event.title,
        note: firstLine(event.location) || firstLine(event.notes) || (event.repeat ? repeatName(event.repeat.rule) : ""),
        start,
        end,
        allDay: time.type === "all_day",
        done: false,
        color: calendar ? calendar.color : "",
        label: calendar ? calendar.name : "",
        occurrence
    };
}

/// All-day entries first, then by time.
function inOrder(a, b) {
    return b.allDay - a.allDay || a.start - b.start || a.end - b.end || a.title.localeCompare(b.title);
}

/// Leaves out what the user has hidden.
function entries(agenda, calendars, settings, today, showTasks) {
    const byId = {};
    for (const calendar of calendars)
        byId[calendar.id] = calendar;
    const events = agenda.occurrences
        .filter(o => !byId[o.event.calendar_id] || byId[o.event.calendar_id].visible)
        .map(o => eventEntry(o, byId[o.event.calendar_id]));
    const tasks = showTasks ? agenda.tasks.map(task => taskEntry(task, settings, today)) : [];
    return events.concat(tasks).sort(inOrder);
}

function onDay(entries, day) {
    const start = at(day), end = at(addDays(day, 1));
    // One without a length still has a place in the day.
    return entries.filter(e => e.start < end && (e.end > start || e.start >= start));
}

/// What is going on right now. Of several, the one that started last.
function current(entries, now) {
    const running = entries.filter(e => !e.allDay && !e.done && e.start <= now && e.end > now);
    return running.length ? running.reduce((a, b) => b.start >= a.start ? b : a) : null;
}

function upcoming(entries, now) {
    return entries.filter(e => !e.allDay && !e.done && e.start > now);
}

/// Adds rows such as { gap: "1h 45m free" } between the entries of one day.
/// Time that has passed is no longer free.
function withGaps(entries, now) {
    const rows = [];
    let end = null;
    for (const entry of entries) {
        if (!entry.allDay) {
            if (end) {
                const free = minutesBetween(end > now ? end : now, entry.start);
                if (free >= 15)
                    rows.push({ gap: length(free) + " free" });
            }
            // A finished task doesn't take up time any more.
            if (!end || entry.end > end)
                end = entry.end;
        }
        rows.push(entry);
    }
    return rows;
}

/// Places entries that overlap beside each other. Returns, for each entry, its
/// lane and how many lanes there are at that time.
function lanes(entries) {
    const placed = [];
    let group = [], ends = [], groupEnd = null;
    const finish = () => {
        for (const item of group)
            item.lanes = ends.length;
        group = [];
        ends = [];
    };
    for (const entry of entries) {
        if (groupEnd && entry.start >= groupEnd) {
            finish();
            groupEnd = null;
        }
        let lane = ends.findIndex(end => end <= entry.start);
        if (lane < 0)
            lane = ends.length;
        ends[lane] = entry.end;
        const item = { entry, lane, lanes: 1 };
        group.push(item);
        placed.push(item);
        if (!groupEnd || entry.end > groupEnd)
            groupEnd = entry.end;
    }
    finish();
    return placed;
}

/// Open tasks whose planned time was before today, the oldest first.
function unfinished(open, settings, today) {
    const start = at(today);
    return open.map(task => taskEntry(task, settings, today))
        // One that runs past midnight is still in today's list.
        .filter(e => e.start && e.start < start && e.end <= start)
        .sort((a, b) => a.start - b.start);
}

/// Tasks that are done, under the days on which that was.
function doneGroups(done, settings, today) {
    const groups = [];
    for (const task of done.slice().sort((a, b) => parse(b.completed_at) - parse(a.completed_at))) {
        const name = relativeDay(dayOf(parse(task.completed_at)), today);
        if (groups[groups.length - 1]?.name !== name)
            groups.push({ name, entries: [] });
        groups[groups.length - 1].entries.push(taskEntry(task, settings, today));
    }
    return groups;
}

/// Open tasks under headings. Empty groups are left out.
function taskGroups(open, doneToday, settings, today) {
    const groups = { "Needs a time": [], "Earlier": [], "Today": [], "Tomorrow": [], "Later": [] };
    for (const task of open) {
        const entry = taskEntry(task, settings, today);
        const ahead = entry.start ? daysBetween(today, dayOf(entry.start)) : null;
        const name = ahead === null ? "Needs a time" : ahead < 0 ? "Earlier"
            : ahead === 0 ? "Today" : ahead === 1 ? "Tomorrow" : "Later";
        groups[name].push(entry);
    }
    const result = Object.keys(groups).map(name => ({ name, entries: groups[name] }));
    result.push({ name: "Done today", entries: doneToday.map(task => taskEntry(task, settings, today)) });
    return result.filter(group => group.entries.length);
}

/// "10:30", "Tue 09:00" or "4 Jan 09:00"
function shortStart(date, today) {
    const day = dayOf(date), ahead = daysBetween(today, day);
    if (ahead === 0)
        return time(date);
    if (ahead > 0 && ahead < 7)
        return weekday(day).slice(0, 3) + " " + time(date);
    return date.getDate() + " " + monthName(day).slice(0, 3) + " " + time(date);
}

/// Like shortStart, but without a time for what takes the whole day: "Today",
/// "Tue" or "4 Jan"
function entryStart(entry, today) {
    if (!entry.allDay)
        return shortStart(entry.start, today);
    const day = dayOf(entry.start), ahead = daysBetween(today, day);
    if (ahead === 0)
        return "Today";
    return ahead > 0 && ahead < 7 ? weekday(day).slice(0, 3)
        : entry.start.getDate() + " " + monthName(day).slice(0, 3);
}

// Repeats

const REPEATS = [
    { name: "Never", rule: "" },
    { name: "Every day", rule: "FREQ=DAILY" },
    { name: "Weekdays", rule: "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR" },
    { name: "Every week", rule: "FREQ=WEEKLY" },
    { name: "Every 2 weeks", rule: "FREQ=WEEKLY;INTERVAL=2" },
    { name: "Every month", rule: "FREQ=MONTHLY" },
    { name: "Every year", rule: "FREQ=YEARLY" }
];

/// The days of the week as rules write them, in the order of Date.getDay().
const RULE_DAYS = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
const RULE_UNITS = { DAILY: "day", WEEKLY: "week", MONTHLY: "month", YEARLY: "year" };

function ruleDay(day) {
    return RULE_DAYS[at(day).getDay()];
}

/// The parts of a rule that can be changed here. The rest is kept in `rest`.
function readRule(rule) {
    const parts = { freq: "", interval: 1, days: [], until: "", count: null, rest: [] };
    for (const part of (rule || "").split(";").filter(part => part)) {
        const [key, value] = part.split("=");
        const until = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d)(Z?))?$/.exec(value);
        if (key === "FREQ")
            parts.freq = value;
        else if (key === "INTERVAL")
            parts.interval = Number(value);
        else if (key === "COUNT")
            parts.count = Number(value);
        else if (key === "UNTIL" && until && until[7])
            parts.until = dayOf(new Date(Date.UTC(until[1], until[2] - 1, until[3], until[4], until[5], until[6])));
        else if (key === "UNTIL" && until)
            parts.until = until.slice(1, 4).join("-");
        else if (key === "BYDAY" && value.split(",").every(day => RULE_DAYS.includes(day)))
            parts.days = value.split(",");
        else
            parts.rest.push(part);
    }
    return parts;
}

function writeRule({ freq, interval, days, until, count, rest }) {
    if (!freq)
        return "";
    // Monday first, as in the rules above.
    const order = day => (RULE_DAYS.indexOf(day) + 6) % 7;
    const parts = ["FREQ=" + freq];
    if (interval > 1)
        parts.push("INTERVAL=" + interval);
    if (days.length)
        parts.push("BYDAY=" + days.slice().sort((a, b) => order(a) - order(b)).join(","));
    if (until)
        parts.push("UNTIL=" + until.replace(/-/g, ""));
    else if (count)
        parts.push("COUNT=" + count);
    return parts.concat(rest).join(";");
}

/// The rule without its end.
function endlessRule(rule) {
    return writeRule(Object.assign(readRule(rule), { until: "", count: null }));
}

/// Another kind of repeat with the same end.
function changeRule(rule, endless) {
    const { until, count } = readRule(rule);
    return writeRule(Object.assign(readRule(endless), { until, count }));
}

/// "week" or "weeks", whichever goes with the number.
function ruleUnit({ freq, interval }) {
    return (RULE_UNITS[freq] || "time") + (interval === 1 ? "" : "s");
}

function repeatName(rule) {
    const parts = readRule(rule), endless = endlessRule(rule);
    let name = REPEATS.find(r => r.rule === endless)?.name;
    if (!name) {
        name = !RULE_UNITS[parts.freq] ? "Repeats"
            : "Every " + (parts.interval > 1 ? parts.interval + " " : "") + ruleUnit(parts);
        if (parts.days.length)
            name += " on " + parts.days.map(day => DAYS[RULE_DAYS.indexOf(day)].slice(0, 3)).join(", ");
        // Worth a hint that there is more to it.
        if (parts.rest.length)
            name += ", custom";
    }
    if (parts.until)
        name += " until " + at(parts.until).getDate() + " " + monthName(parts.until).slice(0, 3) + " " + parts.until.slice(0, 4);
    else if (parts.count)
        name += parts.count === 1 ? ", once" : ", " + parts.count + " times";
    return name;
}

/// A new repeat for an item, or the old one if the rule is the same. Keeps the
/// cancelled occurrences only as long as they mean something: they do if only
/// the end is different.
function withRule(repeat, rule) {
    if (!rule)
        return null;
    if (repeat && repeat.rule === rule)
        return repeat;
    return { rule, except: repeat && endlessRule(repeat.rule) === endlessRule(rule) ? repeat.except : [] };
}

function reminderName(minutes) {
    if (minutes === null || minutes === undefined)
        return "No reminder";
    if (minutes === 0)
        return "When it starts";
    if (minutes % 1440 === 0)
        return minutes / 1440 + (minutes === 1440 ? " day before" : " days before");
    return length(minutes) + " before";
}

/// The next option after `value`, going around.
function next(options, value) {
    return options[(options.indexOf(value) + 1) % options.length];
}

// Ids

/// A version 7 UUID, like the ones that seitond makes. They sort by age.
function newId() {
    const stamp = Date.now().toString(16).padStart(12, "0");
    const random = n => Array.from({ length: n }, () => Math.floor(Math.random() * 16).toString(16)).join("");
    const variant = (8 + Math.floor(Math.random() * 4)).toString(16);
    return stamp.slice(0, 8) + "-" + stamp.slice(8) + "-7" + random(3) + "-" + variant + random(3) + "-" + random(12);
}

function copy(value) {
    return JSON.parse(JSON.stringify(value));
}
