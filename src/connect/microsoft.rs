//! Outlook's calendar and Microsoft To Do, for whoever connects them: how they're asked, and
//! what they say.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::connect::google::{Event, time, written};
use crate::day::calendar::{About, Comes, Meeting, Offset, Person, plain, room, where_it_is};
use crate::desk::notes::Theirs;
use crate::music::lyrics::encoded;

/// The island's own app at Microsoft. It's for personal accounts, and has no secret.
pub const CLIENT: &str = "cf4397c1-471d-4750-8990-fd931b4d961e";
pub const LOGIN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
pub const GRAPH: &str = "https://graph.microsoft.com/v1.0/me";
/// The calendar only to look at it, and tasks to tick them off as well.
const SCOPE: &str = "offline_access Calendars.Read Tasks.ReadWrite";
const DAY: i64 = 86_400;
/// More calendars, lists and guests than anyone looks at.
const MANY: usize = 20;
const PEOPLE: usize = 60;

/// Where someone tells Microsoft that the island may look, which sends the browser `back`.
pub fn asks(challenge: &str, state: &str, back: &str) -> String {
    let (back, scope) = (encoded(back), encoded(SCOPE));
    format!(
        "{LOGIN}/authorize?client_id={CLIENT}&response_type=code&redirect_uri={back}\
         &scope={scope}&state={state}&prompt=select_account\
         &code_challenge_method=S256&code_challenge={challenge}"
    )
}

/// What's sent for a code, and for more time later on.
pub fn with_code(code: &str, verifier: &str, back: &str) -> String {
    format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={CLIENT}\
         &code_verifier={verifier}",
        encoded(code),
        encoded(back)
    )
}

pub fn with_token(refresh: &str) -> String {
    format!(
        "grant_type=refresh_token&refresh_token={}&client_id={CLIENT}&scope={}",
        encoded(refresh),
        encoded(SCOPE)
    )
}

/// All calendars, and all lists of tasks.
pub const CALENDARS: &str = "/calendars?$select=id&$top=20";
pub const LISTS: &str = "/todo/lists";

/// What they're called there. `None` if that's something else.
pub fn ids(page: &[u8]) -> Option<Vec<String>> {
    let v: Value = serde_json::from_slice(page).ok()?;
    // mails with a flag aren't tasks
    let own = |v: &&Value| v["wellknownListName"] != "flaggedEmails";
    let all = v["value"].as_array()?.iter().filter(own);
    Some(all.filter_map(|v| v["id"].as_str().map(str::to_owned)).take(MANY).collect())
}

/// Everything in a calendar between two times.
pub fn view(calendar: &str, from: i64, to: i64) -> String {
    format!(
        "/calendars/{}/calendarView?startDateTime={}&endDateTime={}&$top=500&$select=id,subject,\
         bodyPreview,start,end,isAllDay,isCancelled,location,onlineMeeting,onlineMeetingUrl,\
         organizer,attendees,webLink",
        encoded(calendar),
        encoded(&written(from, true)),
        encoded(&written(to, true))
    )
}

/// What's still to be done on a list.
pub fn tasks(list: &str) -> String {
    format!("/todo/lists/{}/tasks?$top=100&$filter=status%20ne%20%27completed%27", encoded(list))
}

/// Where the next page is, which is nowhere else than at Microsoft.
pub fn more(page: &[u8], site: &str) -> Option<String> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let more = v["@odata.nextLink"].as_str()?;
    let host = site.split('/').take(3).collect::<Vec<_>>().join("/") + "/";
    more.starts_with(&host).then(|| more.to_owned())
}

/// `offset` knows how far the clock here is from UTC, as whole days start at midnight.
pub fn events(page: &[u8], offset: Offset) -> Option<Vec<Event>> {
    let v: Value = serde_json::from_slice(page).ok()?;
    Some(v["value"].as_array()?.iter().filter_map(|i| event(i, offset)).collect())
}

fn event(i: &Value, offset: Offset) -> Option<Event> {
    if i["isCancelled"] == true {
        return None;
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_owned();
    let all_day = i["isAllDay"] == true;
    let (start, end) = (when(&i["start"], all_day, offset)?, when(&i["end"], all_day, offset)?);
    let (said, notes) = (text(&i["location"]["displayName"]), text(&i["bodyPreview"]));
    let calls = [text(&i["onlineMeeting"]["joinUrl"]), text(&i["onlineMeetingUrl"])];
    let link = calls.iter().chain([&said, &notes]).find_map(|w| room(w));
    let (place, address) = where_it_is(&said);
    let host = &i["organizer"]["emailAddress"]["address"];
    let guests = i["attendees"].as_array().into_iter().flatten();
    let mut people: Vec<_> = guests.filter_map(|g| person(g, host)).take(PEOPLE).collect();
    people.sort_by_key(|p| !p.hosts);
    let title = text(&i["subject"]);
    let meeting = Meeting {
        id: i["id"].as_str()?.to_owned(),
        title: if title.is_empty() { "Busy".into() } else { title },
        place,
        start,
        end: end.max(start),
        all_day,
        link,
        turn: String::new(),
        about: Arc::new(About { notes: plain(&notes), address, at: None, people }),
    };
    let page = text(&i["webLink"]);
    let page = if page.starts_with("https://") { page } else { String::new() };
    Some(Event { meeting, mine: false, page })
}

fn person(g: &Value, host: &Value) -> Option<Person> {
    if g["type"] == "resource" {
        return None;
    }
    let who = &g["emailAddress"];
    let name = [&who["name"], &who["address"]].into_iter().filter_map(Value::as_str);
    let name = name.into_iter().find(|n| !n.is_empty())?;
    let comes = match g["status"]["response"].as_str().unwrap_or_default() {
        "accepted" | "organizer" => Comes::Yes,
        "tentativelyAccepted" => Comes::Maybe,
        "declined" => Comes::No,
        _ => Comes::Unsaid,
    };
    Some(Person { name: name.into(), comes, hosts: host.is_string() && who["address"] == *host })
}

/// Times come in UTC without saying so, and whole days only as midnight.
fn when(v: &Value, all_day: bool, offset: Offset) -> Option<i64> {
    let t = v["dateTime"].as_str()?;
    let v = match all_day {
        true => json!({ "date": t.get(..10)? }),
        false => json!({ "dateTime": format!("{}Z", t.trim_end_matches('Z')) }),
    };
    time(&v, offset).map(|(t, _)| t)
}

/// A task that's still to be done.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub title: String,
    pub there: Theirs,
}

pub fn open(page: &[u8], list: &str, offset: Offset) -> Option<Vec<Task>> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let task = |t: &Value| {
        let title = t["title"].as_str()?.trim();
        if t["status"] == "completed" || title.is_empty() {
            return None;
        }
        // a day is midnight, in UTC or where it was picked
        let due = when(&t["dueDateTime"], false, offset).map(|at| match at % DAY {
            0 => at / DAY,
            _ => (at + offset(at)).div_euclid(DAY),
        });
        let id = tick(list, t["id"].as_str()?);
        Some(Task { title: title.into(), there: Theirs { id, due } })
    };
    Some(v["value"].as_array()?.iter().filter_map(task).collect())
}

/// Where a task is, to change it.
fn tick(list: &str, id: &str) -> String {
    format!("/todo/lists/{}/tasks/{}", encoded(list), encoded(id))
}

/// What's sent once it's done, or if that was a slip.
pub fn ticked(done: bool) -> String {
    json!({ "status": if done { "completed" } else { "notStarted" } }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::day::calendar::days;

    /// An hour ahead of UTC.
    const HERE: Offset = &|_| 3600;

    #[test]
    fn asks_only_for_what_it_needs() {
        let link = asks("hash", "word", "http://localhost:50123");
        assert!(link.starts_with("https://login.microsoftonline.com/consumers/"), "{link}");
        assert!(link.contains("redirect_uri=http%3A%2F%2Flocalhost%3A50123&"), "{link}");
        assert!(link.contains("Calendars.Read%20Tasks.ReadWrite&") && !link.contains("Mail"));
        assert!(with_code("M.C5_a!b*", "v", "http://localhost:1").contains("&code=M.C5_a%21b%2A&"));
        assert!(with_token("r").contains("refresh_token=r&client_id=cf4397c1"));
    }

    #[test]
    fn reads_what_is_on() {
        let page = r#"{"value":[
            {"id":"a=","subject":" Lunch ","bodyPreview":"Bring cake","isAllDay":false,
             "start":{"dateTime":"2027-01-03T12:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2027-01-03T13:30:00.0000000","timeZone":"UTC"},
             "location":{"displayName":"Harbour Café"},"webLink":"https://outlook.live.com/x",
             "organizer":{"emailAddress":{"name":"Nora","address":"nora@example.com"}},
             "attendees":[
              {"type":"required","status":{"response":"none"},
               "emailAddress":{"name":"Sam","address":"sam@example.com"}},
              {"type":"required","status":{"response":"organizer"},
               "emailAddress":{"name":"Nora","address":"nora@example.com"}},
              {"type":"resource","emailAddress":{"name":"Room 2"}}]},
            {"id":"b","subject":"","isAllDay":true,"webLink":"calc.exe",
             "start":{"dateTime":"2027-02-14T00:00:00.0000000"},
             "end":{"dateTime":"2027-02-16T00:00:00.0000000"},
             "onlineMeeting":{"joinUrl":"https://teams.microsoft.com/l/meetup-join/19%3a"}},
            {"id":"c","isCancelled":true,"start":{"dateTime":"2027-02-14T00:00:00"},
             "end":{"dateTime":"2027-02-16T00:00:00"}},
            {"id":"d","start":{},"end":{}}]}"#;
        let all = events(page.as_bytes(), HERE).unwrap();
        let [lunch, away] = &all[..] else { panic!("{all:?}") };
        let m = &lunch.meeting;
        assert_eq!((m.title.as_str(), m.place.as_str()), ("Lunch", "Harbour Café"));
        assert_eq!((m.start, m.end - m.start), (days(2027, 1, 3) * DAY + 12 * 3600, 5400));
        let people: Vec<_> = m.about.people.iter().map(|p| (&*p.name, p.comes, p.hosts)).collect();
        assert_eq!(people, [("Nora", Comes::Yes, true), ("Sam", Comes::Unsaid, false)]);
        assert!(!lunch.mine && lunch.page.starts_with("https://outlook") && away.page.is_empty());
        let m = &away.meeting;
        assert!(m.all_day && m.title == "Busy" && m.link.is_some());
        assert_eq!((m.start, m.end - m.start), (days(2027, 2, 14) * DAY - 3600, 2 * DAY));
        assert!(events(b"{}", HERE).is_none() && events(b"", HERE).is_none());
    }

    #[test]
    fn reads_what_is_to_do() {
        let page = r#"{"value":[
            {"id":"1=","title":" Buy milk ","status":"notStarted"},
            {"id":"2","title":"Call Sam","status":"inProgress",
             "dueDateTime":{"dateTime":"2027-01-05T00:00:00.0000000","timeZone":"UTC"}},
            {"id":"3","title":"Water the plants","status":"deferred",
             "dueDateTime":{"dateTime":"2027-01-04T23:00:00.0000000","timeZone":"UTC"}},
            {"id":"4","title":"Done","status":"completed"},{"id":"5","title":" "}]}"#;
        let all = open(page.as_bytes(), "l/1", HERE).unwrap();
        let day = Some(days(2027, 1, 5));
        let known: Vec<_> = all.iter().map(|t| (t.title.as_str(), t.there.due)).collect();
        assert_eq!(known, [("Buy milk", None), ("Call Sam", day), ("Water the plants", day)]);
        assert_eq!(all[0].there.id, "/todo/lists/l%2F1/tasks/1%3D");
        assert!(ticked(true).contains("completed") && ticked(false).contains("notStarted"));
        assert!(open(b"{}", "l", HERE).is_none());
    }

    #[test]
    fn goes_on_only_at_microsoft() {
        let page = |to: &str| format!(r#"{{"value":[],"@odata.nextLink":"{to}"}}"#).into_bytes();
        let next = "https://graph.microsoft.com/v1.0/me/calendars/x/calendarView?$skip=500";
        assert_eq!(more(&page(next), GRAPH).as_deref(), Some(next));
        for odd in ["https://graph.microsoft.com.example.com/x", "http://graph.microsoft.com/x", ""]
        {
            assert_eq!(more(&page(odd), GRAPH), None, "{odd}");
        }
        assert_eq!(more(br#"{"value":[]}"#, GRAPH), None);
        let lists = br#"{"value":[{"id":"a"},{"id":"b","wellknownListName":"flaggedEmails"}]}"#;
        assert_eq!(ids(lists), Some(vec!["a".into()]));
        assert!(view("a=", 0, DAY).contains("/a%3D/calendarView?startDateTime=1970-01-01T00%3A00"));
    }
}
