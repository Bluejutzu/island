//! Which song comes next. Windows doesn't say. Spotify does, once someone connects it.
//! Otherwise it's a guess, and only made when an album plays in its order.

use serde_json::Value;

use crate::music::lyrics::encoded;
use crate::music::song::Song;
use crate::music::stats::{Source, key, list, text, who};

/// The island's own app at Spotify. That's no secret, but until Spotify allows it for
/// everyone only its owner and a few people they add get an answer.
pub const CLIENT: &str = "64cb2815c2f842c5a0f9901d51b733a1";
/// Where Spotify sends the browser back to, which it wants to know beforehand.
pub const PORT: u16 = 8898;
pub const BACK: &str = "http://127.0.0.1:8898/island";
/// Where people make an app of their own there.
pub const DASHBOARD: &str = "https://developer.spotify.com/dashboard";
/// Where what's signed in is exchanged, and what's next.
pub const TOKENS: &str = "https://accounts.spotify.com/api/token";
pub const QUEUE: &str = "https://api.spotify.com/v1/me/player/queue";
/// Whether songs are liked, and someone's playlists.
const SAVED: &str = "https://api.spotify.com/v1/me/library";
pub const PLAYLISTS: &str = "https://api.spotify.com/v1/me/playlists";
pub const ME: &str = "https://api.spotify.com/v1/me";
const SCOPE: &str = "user-read-playback-state";
/// Only asked for with the like button.
const LIKES: &str = "user-library-read user-library-modify playlist-read-private \
                     playlist-modify-public playlist-modify-private";
/// As many as Spotify lists at once.
pub const LISTED: usize = 50;
/// A cover needs no more than this.
const SIDE: u64 = 300;

/// Where on an album a song is, as its player says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub album: String,
    pub track: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    /// Where its cover is. Empty if it's that of the song before.
    pub picture: String,
}

/// What Spotify says it plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub title: String,
    artists: Vec<String>,
    /// What it's called there, if it's a song that can be liked.
    pub uri: Option<String>,
}

impl Now {
    /// Whether it's this song, and not another one with the same title.
    pub fn is(&self, song: &Song) -> bool {
        let by = song.artist.to_lowercase();
        let fits = |a: &String| !a.is_empty() && by.contains(&a.to_lowercase());
        same(&self.title, &song.title) && self.artists.iter().any(fits)
    }
}

/// The heart in the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Heart {
    /// Nothing that could be liked plays.
    #[default]
    Gone,
    /// Spotify hasn't said yet.
    Asks,
    Off,
    On,
}

/// One that songs can be added to.
#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
}

/// Watches whether songs come in the order of their album.
#[derive(Debug, Default)]
pub struct Order {
    last: Option<Spot>,
    runs: bool,
}

impl Order {
    /// Another song started.
    pub fn hear(&mut self, spot: &Spot) {
        let follows = |l: &Spot| l.album == spot.album && l.track + 1 == spot.track;
        self.runs = !spot.album.is_empty() && self.last.as_ref().is_some_and(follows);
        self.last = Some(spot.clone());
    }

    /// Whether the next one can be guessed from the album.
    pub fn goes_on(&self, song: &Song) -> bool {
        self.runs && song.shuffle != Some(true)
    }
}

/// The song after this one on its album.
pub fn after(song: &Song, get: &mut dyn FnMut(Source, &str) -> Option<Vec<u8>>) -> Option<Track> {
    const DEEZER: &str = "https://api.deezer.com";
    let mut json = |address: String| -> Option<Value> {
        serde_json::from_slice(&get(Source::Deezer, &address)?).ok()
    };
    let (album, by) = (key(&song.spot.album), who(&song.artist));
    if album.is_empty() || by.is_empty() {
        return None;
    }
    let first = song.artist.split([',', ';', '&']).next().unwrap_or_default().trim();
    let words = format!("artist:\"{first}\" album:\"{}\"", song.spot.album);
    let found = json(format!("{DEEZER}/search/album?q={}&limit=10", encoded(&words)))?;
    let fits = |v: &&Value| {
        let (name, title) = (who(&text(&v["artist"]["name"])), key(&text(&v["title"])));
        let same = title.starts_with(&album) || album.starts_with(&title);
        same && !title.is_empty() && !name.is_empty() && by.contains(&name)
    };
    // the same edition first, but any of them has to know this song right where it is
    let mut albums: Vec<_> = list(&found).iter().filter(fits).collect();
    albums.sort_by_key(|v| key(&text(&v["title"])) != album);
    let title = key(&song.title);
    albums.into_iter().take(3).find_map(|a| {
        let songs = json(format!("{DEEZER}/album/{}/tracks?limit=200", a["id"].as_u64()?))?;
        let songs = list(&songs);
        let number = |v: &Value| v["track_position"].as_u64() == Some(song.spot.track as u64);
        let is = |v: &Value| key(&text(&v["title"])) == title;
        let here = songs.iter().position(|v| is(v) && number(v))?;
        let next = songs.get(here + 1)?;
        let (title, artist) = (text(&next["title"]), text(&next["artist"]["name"]));
        Some(Track { title, artist, picture: String::new() })
    })
}

/// What Spotify plays right now, and what after that.
pub fn queue(answer: &[u8]) -> Option<(Now, Option<Track>)> {
    let v: Value = serde_json::from_slice(answer).ok()?;
    let plays = v.get("currently_playing")?;
    let artists = plays["artists"].as_array().map_or(&[][..], |a| a);
    let now = Now {
        title: text(plays.get("name")?),
        artists: artists.iter().map(|a| text(&a["name"])).collect(),
        // not an episode, or a file of someone's own
        uri: Some(text(&plays["uri"])).filter(|u| u.starts_with("spotify:track:")),
    };
    let next = v["queue"].as_array().and_then(|q| q.first()).map(|t| {
        // an episode has no artists, but a show
        let names = t["artists"].as_array().map_or(&[][..], |a| a);
        let artist = match names {
            [] => text(&t["show"]["name"]),
            all => all.iter().map(|a| text(&a["name"])).collect::<Vec<_>>().join(", "),
        };
        let images = [&t["album"]["images"], &t["images"]];
        let images = images.into_iter().find_map(|i| i.as_array().filter(|a| !a.is_empty()));
        // the widest come first
        let large = |i: &&Value| i["width"].as_u64().is_none_or(|w| w >= SIDE);
        let picture = images.and_then(|a| a.iter().rev().find(large).or(a.first()));
        let picture = picture.map(|i| text(&i["url"])).unwrap_or_default();
        Track { title: text(&t["name"]), artist, picture }
    });
    Some((now, next.filter(|t| !t.title.is_empty())))
}

/// Where to ask whether a song is liked, and where to change that.
pub fn asks_liked(uri: &str) -> String {
    format!("{SAVED}/contains?uris={}", encoded(uri))
}

pub fn likes(uri: &str) -> String {
    format!("{SAVED}?uris={}", encoded(uri))
}

pub fn liked(answer: &[u8]) -> Option<bool> {
    serde_json::from_slice::<Vec<bool>>(answer).ok()?.first().copied()
}

/// Who is signed in.
pub fn me(answer: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(answer).ok()?;
    Some(text(&v["id"])).filter(|id| !id.is_empty())
}

/// The playlists on a page that are `mine` or made together, and whether there are more.
/// Nobody else's can be changed.
pub fn playlists(answer: &[u8], mine: &str) -> Option<(Vec<Playlist>, bool)> {
    let v: Value = serde_json::from_slice(answer).ok()?;
    let all = v["items"].as_array()?;
    let can = |p: &&Value| {
        p["owner"]["id"].as_str() == Some(mine) || p["collaborative"].as_bool() == Some(true)
    };
    let read = |p: &Value| Playlist { id: text(&p["id"]), name: text(&p["name"]) };
    // the id becomes part of an address
    let fine = |p: &Playlist| {
        let id = &p.id;
        !p.name.is_empty() && !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    Some((all.iter().filter(can).map(read).filter(fine).collect(), !v["next"].is_null()))
}

/// Where songs are added to a playlist, and what's sent there.
pub fn adds(list: &Playlist, uri: &str) -> (String, String) {
    let address = format!("https://api.spotify.com/v1/playlists/{}/items", list.id);
    (address, serde_json::json!({ "uris": [uri] }).to_string())
}

/// Those with all of the typed words in their name.
pub fn named<'a>(all: &'a [Playlist], typed: &str) -> impl Iterator<Item = &'a Playlist> {
    let typed = typed.to_lowercase();
    all.iter().filter(move |p| {
        let name = p.name.to_lowercase();
        typed.split_whitespace().all(|w| name.contains(w))
    })
}

/// Whether that's Spotify, by what Windows calls an app.
pub fn is_spotify(app: &str) -> bool {
    app.to_lowercase().contains("spotify")
}

/// Whether these are two names for the same song.
pub fn same(a: &str, b: &str) -> bool {
    a.trim() == b.trim() || !key(a).is_empty() && key(a) == key(b)
}

/// Why Spotify doesn't answer someone who's signed in, as far as it says so. `ours` is
/// the island's own app.
pub fn refused(page: &[u8], ours: bool) -> &'static str {
    let said = String::from_utf8_lossy(page).to_lowercase();
    match ours {
        true if said.contains("registered") => {
            "Spotify only lets a few people in so far. Use your own app below"
        }
        true if said.contains("premium") => "Spotify says that this needs Premium",
        true => "Spotify turned the island down. An app of your own may work",
        false => "Spotify only answers with Premium, and whom you added to your app",
    }
}

/// Whether Spotify doesn't take the key or the code any more, and not only right now.
pub fn is_refused(said: u32, page: &[u8]) -> bool {
    let v: Value = serde_json::from_slice(page).unwrap_or_default();
    said == 401 || said == 400 && v["error"] == "invalid_grant"
}

/// Whether that's how the number of someone's app at Spotify looks.
pub fn is_client(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// As web addresses like it.
pub fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let n = part.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - part.len()));
        for i in 0..=part.len() {
            out.push(SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// Where someone tells Spotify that the island may look. `challenge` is the hash of a
/// secret only the island knows, and `state` comes back with the answer. With `likes` it
/// may also like songs and add them to playlists.
pub fn asks(client: &str, challenge: &str, state: &str, likes: bool) -> String {
    let scope = if likes { format!("{SCOPE} {LIKES}") } else { SCOPE.into() };
    let (back, scope) = (encoded(BACK), encoded(&scope));
    format!(
        "https://accounts.spotify.com/authorize?client_id={client}&response_type=code\
         &redirect_uri={back}&state={state}&scope={scope}\
         &code_challenge_method=S256&code_challenge={challenge}"
    )
}

/// What the browser brought back in the first line of what it asks: a code, or `Err` if
/// someone said no. `None` if it's about something else.
pub fn brought(request: &str, state: &str) -> Option<Result<String, ()>> {
    // Microsoft only comes back without a path
    let path = ["GET /island?", "GET /?"].iter().find_map(|p| request.strip_prefix(p));
    let path = path?.split_whitespace().next()?;
    let part = |name: &str| {
        path.split('&').find_map(|p| p.split_once('=').filter(|(n, _)| *n == name)).map(|p| p.1)
    };
    if part("state") != Some(state) {
        return None;
    }
    let fine = |c: &str| {
        !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_/.!*$".contains(&b))
    };
    // those of Google and Microsoft have more in them than letters
    let signs = [("%2F", "/"), ("%21", "!"), ("%2A", "*"), ("%24", "$")];
    let plain = |c: &str| signs.iter().fold(c.to_owned(), |c, (from, to)| c.replace(from, to));
    Some(part("code").map(plain).filter(|c| fine(c)).ok_or(()))
}

/// What's sent for a code, and for more time later on.
pub fn with_code(client: &str, code: &str, secret: &str) -> String {
    let back = encoded(BACK);
    format!(
        "grant_type=authorization_code&code={code}&redirect_uri={back}\
         &client_id={client}&code_verifier={secret}"
    )
}

pub fn with_token(client: &str, refresh: &str) -> String {
    format!("grant_type=refresh_token&refresh_token={}&client_id={client}", encoded(refresh))
}

/// What opens Spotify for an hour, and what gets the next one of those.
#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    pub access: String,
    pub refresh: Option<String>,
    pub seconds: u64,
    /// Whether they're good for liking songs, if Spotify says so.
    pub likes: Option<bool>,
}

pub fn keys(answer: &[u8]) -> Option<Keys> {
    let v: Value = serde_json::from_slice(answer).ok()?;
    let access = v["access_token"].as_str().filter(|a| !a.is_empty())?.to_owned();
    let refresh = v["refresh_token"].as_str().map(str::to_owned);
    let likes = v["scope"].as_str().map(|s| {
        let may: Vec<_> = s.split_whitespace().collect();
        LIKES.split_whitespace().all(|l| may.contains(&l))
    });
    Some(Keys { access, refresh, seconds: v["expires_in"].as_u64().unwrap_or(3600), likes })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(album: &str, track: u32) -> Spot {
        Spot { album: album.into(), track }
    }

    fn song(title: &str, track: u32) -> Song {
        let spot = spot("Harbour (Deluxe)", track);
        Song { title: title.into(), artist: "Low, High".into(), spot, ..Song::nothing() }
    }

    #[test]
    fn guesses_only_when_an_album_plays_in_order() {
        let mut o = Order::default();
        let s = song("Two", 2);
        for (album, track, goes_on) in [
            ("A", 1, false),
            ("A", 2, true),
            ("A", 3, true),
            ("A", 7, false),
            ("B", 8, false),
            ("B", 9, true),
            ("", 0, false),
            ("", 1, false),
        ] {
            o.hear(&spot(album, track));
            assert_eq!(o.goes_on(&s), goes_on, "{album} {track}");
        }
        o.hear(&spot("A", 1));
        o.hear(&spot("A", 2));
        assert!(!o.goes_on(&Song { shuffle: Some(true), ..s.clone() }));
        assert!(o.goes_on(&Song { shuffle: Some(false), ..s }));
    }

    #[test]
    fn finds_the_next_one_on_the_album() {
        let mut asked = Vec::new();
        let mut get = |_: Source, a: &str| {
            asked.push(a.to_owned());
            let page = if a.contains("/search/album") {
                r#"{"data":[{"id":1,"title":"Other","artist":{"name":"Low"}},
                    {"id":2,"title":"Harbour","artist":{"name":"Someone"}},
                    {"id":3,"title":"Harbour","artist":{"name":"Low"}}]}"#
            } else {
                assert!(a.contains("/album/3/"), "{a}");
                r#"{"data":[{"title":"One","track_position":1,"artist":{"name":"Low"}},
                    {"title":"Two (feat. High)","track_position":2,"artist":{"name":"Low"}},
                    {"title":"Three","track_position":3,"artist":{"name":"Low"}}]}"#
            };
            Some(page.as_bytes().to_vec())
        };
        let three = Track { title: "Three".into(), artist: "Low".into(), picture: "".into() };
        assert_eq!(after(&song("Two", 2), &mut get), Some(three));
        // the last one, another edition, and nobody to ask
        assert_eq!(after(&song("Three", 3), &mut get), None);
        assert_eq!(after(&song("Two", 1), &mut get), None);
        assert_eq!(after(&song("Two", 2), &mut |_, _| None), None);
        assert!(asked[0].contains("artist%3A%22Low%22"), "{}", asked[0]);
    }

    #[test]
    fn reads_the_queue_of_spotify() {
        let answer = r#"{"currently_playing":{"name":"One"},"queue":[
            {"name":"Two","artists":[{"name":"Low"},{"name":"High"}],"album":{"images":[
            {"url":"https://i/640","width":640},{"url":"https://i/300","width":300},
            {"url":"https://i/64","width":64}]}},{"name":"Three"}]}"#;
        let (now, next) = queue(answer.as_bytes()).unwrap();
        let picture = "https://i/300".into();
        assert_eq!((now.title.as_str(), now.uri), ("One", None));
        assert_eq!(next, Some(Track { title: "Two".into(), artist: "Low, High".into(), picture }));
        let episode = r#"{"currently_playing":{"name":"One"},"queue":[
            {"name":"Talk","images":[{"url":"https://i/x","width":null}],"show":{"name":"Us"}}]}"#;
        let next = queue(episode.as_bytes()).unwrap().1.unwrap();
        assert_eq!((next.artist.as_str(), next.picture.as_str()), ("Us", "https://i/x"));
        assert_eq!(queue(br#"{"currently_playing":{"name":"A"},"queue":[]}"#).unwrap().1, None);
        assert_eq!(queue(br#"{"currently_playing":null,"queue":[]}"#), None);
        assert_eq!(queue(b"no"), None);
        assert!(same("Two (feat. High)", "Two") && !same("Two", "Three") && !same("!", "?"));
    }

    #[test]
    fn signs_in_without_a_secret_of_spotify() {
        // from the example in RFC 7636
        let hash = [
            19, 211, 30, 150, 26, 26, 216, 236, 47, 22, 177, 12, 76, 152, 46, 8, 118, 168, 120,
            173, 109, 241, 68, 86, 110, 225, 137, 74, 203, 112, 249, 195,
        ];
        assert_eq!(base64(&hash), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(
            (base64(b"a"), base64(b"ab"), base64(b"")),
            ("YQ".into(), "YWI".into(), "".into())
        );
        let id = "0123456789abcdef0123456789abcdef";
        assert!(is_client(id) && !is_client(&id[1..]) && !is_client(&id.replace('a', "&")));
        let to = asks(id, "hash", "word", false);
        assert!(!to.contains("library") && !to.contains("playlist"), "{to}");
        let to = asks(id, "hash", "word", true);
        assert!(to.contains("user-library-modify") && to.contains("playlist-modify-private"));
        assert!(to.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8898%2Fisland&"), "{to}");
        assert!(BACK.contains(&PORT.to_string()) && is_client(CLIENT));
        // it only blames the list of people if that's what Spotify says
        let list = b"User not registered in the Developer Dashboard";
        assert!(refused(list, true).contains("a few people"));
        assert!(refused(b"Premium required", true).contains("needs Premium"));
        assert!(refused(b"", true).contains("turned the island down"));
        assert_eq!(refused(list, false), refused(b"", false));
        assert!(with_code(id, "c", "s").ends_with("&code_verifier=s"));
        assert!(with_token(id, "a/b").contains("refresh_token=a%2Fb&"));
    }

    #[test]
    fn only_believes_the_browser_it_sent() {
        let line = |q: &str| format!("GET /island?{q} HTTP/1.1\r\nHost: 127.0.0.1");
        assert_eq!(brought(&line("code=a-1_b&state=word"), "word"), Some(Ok("a-1_b".into())));
        assert_eq!(brought(&line("state=word&code=4%2F0A"), "word"), Some(Ok("4/0A".into())));
        let other = "GET /?code=M.C5_a%21b*c%24%24&state=word HTTP/1.1";
        assert_eq!(brought(other, "word"), Some(Ok("M.C5_a!b*c$$".into())));
        assert_eq!(brought(&line("error=access_denied&state=word"), "word"), Some(Err(())));
        assert_eq!(brought(&line("code=a%26b&state=word"), "word"), Some(Err(())));
        assert_eq!(brought(&line("code=ab&state=other"), "word"), None);
        assert_eq!(brought(&line("code=ab"), "word"), None);
        assert_eq!(brought("GET /favicon.ico HTTP/1.1", "word"), None);
        assert_eq!(brought("POST /island?code=ab&state=word HTTP/1.1", "word"), None);
    }

    #[test]
    fn keeps_the_old_key_if_there_is_no_new_one() {
        let k = keys(br#"{"access_token":"a","expires_in":3600,"refresh_token":"r"}"#).unwrap();
        assert_eq!((k.access.as_str(), k.refresh.as_deref(), k.seconds), ("a", Some("r"), 3600));
        assert_eq!(keys(br#"{"access_token":"a"}"#).unwrap().refresh, None);
        let gone = br#"{"error":"invalid_grant"}"#;
        assert_eq!(keys(gone), None);
        assert!(is_refused(400, gone) && is_refused(401, b""));
        // anything else isn't about the key
        assert!(!is_refused(400, br#"{"error":"invalid_request"}"#) && !is_refused(403, gone));
        assert!(!is_refused(400, b"<html>") && !is_refused(200, b"") && !is_refused(503, gone));
        // a key from before songs could be liked
        let likes = |scope: &str| {
            let said = format!(r#"{{"access_token":"a","scope":"{scope}"}}"#);
            keys(said.as_bytes()).unwrap().likes
        };
        assert_eq!((k.likes, likes(SCOPE)), (None, Some(false)));
        assert_eq!(likes(&format!("{LIKES} {SCOPE}")), Some(true));
    }

    #[test]
    fn likes_only_the_song_that_plays() {
        let plays = |uri: &str| {
            let said = format!(
                r#"{{"currently_playing":{{"name":"Two","uri":"{uri}","artists":[{{"name":"High"}}]}},
                "queue":[]}}"#
            );
            queue(said.as_bytes()).unwrap().0
        };
        let now = plays("spotify:track:4uLU6h");
        assert!(now.is(&song("Two", 2)) && !now.is(&song("Three", 3)));
        // the same title by someone else
        assert!(!now.is(&Song { artist: "Oda".into(), ..song("Two", 2) }));
        assert_eq!(now.uri.as_deref(), Some("spotify:track:4uLU6h"));
        assert_eq!(plays("spotify:local:High:::214").uri, None);
        assert_eq!(plays("spotify:episode:4uLU6h").uri, None);
        assert!(likes("spotify:track:4uLU6h").ends_with("/library?uris=spotify%3Atrack%3A4uLU6h"));
        assert_eq!(
            (liked(b"[true]"), liked(b"[false]"), liked(b"[]")),
            (Some(true), Some(false), None)
        );
        assert!(is_spotify("Spotify.exe") && !is_spotify("vlc.exe"));
    }

    #[test]
    fn lists_only_playlists_that_can_be_changed() {
        let page = r#"{"next":"https://more","items":[
            {"id":"a1","name":"Harbour","owner":{"id":"me"},"collaborative":false},
            {"id":"b2","name":"Of someone else","owner":{"id":"oda"},"collaborative":false},
            {"id":"c3","name":"Late at night","owner":{"id":"oda"},"collaborative":true},
            {"id":"../d","name":"Odd","owner":{"id":"me"}},
            {"id":"e5","name":"","owner":{"id":"me"}}]}"#;
        let (all, more) = playlists(page.as_bytes(), "me").unwrap();
        assert_eq!(all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a1", "c3"]);
        assert!(more && !playlists(br#"{"next":null,"items":[]}"#, "me").unwrap().1);
        assert_eq!(playlists(b"no", "me"), None);
        let found = |typed| named(&all, typed).map(|p| p.id.as_str()).collect::<Vec<_>>();
        assert_eq!(
            (found(""), found("NIGHT la"), found("x")),
            (vec!["a1", "c3"], vec!["c3"], vec![])
        );
        let (address, body) = adds(&all[0], "spotify:track:4uLU6h");
        assert!(address.ends_with("/playlists/a1/items"));
        assert_eq!(body, r#"{"uris":["spotify:track:4uLU6h"]}"#);
        assert_eq!((me(br#"{"id":"me"}"#), me(b"{}")), (Some("me".into()), None));
    }
}
