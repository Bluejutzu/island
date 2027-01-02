//! Home Assistant: how to sign in there, its notifications, and a card with what someone gave
//! the label "Island". Of everything else in the house it hears nothing.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::connect::feeds::{Note, Word, split};
use crate::music::lyrics::encoded;
use crate::program::slips::{LINES, Line};
use crate::program::talk::clean;

/// Where it is unless someone moved it. Newer versions may have no port in it.
pub const USUAL: [&str; 2] = ["http://homeassistant.local:8123", "http://homeassistant.local"];
/// What's on the card has this label.
const LABEL: &str = "island";
const WORDS: usize = 40;

/// Without the page someone was on when they copied it. A lone word could be anything, such
/// as a password, so it has to look like an address.
pub fn address(text: &str) -> Option<String> {
    let (site, _) = split(text, "http")?;
    (text.contains("://") || site.contains(".local")).then_some(site)
}

/// The page to say yes on. It takes the address the browser comes back to as the app's name.
pub fn asks(site: &str, client: &str, back: &str, challenge: &str, state: &str) -> String {
    let (client, back) = (encoded(client), encoded(back));
    format!(
        "{site}/auth/authorize?response_type=code&client_id={client}&redirect_uri={back}\
         &state={state}&code_challenge={challenge}&code_challenge_method=S256"
    )
}

pub fn with_code(client: &str, code: &str, verifier: &str) -> String {
    let (client, code) = (encoded(client), encoded(code));
    format!("grant_type=authorization_code&code={code}&client_id={client}&code_verifier={verifier}")
}

pub fn with_token(client: &str, token: &str) -> String {
    format!(
        "grant_type=refresh_token&refresh_token={}&client_id={}",
        encoded(token),
        encoded(client)
    )
}

/// One conversation, from the first hello on.
#[derive(Debug, Default)]
pub struct Talk {
    site: String,
    key: String,
    last: u64,
    /// The question about what there is, and the one that tells when something on the card
    /// changes.
    lists: Option<u64>,
    follows: Option<u64>,
    /// What's on the card, in order.
    shown: Vec<String>,
    states: BTreeMap<String, Map<String, Value>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    pub answers: Vec<String>,
    pub words: Vec<Word>,
    pub open: bool,
    /// It doesn't take the key.
    pub refused: bool,
}

impl Talk {
    pub fn new(site: &str, key: &str) -> Self {
        Self { site: site.into(), key: key.into(), ..Self::default() }
    }

    fn ask(&mut self, heard: &mut Heard, mut what: Value) -> u64 {
        self.last += 1;
        what["id"] = self.last.into();
        heard.answers.push(what.to_string());
        self.last
    }

    fn list(&mut self, heard: &mut Heard) {
        self.lists = Some(self.ask(heard, json!({ "type": "config/entity_registry/list" })));
    }

    pub fn hear(&mut self, text: &str) -> Heard {
        let mut heard = Heard::default();
        let Ok(v) = serde_json::from_str::<Value>(text) else { return heard };
        match v["type"].as_str() {
            Some("auth_required") => {
                heard.answers.push(json!({ "type": "auth", "access_token": self.key }).to_string());
            }
            Some("auth_ok") => {
                heard.open = true;
                self.ask(&mut heard, json!({ "type": "persistent_notification/subscribe" }));
                let changes =
                    json!({ "type": "subscribe_events", "event_type": "entity_registry_updated" });
                self.ask(&mut heard, changes);
                self.list(&mut heard);
            }
            Some("auth_invalid") => heard.refused = true,
            Some("result") if v["id"].as_u64() == self.lists && v["success"] == true => {
                self.lists = None;
                self.choose(&v["result"], &mut heard);
            }
            Some("event") if v["id"].as_u64().is_some_and(|i| Some(i) == self.follows) => {
                if self.change(&v["event"]) {
                    heard.words.push(self.card());
                }
            }
            Some("event") => self.happened(&v["event"], &mut heard),
            _ => {}
        }
        heard
    }

    fn happened(&mut self, e: &Value, heard: &mut Heard) {
        // those from before were seen there already
        if e["type"] == "added" {
            for n in e["notifications"].as_object().into_iter().flat_map(Map::values) {
                let text = |k: &str| n[k].as_str().unwrap_or_default();
                heard.words.push(Word::Note(Note::new(text("title"), text("message"), &self.site)));
            }
        }
        if e["event_type"] == "entity_registry_updated" {
            let d = &e["data"];
            let mine = d["entity_id"].as_str().is_some_and(|i| self.states.contains_key(i));
            let another = !d["changes"]["labels"].is_null() || !d["changes"]["entity_id"].is_null();
            if (another || mine && d["action"] == "remove") && self.lists.is_none() {
                self.list(heard);
            }
        }
    }

    /// Follows those with the label, and lets go of the others.
    fn choose(&mut self, all: &Value, heard: &mut Heard) {
        let has = |e: &&Value| {
            e["disabled_by"].is_null()
                && e["labels"].as_array().is_some_and(|l| l.iter().any(|l| l == LABEL))
        };
        let all = all.as_array().into_iter().flatten().filter(has);
        let mut ids: Vec<_> =
            all.filter_map(|e| e["entity_id"].as_str().map(String::from)).collect();
        ids.sort();
        ids.truncate(LINES);
        if ids == self.shown {
            return;
        }
        if let Some(old) = self.follows.take() {
            self.ask(heard, json!({ "type": "unsubscribe_events", "subscription": old }));
        }
        self.states.clear();
        self.shown = ids;
        if self.shown.is_empty() {
            heard.words.push(self.card());
        } else {
            let asks = json!({ "type": "subscribe_entities", "entity_ids": self.shown });
            self.follows = Some(self.ask(heard, asks));
        }
    }

    /// Takes in what's new, which only names what's different. Whether anything was.
    fn change(&mut self, e: &Value) -> bool {
        let before = self.states.clone();
        let fill = |to: &mut Map<String, Value>, new: &Value| {
            if let Some(s) = new.get("s") {
                to.insert("s".into(), s.clone());
            }
            for (k, v) in new["a"].as_object().into_iter().flatten() {
                if k == "friendly_name" || k == "unit_of_measurement" {
                    to.insert(k.clone(), v.clone());
                }
            }
        };
        for (id, new) in e["a"].as_object().into_iter().flatten() {
            let mut state = Map::new();
            fill(&mut state, new);
            self.states.insert(id.clone(), state);
        }
        for (id, new) in e["c"].as_object().into_iter().flatten() {
            if let Some(state) = self.states.get_mut(id) {
                fill(state, &new["+"]);
            }
        }
        for id in e["r"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            self.states.remove(id);
        }
        self.states != before
    }

    fn card(&self) -> Word {
        let lines = self.shown.iter().filter_map(|id| Some(line(id, self.states.get(id)?)));
        Word::Card(lines.collect(), self.site.clone())
    }
}

fn line(id: &str, state: &Map<String, Value>) -> Line {
    let text = |k: &str| state.get(k).and_then(Value::as_str).unwrap_or_default();
    let name = if text("friendly_name").is_empty() { id } else { text("friendly_name") };
    let (value, unit) = (text("s"), text("unit_of_measurement"));
    let number = value.parse::<f64>().ok().filter(|n| n.is_finite());
    let value = match number {
        // nobody needs more than that of a temperature
        Some(n) if value.split('.').nth(1).is_some_and(|d| d.len() > 2) => format!("{n:.1}"),
        Some(_) => value.into(),
        None if value == "on" => "On".to_owned(),
        None if value == "off" => "Off".to_owned(),
        None => {
            let words = value.replace('_', " ");
            let mut all = words.chars();
            all.next().map(|c| c.to_uppercase().chain(all).collect()).unwrap_or_default()
        }
    };
    let value = if unit.is_empty() { value } else { format!("{value} {unit}") };
    let part =
        number.filter(|n| unit == "%" && (0.0..=100.0).contains(n)).map(|n| n as f32 / 100.0);
    Line { name: clean(name, WORDS), value: clean(&value, WORDS), part }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "http://homeassistant.local:8123";

    fn listed(ids: &[&str]) -> Value {
        let mut all: Vec<_> = ids
            .iter()
            .map(|i| json!({ "entity_id": i, "labels": ["island"], "disabled_by": null }))
            .collect();
        all.push(json!({ "entity_id": "light.other", "labels": [], "disabled_by": null }));
        all.push(json!({ "entity_id": "sensor.off", "labels": ["island"], "disabled_by": "user" }));
        all.into()
    }

    /// Signed in, with these on the card.
    fn open(ids: &[&str]) -> (Talk, Heard) {
        let mut t = Talk::new(SITE, "key");
        assert!(
            t.hear(r#"{"type":"auth_required"}"#).answers[0].contains("\"access_token\":\"key\"")
        );
        let heard = t.hear(r#"{"type":"auth_ok"}"#);
        assert!(heard.open && heard.answers.len() == 3);
        let heard = t.hear(
            &json!({ "id": 3, "type": "result", "success": true, "result": listed(ids) })
                .to_string(),
        );
        (t, heard)
    }

    #[test]
    fn takes_any_page_of_it() {
        for a in [
            "homeassistant.local:8123",
            "http://homeassistant.local:8123/lovelace/0",
            "HTTP://homeassistant.local:8123/",
        ] {
            assert_eq!(address(a).as_deref(), Some(SITE), "{a}");
        }
        assert_eq!(
            address("https://home.example.com/x").as_deref(),
            Some("https://home.example.com")
        );
        for bad in
            ["http://home.example.com", "home.example.com", "milk and eggs", "hunter2", "a:8123"]
        {
            assert_eq!(address(bad), None, "{bad}");
        }
    }

    #[test]
    fn signs_in() {
        let client = "http://127.0.0.1:5000/";
        let page = asks(SITE, client, "http://127.0.0.1:5000/island", "ch", "st");
        assert!(page.starts_with("http://homeassistant.local:8123/auth/authorize?"));
        assert!(page.contains("client_id=http%3A%2F%2F127.0.0.1%3A5000%2F&"));
        assert!(with_code(client, "a b", "v").contains("code=a%20b"));
        assert!(with_token(client, "t").starts_with("grant_type=refresh_token&refresh_token=t&"));
        assert!(Talk::new(SITE, "x").hear(r#"{"type":"auth_invalid"}"#).refused);
    }

    #[test]
    fn only_follows_what_has_the_label() {
        let (_, heard) = open(&["sensor.b", "lock.a"]);
        assert_eq!(heard.answers.len(), 1);
        assert!(heard.answers[0].contains(r#""entity_ids":["lock.a","sensor.b"]"#), "{heard:?}");
        let (_, none) = open(&[]);
        assert!(none.answers.is_empty() && none.words.is_empty());
    }

    #[test]
    fn keeps_the_card_up_to_date() {
        let (mut t, _) = open(&["lock.a", "sensor.b"]);
        let all = json!({ "id": 4, "type": "event", "event": { "a": {
            "lock.a": { "s": "not_locked", "a": { "friendly_name": "Front door" }, "lc": 1.0 },
            "sensor.b": { "s": "21.4567", "a": { "friendly_name": "Kitchen", "unit_of_measurement": "°C" } },
        } } });
        let line =
            |name: &str, value: &str, part| Line { name: name.into(), value: value.into(), part };
        let card = |lines| vec![Word::Card(lines, SITE.into())];
        let both = vec![line("Front door", "Not locked", None), line("Kitchen", "21.5 °C", None)];
        assert_eq!(t.hear(&all.to_string()).words, card(both));
        let change =
            |c: Value| json!({ "id": 4, "type": "event", "event": { "c": c } }).to_string();
        let now = t
            .hear(&change(
                json!({ "sensor.b": { "+": { "s": "40", "a": { "unit_of_measurement": "%" } } } }),
            ))
            .words;
        assert_eq!(
            now,
            card(vec![line("Front door", "Not locked", None), line("Kitchen", "40 %", Some(0.4))])
        );
        // something that isn't shown is no news
        assert!(
            t.hear(&change(json!({ "sensor.b": { "+": { "lu": 5.0, "a": { "icon": "x" } } } })))
                .words
                .is_empty()
        );
        let gone = json!({ "id": 4, "type": "event", "event": { "r": ["lock.a"] } }).to_string();
        assert_eq!(t.hear(&gone).words, card(vec![line("Kitchen", "40 %", Some(0.4))]));
    }

    #[test]
    fn notices_another_label() {
        let (mut t, _) = open(&["lock.a"]);
        let updated = |data: Value| {
            json!({ "id": 2, "type": "event", "event": { "event_type": "entity_registry_updated", "data": data } }).to_string()
        };
        assert!(
            t.hear(&updated(
                json!({ "action": "update", "entity_id": "x.y", "changes": { "icon": 1 } })
            ))
            .answers
            .is_empty()
        );
        let asks =
            updated(json!({ "action": "update", "entity_id": "x.y", "changes": { "labels": [] } }));
        assert!(t.hear(&asks).answers[0].contains("entity_registry/list"));
        // one answer is on its way already
        assert!(t.hear(&asks).answers.is_empty());
        let heard = t.hear(
            &json!({ "id": 5, "type": "result", "success": true, "result": listed(&[]) })
                .to_string(),
        );
        assert!(
            heard.answers[0].contains("unsubscribe_events")
                && heard.answers[0].contains("\"subscription\":4")
        );
        assert_eq!(heard.words, [Word::Card(Vec::new(), SITE.into())]);
    }

    #[test]
    fn says_new_notifications() {
        let (mut t, _) = open(&[]);
        let says = |kind: &str| {
            let n = json!({ "x": { "title": "Washing", "message": "It’s done", "notification_id": "x" } });
            json!({ "id": 1, "type": "event", "event": { "type": kind, "notifications": n } })
                .to_string()
        };
        let words = t.hear(&says("added")).words;
        assert!(
            matches!(&words[..], [Word::Note(n)] if n.words == "Washing · It’s done" && n.link == SITE)
        );
        for kind in ["current", "removed", "updated"] {
            assert!(t.hear(&says(kind)).words.is_empty(), "{kind}");
        }
        for odd in ["", "[]", r#"{"type":"event"}"#, r#"{"type":"result","id":9}"#] {
            assert_eq!(t.hear(odd), Heard::default(), "{odd}");
        }
    }
}
