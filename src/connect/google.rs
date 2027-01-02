//! Google Calendar, for whoever connects it: how it's asked, what it says, and what
//! changes there.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::day::calendar::{
    About, Comes, Meeting, Offset, Person, date, days, plain, room, where_it_is,
};
use crate::day::remind::{Every, Plan};
use crate::music::lyrics::encoded;

/// The island's own app at Google.
pub const CLIENT: &str = "922857590077-rehe9ac0uogishvvgq3vsaal926b91st.apps.googleusercontent.com";
/// Google wants this from programs too, though whoever has one can find it in there.
/// Only releases have it, as it isn't in the repository.
pub const SECRET: Option<&str> = option_env!("ISLAND_GOOGLE_SECRET");
pub const TOKENS: &str = "https://oauth2.googleapis.com/token";
pub const REVOKE: &str = "https://oauth2.googleapis.com/revoke";
/// Those of the main calendar.
pub const EVENTS: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
pub const MAIN: &str = "primary";
pub const CALENDARS: &str = "https://www.googleapis.com/calendar/v3/users/me/calendarList\
                             ?maxResults=250&fields=items(id,primary,selected)";
/// More calendars than anyone looks at.
const MANY: usize = 20;
const SCOPE: &str = "https://www.googleapis.com/auth/calendar.events";
/// Which calendars there are.
const LIST: &str = "https://www.googleapis.com/auth/calendar.calendarlist.readonly";
const DAY: i64 = 86_400;
/// More guests than anyone looks at.
const PEOPLE: usize = 60;

/// Where someone tells Google that the island may look, which sends the browser `back`.
pub fn asks(challenge: &str, state: &str, back: &str) -> String {
    let (back, scope) = (encoded(back), encoded(&format!("{SCOPE} {LIST}")));
    format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={CLIENT}&response_type=code\
         &redirect_uri={back}&state={state}&scope={scope}&access_type=offline&prompt=consent\
         &code_challenge_method=S256&code_challenge={challenge}"
    )
}

/// What's sent for a code, and for more time later on.
pub fn with_code(code: &str, verifier: &str, back: &str, secret: &str) -> String {
    format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={CLIENT}\
         &client_secret={secret}&code_verifier={verifier}",
        encoded(code),
        encoded(back)
    )
}

pub fn with_token(refresh: &str, secret: &str) -> String {
    format!(
        "grant_type=refresh_token&refresh_token={}&client_id={CLIENT}&client_secret={secret}",
        encoded(refresh)
    )
}

/// Whether the box for the calendar was ticked there.
pub fn may(answer: &[u8]) -> bool {
    allows(answer, SCOPE)
}

/// And the one for the other calendars. Keys from before 0.5 don't have it.
pub fn sees_others(answer: &[u8]) -> bool {
    allows(answer, LIST)
}

fn allows(answer: &[u8], scope: &str) -> bool {
    let v: Value = serde_json::from_slice(answer).unwrap_or_default();
    v["scope"].as_str().is_some_and(|s| s.split_whitespace().any(|s| s == scope))
}

/// The calendars that are ticked there, besides the main one.
pub fn ticked(page: &[u8]) -> Option<Vec<String>> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let ticked = |c: &&Value| c["selected"] == true && c["primary"] != true;
    let all = v["items"].as_array()?.iter().filter(ticked);
    Some(all.filter_map(|c| c["id"].as_str().map(str::to_owned)).take(MANY).collect())
}

/// Everything in a calendar between two times, and with `more` the next page of it.
pub fn list(calendar: &str, from: i64, to: i64, more: Option<&str>) -> String {
    const WHAT: &str = "summary,timeZone,nextPageToken,items(id,status,eventType,summary,\
        location,description,hangoutLink,htmlLink,start,end,organizer,attendees,\
        conferenceData/entryPoints)";
    let at = |t: i64| encoded(&written(t, true));
    let more = more.map(|m| format!("&pageToken={}", encoded(m))).unwrap_or_default();
    let events = EVENTS.replace(MAIN, &encoded(calendar));
    format!(
        "{events}?singleEvents=true&orderBy=startTime&maxResults=2500&timeMin={}&timeMax={}\
         &fields={}{more}",
        at(from),
        at(to),
        encoded(WHAT)
    )
}

/// Where one of them is.
pub fn one(id: &str) -> String {
    format!("{EVENTS}/{}", encoded(id))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub meeting: Meeting,
    /// It can be changed here, as nobody else has to hear of it.
    pub mine: bool,
    /// Its page at Google.
    pub page: String,
}

/// What's in the calendar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub name: String,
    /// The time zone it's in, as Google calls it.
    pub zone: String,
    /// What Google calls the calendar, if something in it says so.
    pub whose: String,
    pub events: Vec<Event>,
    /// There's another page of it.
    pub more: Option<String>,
    /// The key isn't good for the other calendars.
    pub only_main: bool,
}

/// `offset` knows how far the clock here is from UTC, as whole days start at midnight.
pub fn read(page: &[u8], offset: Offset) -> Option<Listed> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let items = v["items"].as_array()?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let own = |i: &&Value| i["organizer"]["self"] == true;
    Some(Listed {
        name: text(&v["summary"]),
        zone: text(&v["timeZone"]),
        whose: items.iter().find(own).map(|i| text(&i["organizer"]["email"])).unwrap_or_default(),
        events: items.iter().filter_map(|i| event(i, offset)).collect(),
        more: v["nextPageToken"].as_str().map(str::to_owned),
        only_main: false,
    })
}

fn event(i: &Value, offset: Offset) -> Option<Event> {
    let text = |name: &str| i[name].as_str().unwrap_or_default().trim();
    let kind = text("eventType");
    // where someone works is no event
    if text("status") == "cancelled" || kind == "workingLocation" {
        return None;
    }
    let (start, all_day) = time(&i["start"], offset)?;
    let (end, _) = time(&i["end"], offset)?;
    let calls = i["conferenceData"]["entryPoints"].as_array().into_iter().flatten();
    let calls = calls.filter_map(|c| c["uri"].as_str());
    let words = [text("hangoutLink"), text("location"), text("description")];
    let link = calls.chain(words).find_map(room);
    let (place, address) = where_it_is(text("location"));
    let guests: Vec<_> = i["attendees"].as_array().into_iter().flatten().collect();
    let alone = guests.iter().all(|g| g["self"] == true || g["resource"] == true);
    let people = guests.iter().filter_map(|g| person(g));
    let mut people: Vec<_> = people.take(PEOPLE).collect();
    people.sort_by_key(|p| !p.hosts);
    let title = text("summary");
    let meeting = Meeting {
        id: i["id"].as_str()?.to_owned(),
        title: if title.is_empty() { "Busy" } else { title }.to_owned(),
        place,
        start,
        end: end.max(start),
        all_day,
        link,
        turn: String::new(),
        about: Arc::new(About { notes: plain(text("description")), address, at: None, people }),
    };
    let mine = i["organizer"]["self"] == true && alone && matches!(kind, "" | "default");
    let page = text("htmlLink");
    let page = if page.starts_with("https://") { page } else { "" }.to_owned();
    Some(Event { meeting, mine, page })
}

fn person(g: &Value) -> Option<Person> {
    if g["resource"] == true {
        return None;
    }
    let name = g["displayName"].as_str().or(g["email"].as_str()).filter(|n| !n.is_empty())?;
    let comes = match g["responseStatus"].as_str().unwrap_or_default() {
        "accepted" => Comes::Yes,
        "tentative" => Comes::Maybe,
        "declined" => Comes::No,
        _ => Comes::Unsaid,
    };
    Some(Person { name: name.into(), comes, hosts: g["organizer"] == true })
}

/// When that is in UTC, and whether it's only a day.
pub(crate) fn time(v: &Value, offset: Offset) -> Option<(i64, bool)> {
    let day = |t: &str| {
        let n = |from: usize, to: usize| t.get(from..to)?.parse::<i64>().ok();
        let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
        ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days(y, m, d) * DAY)
    };
    if let Some(d) = v["date"].as_str() {
        let wall = day(d)?;
        return Some((wall - offset(wall), true));
    }
    let t = v["dateTime"].as_str()?;
    let n = |from: usize, to: usize| t.get(from..to)?.parse::<i64>().ok();
    let at = day(t)? + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    // `+01:00` at the end, or Z
    let zone = &t[t.rfind(['+', '-', 'Z']).filter(|z| *z >= 19)?..];
    let z = |from: usize, to: usize| zone.get(from..to).and_then(|z| z.parse::<i64>().ok());
    let ahead = match zone {
        "Z" => 0,
        _ => (z(1, 3)? * 3600 + z(4, 6)? * 60) * if zone.starts_with('-') { -1 } else { 1 },
    };
    Some((at - ahead, false))
}

/// `2027-01-03T12:00:00Z`, or only the day.
pub(crate) fn written(t: i64, timed: bool) -> String {
    let ((y, m, d), s) = (date(t.div_euclid(DAY)), t.rem_euclid(DAY));
    let day = format!("{y:04}-{m:02}-{d:02}");
    match timed {
        true => format!("{day}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60),
        false => day,
    }
}

fn times(p: &Plan, zone: &str, offset: Offset) -> [Value; 2] {
    [p.start, p.start + p.long].map(|t| match p.whole {
        true => json!({ "date": written(t, false), "dateTime": null, "timeZone": null }),
        false => {
            let zone = Some(zone).filter(|z| !z.is_empty());
            json!({ "date": null, "dateTime": written(t - offset(t), true), "timeZone": zone })
        }
    })
}

/// What's sent for something new. `id` is made up here, from the letters a to v and numbers.
/// `zone` is the one of the calendar, for what comes back.
pub fn new(p: &Plan, id: &str, zone: &str, offset: Offset) -> String {
    let [start, end] = times(p, zone, offset);
    let mut v = json!({ "id": id, "summary": p.what, "start": start, "end": end });
    if !p.place.is_empty() {
        v["location"] = json!(p.place);
    }
    if let Some(e) = p.every {
        v["recurrence"] = json!([format!("RRULE:{}", e.rule())]);
    }
    v.to_string()
}

/// Only what's different now, so the rest stays as it is there.
pub fn changed(was: &Plan, now: &Plan, zone: &str, offset: Offset) -> Option<String> {
    let mut v = json!({});
    if was.what != now.what {
        v["summary"] = json!(now.what);
    }
    if was.place != now.place {
        v["location"] = json!(now.place);
    }
    if (was.start, was.long, was.whole) != (now.start, now.long, now.whole) {
        let [start, end] = times(now, zone, offset);
        (v["start"], v["end"]) = (start, end);
    }
    (v != json!({})).then(|| v.to_string())
}

impl Every {
    /// As calendars write it.
    pub fn rule(self) -> &'static str {
        match self {
            Self::Day => "FREQ=DAILY",
            Self::Workday => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
            Self::Week => "FREQ=WEEKLY",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An hour ahead of UTC.
    const HERE: Offset = &|_| 3600;

    const PAGE: &str = r#"{"summary":"Sam","timeZone":"Europe/Berlin","nextPageToken":"n/1","items":[
        {"id":"a1","status":"confirmed","eventType":"default","summary":" Lunch ",
         "location":"Harbour Café\nMain Street 4","description":"Bring <b>cake</b>",
         "htmlLink":"https://www.google.com/calendar/event?eid=x",
         "start":{"dateTime":"2027-01-03T13:00:00+01:00","timeZone":"Europe/Berlin"},
         "end":{"dateTime":"2027-01-03T14:30:00+01:00"},
         "organizer":{"email":"sam@example.com","self":true}},
        {"id":"a2_20270104T090000Z","summary":"Standup",
         "hangoutLink":"https://meet.google.com/abc-defg-hij",
         "start":{"dateTime":"2027-01-04T09:00:00Z"},"end":{"dateTime":"2027-01-04T09:15:00Z"},
         "organizer":{"email":"nora@example.com"},
         "attendees":[{"email":"sam@example.com","self":true,"responseStatus":"accepted"},
          {"displayName":"Nora","email":"nora@example.com","organizer":true},
          {"displayName":"Room 2","resource":true}]},
        {"id":"a3","start":{"date":"2027-02-14"},"end":{"date":"2027-02-19"},
         "organizer":{"self":true},"htmlLink":"http://elsewhere"},
        {"id":"a4","status":"cancelled","start":{"date":"2027-02-14"},"end":{"date":"2027-02-15"}},
        {"id":"a5","eventType":"workingLocation","start":{"date":"2027-02-14"},
         "end":{"date":"2027-02-15"}},
        {"id":"a6","start":{"dateTime":"soon"},"end":{}}]}"#;

    fn at(y: i64, m: i64, d: i64, h: i64) -> i64 {
        days(y, m, d) * DAY + h * 3600
    }

    #[test]
    fn reads_what_is_on() {
        let l = read(PAGE.as_bytes(), HERE).unwrap();
        assert_eq!((l.name.as_str(), l.zone.as_str()), ("Sam", "Europe/Berlin"));
        assert_eq!((l.whose.as_str(), l.more.as_deref()), ("sam@example.com", Some("n/1")));
        let ids: Vec<_> = l.events.iter().map(|e| e.meeting.id.as_str()).collect();
        assert_eq!(ids, ["a1", "a2_20270104T090000Z", "a3"]);
        let [lunch, standup, away] = &l.events[..] else { panic!() };
        let m = &lunch.meeting;
        assert_eq!((m.title.as_str(), m.place.as_str()), ("Lunch", "Harbour Café"));
        assert_eq!((m.start, m.end - m.start), (at(2027, 1, 3, 12), 90 * 60));
        assert_eq!(m.about.address, "Harbour Café, Main Street 4");
        assert_eq!(m.about.notes, "Bring cake");
        assert!(lunch.mine && lunch.page.ends_with("eid=x"));
        // others would have to hear of a change
        assert!(!standup.mine);
        assert_eq!(standup.meeting.link.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        let people: Vec<_> =
            standup.meeting.about.people.iter().map(|p| (&*p.name, p.comes)).collect();
        assert_eq!(people, [("Nora", Comes::Unsaid), ("sam@example.com", Comes::Yes)]);
        // whole days are from midnight to midnight here
        let m = &away.meeting;
        assert!(m.all_day && away.mine && away.page.is_empty() && m.title == "Busy");
        assert_eq!((m.start, m.end - m.start), (at(2027, 2, 14, 0) - 3600, 5 * DAY));
        assert!(read(b"no", HERE).is_none() && read(b"{}", HERE).is_none());
        assert_eq!(read(br#"{"items":[]}"#, HERE), Some(Listed::default()));
    }

    #[test]
    fn understands_every_way_to_say_when() {
        let of = |t: &str| time(&json!({ "dateTime": t }), HERE).map(|t| t.0);
        let noon = Some(at(2027, 1, 3, 12));
        for t in [
            "2027-01-03T12:00:00Z",
            "2027-01-03T12:00:00.000Z",
            "2027-01-03T13:00:00+01:00",
            "2027-01-03T06:30:00-05:30",
        ] {
            assert_eq!(of(t), noon, "{t}");
        }
        for odd in ["", "2027-01-03", "2027-01-03T12:00:00", "2027-13-03T12:00:00Z", "é27-01-03T"]
        {
            assert_eq!(of(odd), None, "{odd}");
        }
    }

    fn lunch() -> Plan {
        Plan {
            what: "Lunch".into(),
            place: String::new(),
            start: at(2027, 1, 3, 13),
            long: 3600,
            whole: false,
            every: None,
        }
    }

    #[test]
    fn sends_something_new() {
        let v: Value =
            serde_json::from_str(&new(&lunch(), "0a1b2c", "Europe/Berlin", HERE)).unwrap();
        assert_eq!(
            (&v["id"], &v["start"]["dateTime"]),
            (&json!("0a1b2c"), &json!("2027-01-03T12:00:00Z"))
        );
        assert_eq!(v["end"]["dateTime"], "2027-01-03T13:00:00Z");
        assert_eq!(v["start"]["timeZone"], "Europe/Berlin");
        assert!(v.get("location").is_none() && v.get("recurrence").is_none());
        let p = Plan { every: Some(Every::Workday), place: "Porto".into(), ..lunch() };
        let v: Value = serde_json::from_str(&new(&p, "0a1b2c", "Europe/Berlin", HERE)).unwrap();
        assert_eq!(v["recurrence"][0], "RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR");
        assert_eq!(v["location"], "Porto");
    }

    #[test]
    fn sends_only_what_is_different() {
        let was = lunch();
        assert_eq!(changed(&was, &was, "", HERE), None);
        let p = Plan { what: "Late \"lunch\"".into(), ..was.clone() };
        assert_eq!(changed(&was, &p, "", HERE).unwrap(), r#"{"summary":"Late \"lunch\""}"#);
        let p = Plan { whole: true, start: at(2027, 1, 3, 0), long: 2 * DAY, ..was.clone() };
        let v: Value = serde_json::from_str(&changed(&was, &p, "", HERE).unwrap()).unwrap();
        assert!(v.get("summary").is_none() && v["start"]["dateTime"].is_null());
        assert_eq!(
            (&v["start"]["date"], &v["end"]["date"]),
            (&json!("2027-01-03"), &json!("2027-01-05"))
        );
        // a place can go as well
        let with = Plan { place: "Porto".into(), ..was.clone() };
        assert_eq!(changed(&with, &was, "", HERE).unwrap(), r#"{"location":""}"#);
    }

    #[test]
    fn asks_for_no_more_than_it_needs() {
        let link = asks("hash", "word", "http://127.0.0.1:5000/island");
        assert!(
            link.contains("calendar.events%20") && link.matches("auth%2F").count() == 2,
            "{link}"
        );
        assert!(link.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Fisland&"));
        let form = with_code("4/0Ab", "verifier", "http://127.0.0.1:5000/island", "shh");
        assert!(form.contains("code=4%2F0Ab&") && form.contains("client_secret=shh"));
        assert!(may(format!(r#"{{"scope":"openid {SCOPE}"}}"#).as_bytes()));
        assert!(!may(br#"{"scope":"openid"}"#) && !may(b"no"));
        assert!(sees_others(format!(r#"{{"scope":"{SCOPE} {LIST}"}}"#).as_bytes()));
        assert!(!sees_others(format!(r#"{{"scope":"{SCOPE}"}}"#).as_bytes()));
        let page = br#"{"items":[{"id":"sam@example.com","primary":true,"selected":true},
            {"id":"days#holiday@example.com","selected":true},{"id":"unticked"}]}"#;
        assert_eq!(ticked(page), Some(vec!["days#holiday@example.com".into()]));
        let other = list("days#holiday@example.com", 0, 1, None);
        assert!(other.contains("/calendars/days%23holiday%40example.com/events?"), "{other}");
        let all = list(MAIN, at(2027, 1, 1, 0), at(2027, 2, 1, 0), Some("n/1"));
        assert!(
            all.contains("timeMin=2027-01-01T00%3A00%3A00Z&") && all.ends_with("pageToken=n%2F1")
        );
        assert_eq!(one("a/b"), format!("{EVENTS}/a%2Fb"));
    }
}
