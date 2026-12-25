//! The words of a song, line by line, as lrclib.net has them.

use serde_json::Value;

use crate::genius;

/// Who has them. Nothing is asked unless you switch it on.
pub const HOST: &str = "https://lrclib.net";
/// Versions of a song this many seconds longer or shorter have other times.
const NEAR: f64 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Lyrics {
    /// When each line starts, in seconds, and what it says. That can be nothing,
    /// while only the music plays.
    pub lines: Vec<(f64, String)>,
}

impl Lyrics {
    /// Reads `[01:23.45] words`, with one or more times in front.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = Vec::new();
        for line in text.lines() {
            let (mut rest, mut times) = (line.trim(), Vec::new());
            while let Some((time, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
                let Some(at) = seconds(time) else { break };
                times.push(at);
                rest = after.trim_start();
            }
            let words: String = rest.chars().filter(|c| !c.is_control()).take(200).collect();
            lines.extend(times.into_iter().map(|t| (t, words.trim().to_owned())));
        }
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        lines.iter().any(|(_, w)| !w.is_empty()).then_some(Self { lines })
    }

    /// The line at this moment, or `None` before the first.
    pub fn at(&self, time: f64) -> Option<usize> {
        self.lines.partition_point(|(t, _)| *t <= time).checked_sub(1)
    }

    pub fn words(&self, i: usize) -> &str {
        self.lines.get(i).map_or("", |(_, w)| w)
    }

    /// How far along a line is, and in how many seconds the next one starts.
    pub fn along(&self, time: f64) -> (f32, Option<f64>) {
        let i = self.lines.partition_point(|(t, _)| *t <= time);
        let from = i.checked_sub(1).map_or(0.0, |i| self.lines[i].0);
        match self.lines.get(i) {
            Some((to, _)) => (((time - from) / (to - from)) as f32, Some(to - time)),
            // the last one takes a while as well
            None => (((time - from) / 5.0).min(1.0) as f32, None),
        }
    }
}

fn seconds(time: &str) -> Option<f64> {
    let (minutes, seconds) = time.split_once(':')?;
    let (minutes, seconds) = (minutes.parse::<u32>().ok()?, seconds.parse::<f64>().ok()?);
    (0.0..60.0).contains(&seconds).then_some(minutes as f64 * 60.0 + seconds)
}

/// The page with what's known about a song.
pub fn address(title: &str, artist: &str) -> String {
    let (title, artist) = genius::plainly(title, artist);
    format!("{HOST}/api/search?track_name={}&artist_name={}", encoded(&title), encoded(&artist))
}

fn encoded(words: &str) -> String {
    let mut out = String::new();
    for b in words.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The words of the version that's as long as this one.
pub fn read(page: &[u8], length: f64) -> Option<Lyrics> {
    let all: Value = serde_json::from_slice(page).ok()?;
    let far = |v: &Value| (v["duration"].as_f64().unwrap_or(f64::MAX) - length).abs();
    let has = |v: &&Value| v["syncedLyrics"].as_str().is_some_and(|w| !w.is_empty());
    let best = all.as_array()?.iter().filter(has).min_by(|a, b| far(a).total_cmp(&far(b)))?;
    (far(best) <= NEAR).then(|| best["syncedLyrics"].as_str().and_then(Lyrics::parse))?
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOME: &str = "[ar: Harbour Lights]\n[00:10.00] Low tide\n[00:12.50]\n\
                        [00:15.00][01:15.00] Out with the boats\nno time\n[00:99.00] wrong";

    #[test]
    fn reads_lines_with_their_times() {
        let l = Lyrics::parse(SOME).unwrap();
        let times: Vec<_> = l.lines.iter().map(|(t, _)| *t).collect();
        assert_eq!(times, [10.0, 12.5, 15.0, 75.0]);
        assert_eq!((l.at(9.9), l.at(10.0), l.at(80.0)), (None, Some(0), Some(3)));
        assert_eq!((l.words(0), l.words(1), l.words(3)), ("Low tide", "", "Out with the boats"));
        assert_eq!(l.along(5.0), (0.5, Some(5.0)));
        assert_eq!(l.along(11.25), (0.5, Some(1.25)));
        assert_eq!(l.along(500.0), (1.0, None));
        assert_eq!((Lyrics::parse(""), Lyrics::parse("[00:01.00] \nwords")), (None, None));
    }

    #[test]
    fn asks_for_the_song_only() {
        assert_eq!(
            address("Pothole (feat. Jaden Smith) - Remastered 2019", "Tyler, The Creator"),
            "https://lrclib.net/api/search?track_name=Pothole&artist_name=Tyler%20The%20Creator"
        );
        assert_eq!(encoded("Björk & co"), "Bj%C3%B6rk%20%26%20co");
    }

    #[test]
    fn takes_the_version_that_is_as_long() {
        let one =
            |length: f64, words: &str| format!(r#"{{"duration":{length},"syncedLyrics":{words}}}"#);
        let all = [
            one(180.0, r#""[00:01.00] short""#),
            one(200.0, "null"),
            one(202.0, r#""[00:01.00] right""#),
        ];
        let page = format!("[{}]", all.join(","));
        let found = |length| read(page.as_bytes(), length).map(|l| l.words(0).to_owned());
        assert_eq!(found(200.0).as_deref(), Some("right"));
        assert_eq!(found(178.0).as_deref(), Some("short"));
        assert_eq!((found(190.0), read(b"[]", 1.0), read(b"no", 1.0)), (None, None, None));
    }
}
