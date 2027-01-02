//! What OBS says through its own WebSocket server: recording, streaming and saved replays.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::connect::feeds::{Note, Word};
use crate::music::next::base64;

/// Where OBS keeps how to reach it, below `%APPDATA%`.
pub const CONFIG: &str = r"obs-studio\plugin_config\obs-websocket\config.json";
/// Only about recording and streaming, out of all it could tell.
const OUTPUTS: u32 = 1 << 6;
/// What it closes with when the password is wrong.
pub const WRONG: u16 = 4009;

const RECORD: &str = "own:obs:record";
const STREAM: &str = "own:obs:stream";

/// How to get in.
#[derive(Debug, PartialEq)]
pub struct Door {
    pub port: u16,
    password: String,
}

impl Door {
    /// `None` while the server is switched off in OBS.
    pub fn read(config: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(config).ok()?;
        let port = v["server_port"].as_u64().map_or(Some(4455), |p| u16::try_from(p).ok())?;
        let password = v["server_password"].as_str().unwrap_or_default().into();
        (v["server_enabled"] == true).then_some(Self { port, password })
    }

    /// The password itself is never sent, only proof of knowing it.
    fn proof(&self, hello: &Value, hash: &dyn Fn(&[u8]) -> Option<[u8; 32]>) -> Option<String> {
        let (salt, challenge) = (hello["salt"].as_str()?, hello["challenge"].as_str()?);
        let secret = plain(&hash(format!("{}{salt}", self.password).as_bytes())?);
        Some(plain(&hash(format!("{secret}{challenge}").as_bytes())?))
    }
}

/// Base64 as most others write it.
fn plain(bytes: &[u8]) -> String {
    let mut out = base64(bytes).replace('-', "+").replace('_', "/");
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

fn status(what: &str) -> String {
    json!({ "op": 6, "d": { "requestType": what, "requestId": what } }).to_string()
}

#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    /// To send back.
    pub answers: Vec<String>,
    pub words: Vec<Word>,
    /// It let the island in.
    pub open: bool,
}

/// What one message means. How long something goes on is asked for, and not guessed.
pub fn hear(text: &str, door: &Door, hash: &dyn Fn(&[u8]) -> Option<[u8; 32]>) -> Heard {
    let mut heard = Heard::default();
    let Ok(v) = serde_json::from_str::<Value>(text) else { return heard };
    let d = &v["d"];
    match v["op"].as_u64() {
        Some(0) => {
            let mut me = json!({ "rpcVersion": 1, "eventSubscriptions": OUTPUTS });
            if let Some(proof) = door.proof(&d["authentication"], hash) {
                me["authentication"] = proof.into();
            }
            heard.answers.push(json!({ "op": 1, "d": me }).to_string());
        }
        Some(2) => {
            heard.open = true;
            heard.answers = vec![status("GetRecordStatus"), status("GetStreamStatus")];
        }
        Some(5) => happened(d, &mut heard),
        Some(7) => {
            let (id, title) = match d["requestType"].as_str() {
                Some("GetRecordStatus") => (RECORD, "Recording"),
                Some("GetStreamStatus") => (STREAM, "You’re live"),
                _ => return heard,
            };
            let all = &d["responseData"];
            if d["requestStatus"]["result"] != true {
                return heard;
            }
            heard.words.push(if all["outputActive"] == true {
                let ago = all["outputDuration"].as_f64().unwrap_or_default().max(0.0) / 1000.0;
                Word::Goes { id, title, ago, paused: all["outputPaused"] == true }
            } else {
                Word::Ends(id)
            });
        }
        _ => {}
    }
    heard
}

fn happened(d: &Value, heard: &mut Heard) {
    let all = &d["eventData"];
    let state = all["outputState"].as_str().unwrap_or_default();
    let state = state.strip_prefix("OBS_WEBSOCKET_OUTPUT_").unwrap_or_default();
    let saved = |own, path: &Value| {
        let path = path.as_str().filter(|p| !p.is_empty())?;
        let name = path.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
        // OBS writes them the other way round
        let file = Some(PathBuf::from(path.replace('/', "\\")));
        Some(Word::Note(Note { own, words: name, file, ..Note::default() }))
    };
    match (d["eventType"].as_str(), state) {
        (Some("RecordStateChanged"), "STARTED" | "PAUSED" | "RESUMED") => {
            heard.answers.push(status("GetRecordStatus"));
        }
        (Some("RecordStateChanged"), "STOPPED") => {
            heard.words.push(Word::Ends(RECORD));
            heard.words.extend(saved("Recording saved", &all["outputPath"]));
        }
        (Some("StreamStateChanged"), "STARTED" | "RECONNECTED") => {
            heard.answers.push(status("GetStreamStatus"));
        }
        (Some("StreamStateChanged"), "STOPPED") => heard.words.push(Word::Ends(STREAM)),
        (Some("ReplayBufferSaved"), _) => {
            heard.words.extend(saved("Replay saved", &all["savedReplayPath"]));
        }
        _ => {}
    }
}

/// Nothing goes on once OBS is closed.
pub fn gone() -> Vec<Word> {
    vec![Word::Ends(RECORD), Word::Ends(STREAM)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_hash(_: &[u8]) -> Option<[u8; 32]> {
        Some([0; 32])
    }

    fn door() -> Door {
        Door { port: 4455, password: "secret".into() }
    }

    fn event(kind: &str, data: Value) -> Heard {
        let text =
            json!({ "op": 5, "d": { "eventType": kind, "eventIntent": 64, "eventData": data } });
        hear(&text.to_string(), &door(), &no_hash)
    }

    fn state(kind: &str, state: &str) -> Heard {
        event(
            kind,
            json!({ "outputActive": true, "outputState": format!("OBS_WEBSOCKET_OUTPUT_{state}"), "outputPath": "C:/Videos/a.mkv" }),
        )
    }

    #[test]
    fn reads_how_to_reach_it() {
        let on = br#"{"server_enabled": true, "server_port": 4460, "auth_required": true, "server_password": "x"}"#;
        assert_eq!(Door::read(on), Some(Door { port: 4460, password: "x".into() }));
        assert_eq!(Door::read(br#"{"server_enabled": true}"#).map(|d| d.port), Some(4455));
        for off in [
            "",
            "{}",
            r#"{"server_enabled": false}"#,
            r#"{"server_enabled": true, "server_port": 99999}"#,
        ] {
            assert_eq!(Door::read(off.as_bytes()), None, "{off}");
        }
    }

    #[test]
    fn says_hello_without_the_password() {
        let hello =
            r#"{"op":0,"d":{"rpcVersion":1,"authentication":{"challenge":"c","salt":"s"}}}"#;
        let heard = hear(hello, &door(), &no_hash);
        assert!(
            heard.answers[0].contains("\"authentication\":\"AAAA")
                && !heard.answers[0].contains("secret")
        );
        assert!(heard.answers[0].contains("\"eventSubscriptions\":64") && !heard.open);
        // without one it doesn't ask
        let heard = hear(r#"{"op":0,"d":{"rpcVersion":1}}"#, &door(), &no_hash);
        assert!(!heard.answers[0].contains("authentication"));
        assert!(hear(r#"{"op":2,"d":{}}"#, &door(), &no_hash).open);
    }

    #[test]
    fn writes_base64_like_others() {
        assert_eq!(plain(b"ab"), "YWI=");
        assert_eq!(plain(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn knows_how_long_it_goes_on() {
        let says = |active: bool, paused: bool| {
            let data =
                json!({ "outputActive": active, "outputPaused": paused, "outputDuration": 61500 });
            let d = json!({ "requestType": "GetRecordStatus", "requestStatus": { "result": true }, "responseData": data });
            hear(&json!({ "op": 7, "d": d }).to_string(), &door(), &no_hash).words
        };
        let goes = |paused| vec![Word::Goes { id: RECORD, title: "Recording", ago: 61.5, paused }];
        assert_eq!((says(true, false), says(true, true)), (goes(false), goes(true)));
        assert_eq!(says(false, false), [Word::Ends(RECORD)]);
    }

    #[test]
    fn hears_what_happens() {
        for s in ["STARTED", "PAUSED", "RESUMED"] {
            let heard = state("RecordStateChanged", s);
            assert!(heard.words.is_empty() && heard.answers[0].contains("GetRecordStatus"), "{s}");
        }
        assert_eq!(state("RecordStateChanged", "STOPPING"), Heard::default());
        let words = state("RecordStateChanged", "STOPPED").words;
        let Word::Note(n) = &words[1] else { panic!("{words:?}") };
        assert_eq!((n.own, n.words.as_str()), ("Recording saved", "a.mkv"));
        assert_eq!(n.file, Some(PathBuf::from(r"C:\Videos\a.mkv")));
        assert_eq!(state("StreamStateChanged", "STOPPED").words, [Word::Ends(STREAM)]);
        assert_eq!(
            event("ReplayBufferSaved", json!({ "savedReplayPath": "C:/r.mkv" })).words.len(),
            1
        );
        for odd in ["", "{}", "[]", r#"{"op":5}"#, r#"{"op":7,"d":{"requestType":"x"}}"#] {
            assert_eq!(hear(odd, &door(), &no_hash), Heard::default(), "{odd}");
        }
    }
}
