//! What your browser shows once you're back from signing in somewhere: how that went. If
//! it worked, it goes on to islandapp.dev, which says what you can do now.

use crate::lang::{Speech, say};
use crate::marks::Mark;
use crate::song::Colour;

const SITE: &str = "islandapp.dev";
/// Seconds until it goes there, so there's time to read it and to stay.
const STAYS: &str = "10";

/// What was connected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum App {
    /// And whether it may like songs there.
    Spotify(bool),
    Google,
    Home,
    Microsoft,
}

impl App {
    fn name(self) -> &'static str {
        match self {
            Self::Spotify(_) => "Spotify",
            Self::Google => "Google Calendar",
            Self::Home => "Home Assistant",
            Self::Microsoft => "Microsoft",
        }
    }

    fn mark(self) -> Option<Mark> {
        Mark::named(match self {
            Self::Spotify(_) => "spotify",
            Self::Google => "googlecalendar",
            Self::Home => "homeassistant",
            Self::Microsoft => "microsoft",
        })
    }

    /// The colours behind it, the same as on the site.
    fn colours(self) -> [&'static str; 3] {
        match self {
            Self::Spotify(_) => ["#1ed760", "#0fae6c", "#0b6b58"],
            Self::Google => ["#4285f4", "#34a853", "#2b5fd9"],
            Self::Home => ["#18bcf2", "#1380c4", "#1d4f91"],
            Self::Microsoft => ["#0f8ce0", "#2564cf", "#17408f"],
        }
    }

    /// Its page there. What's behind the # stays in the browser.
    fn page(self, tint: Colour) -> String {
        let [r, g, b] = bytes(tint);
        let (name, more) = match self {
            Self::Spotify(true) => ("spotify", "&likes"),
            Self::Spotify(false) => ("spotify", ""),
            Self::Google => ("google-calendar", ""),
            Self::Home => ("home-assistant", ""),
            Self::Microsoft => ("microsoft", ""),
        };
        format!("https://{SITE}/auth/{name}#tint={r:02x}{g:02x}{b:02x}{more}")
    }
}

fn bytes(c: Colour) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn fill(how: &str, title: &str, tint: Colour, flow: &[&str], rest: &str) -> String {
    let [r, g, b] = bytes(tint);
    let flow: String = flow.iter().map(|c| format!("<i style=\"background: {c}\"></i>")).collect();
    include_str!("welcome.html")
        .replace("[lang]", &Speech::now().code()[..2])
        .replace("[how]", how)
        .replace("[title]", title)
        .replace("[tint]", &format!("{r} {g} {b}"))
        .replace("[flow]", &flow)
        .replace("[rest]", rest)
        .replace("[stays]", STAYS)
}

/// It's connected, and the browser goes on by itself unless someone wants to stay.
pub fn connected(app: App, tint: Colour) -> String {
    let title = format!("{} is connected", app.name());
    let to = format!("Taking you to {SITE}");
    let link = format!("<a href=\"{}\">{SITE}</a>", app.page(tint));
    let rest = format!(
        "<h1><span class=\"name\">{}{}</span> <span class=\"now\"><svg viewBox=\"0 0 44 44\" \
         aria-hidden=\"true\"><circle class=\"ring\" cx=\"22\" cy=\"22\" r=\"20\" pathLength=\"1\"/>\
         <path class=\"tick\" d=\"M14 23l6 6 11-13\" pathLength=\"1\"/></svg>{}</span></h1>\n\
         <p class=\"on\">{}</p><p class=\"done\" hidden>{}</p><button>{}</button>\n\
         <script>\n\
         const q = (s) => document.querySelector(s);\n\
         // the code from signing in has no place in the history\n\
         history.replaceState(null, '', '/island');\n\
         const go = setTimeout(() => location.replace(q('a').href), [stays]000);\n\
         q('button').onclick = () => {{\n\
         clearTimeout(go);\n\
         q('.ring').style.animation = 'none';\n\
         q('.on').hidden = q('button').hidden = true;\n\
         q('.done').hidden = false;\n\
         }};\n\
         </script>",
        app.mark().map(|m| m.svg()).unwrap_or_default(),
        say(app.name()),
        say("is now connected"),
        say(&to).replace(SITE, &link),
        say("You can close this page."),
        say("Stay here"),
    );
    fill("yes", &say(&title), tint, &app.colours(), &rest)
}

/// It isn't, and why.
pub fn refused(why: &str) -> String {
    let (title, close) = (say("Nothing was connected"), say("You can close this page."));
    let rest = format!("<h1>{title}</h1><p>{}. {close}</p>", say(why));
    fill("no", &title, [0.69; 3], &["#3a3a3f", "#2a2a2e", "#333338"], &rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_on_to_the_page_of_what_was_connected() {
        let tint = [1.0, 0.769, 0.604];
        for (app, name, to) in [
            (App::Spotify(true), "Spotify", "spotify#tint=ffc49a&likes\""),
            (App::Spotify(false), "Spotify", "spotify#tint=ffc49a\""),
            (App::Google, "Google Calendar", "google-calendar#tint=ffc49a\""),
        ] {
            let page = connected(app, tint);
            assert!(page.contains(&format!("<title>{name} is connected</title>")));
            assert!(
                page.contains(&format!("</svg>{name}</span>")) && page.contains("is now connected")
            );
            assert!(page.contains(&format!("href=\"https://islandapp.dev/auth/{to}")), "{page}");
            assert!(page.contains("rgb(255 196 154)") && page.contains("location.replace"));
            // the ring closes as it goes on
            assert!(page.contains("draw 10s linear") && page.contains("href), 10000)"));
        }
    }

    #[test]
    fn stays_if_it_did_not_work() {
        let page = refused("Google turned that down");
        assert!(page.contains("<p>Google turned that down. You can"));
        assert!(!page.contains(SITE) && !page.contains("<script>"));
        for gap in ["[lang]", "[how]", "[title]", "[tint]", "[flow]", "[rest]", "[stays]"] {
            assert!(!page.contains(gap), "{gap}");
        }
    }
}
