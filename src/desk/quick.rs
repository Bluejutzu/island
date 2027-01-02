//! What the quick bar finds among your things and the settings, the likeliest first.

use crate::connect::feeds::Feed;
use crate::desk::clips::{Clips, What};
use crate::desk::notes::Notes;
use crate::desk::snippets::{Snippet, Snippets};
use crate::setup::keys::Deed;
use crate::setup::panel::{self, Section, Toggle};

/// This many of each kind are listed, and of all of them.
const DEEDS: usize = 3;
const OTHERS: usize = 2;
const MOST: usize = 6;
/// Further into a long text nobody remembers a word.
const LOOKS: usize = 400;

/// What was typed, in small letters and word by word.
pub struct Sought(Vec<String>);

impl Sought {
    /// `None` if that's too little to look for.
    pub fn new(text: &str) -> Option<Self> {
        let all: Vec<_> = words(text).map(str::to_lowercase).collect();
        (all.iter().map(|w| w.chars().count()).sum::<usize>() >= 3).then_some(Self(all))
    }

    /// Where the first of the words is, if all of them start one in there.
    pub fn at(&self, text: &str) -> Option<usize> {
        let mut first = None;
        let mut missing: Vec<_> = self.0.iter().enumerate().collect();
        for (at, word) in words(text).take(LOOKS).enumerate() {
            let word = word.to_lowercase();
            missing.retain(|(i, w)| {
                let has = word.starts_with(*w);
                if has && *i == 0 {
                    first = Some(at);
                }
                !has
            });
            if missing.is_empty() {
                return first;
            }
        }
        None
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Match {
    Deed(Deed),
    /// A switch in the settings, and what it's called.
    Switch(Toggle, &'static str),
    /// What's on that page of the settings.
    Setting(Section, &'static str),
    /// Where it's connected.
    App(Feed),
    Snippet(Snippet),
    Note(String),
    Copied(String),
}

impl Match {
    /// These have a name that someone asks for. Others only happen to have the same words,
    /// so Enter still makes a note.
    pub fn is_named(&self) -> bool {
        !matches!(self, Self::Note(_) | Self::Copied(_))
    }
}

/// Where else to look than at what the island can do.
pub struct Yours<'a> {
    pub snippets: &'a Snippets,
    pub notes: &'a Notes,
    pub clips: &'a Clips,
}

pub fn find(text: &str, yours: Option<Yours>) -> Vec<Match> {
    let deeds: Vec<_> = Deed::find(text).into_iter().take(DEEDS).collect();
    let mut all: Vec<_> = deeds.iter().copied().map(Match::Deed).collect();
    let (Some(sought), Some(yours)) = (Sought::new(text), yours) else { return all };
    let first = |mut found: Vec<(usize, Match)>| {
        found.sort_by_key(|(at, _)| *at);
        found.into_iter().map(|(_, t)| t).take(OTHERS)
    };
    let settings = panel::by_name(|name: &str| sought.at(name));
    let new = |(_, t): &(usize, Match)| match t {
        Match::Switch(_, name) | Match::Setting(_, name) => deeds.iter().all(|d| d.name() != *name),
        _ => true,
    };
    let snippets = yours.snippets.all().iter();
    let snippets = snippets.filter_map(|s| Some((sought.at(&s.name)?, Match::Snippet(s.clone()))));
    let notes = yours.notes.open().filter(|l| !l.text.is_empty());
    let notes = notes.filter_map(|l| Some((sought.at(&l.text)?, Match::Note(l.text.clone()))));
    let clips = yours.clips.all().iter().filter_map(|c| match &c.what {
        What::Text(t) => Some((sought.at(t)?, Match::Copied(t.clone()))),
        What::Picture(..) => None,
    });
    all.extend(first(snippets.collect()));
    all.extend(first(settings.into_iter().filter(new).collect()));
    // one of each before there are two of one
    let (notes, clips): (Vec<_>, Vec<_>) =
        (first(notes.collect()).collect(), first(clips.collect()).collect());
    for i in 0..OTHERS {
        all.extend([&notes, &clips].into_iter().filter_map(|l| l.get(i).cloned()));
    }
    all.truncate(MOST);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_words_by_how_they_start() {
        let at = |text: &str, sought: &str| Sought::new(sought)?.at(text);
        assert_eq!(at("Water the plants", "pla"), Some(2));
        assert_eq!(at("Water the plants", "plants WATER"), Some(2));
        assert_eq!(at("Water the plants", "ants"), None);
        assert_eq!(at("Water the plants", "water them"), None);
        assert_eq!(at("anything", "a"), None);
    }

    #[test]
    fn finds_a_bit_of_everything() {
        let snippets = Snippets::parse("mail sam@example.com\n");
        let mut notes = Notes::default();
        notes.add("Mail the parcel");
        notes.add("Ask for the mail of Sam");
        notes.add("Buy milk");
        let mut clips = Clips::default();
        for text in ["Mail from Nora", "something else"] {
            clips.add(What::Text(text.into()));
        }
        let yours = || Some(Yours { snippets: &snippets, notes: &notes, clips: &clips });
        let found = find("mail", yours());
        let mail = Snippet { name: "mail".into(), text: "sam@example.com".into() };
        assert_eq!(found[0], Match::Snippet(mail));
        let own: Vec<_> = found.iter().filter(|t| !t.is_named()).collect();
        let note = |t: &str| Match::Note(t.into());
        assert_eq!(own[0], &note("Mail the parcel"));
        assert_eq!(own[1], &Match::Copied("Mail from Nora".into()));
        assert!(found.len() <= MOST && !found.contains(&note("Buy milk")));
        // what nobody wants to be looked through isn't
        assert_eq!(find("mail", None), []);
        assert_eq!(find("", yours()), []);
    }

    #[test]
    fn finds_settings_by_their_names() {
        let (snippets, notes, clips) = Default::default();
        let yours = || Some(Yours { snippets: &snippets, notes: &notes, clips: &clips });
        let notebook = Match::Switch(Toggle::Notebook, "Quick notes");
        assert!(find("quick not", yours()).contains(&notebook));
        let pages = find("shortcuts", yours());
        assert!(pages.contains(&Match::Setting(Section::Keys, "Shortcuts")), "{pages:?}");
        assert!(find("home assistant", yours()).contains(&Match::App(Feed::Home)));
        // not everything that only sounds a bit like one
        for text in ["buy milk", "call the dentist", "play with the dog"] {
            assert_eq!(find(text, yours()), [], "{text}");
        }
    }

    /// What the quick bar suggests to type is understood by it.
    #[test]
    fn what_the_bar_suggests_works() {
        const WORDS: &str = "12*8, 5 km in miles, time in Tokyo, tea 5 min, call Sam at 6";
        let [sum, unit, time, timer, reminder] =
            WORDS.split(", ").collect::<Vec<_>>().try_into().expect("five of them");
        assert_eq!(crate::desk::sums::answer(sum, false).unwrap().value, "96");
        assert!(crate::desk::sums::answer(unit, false).unwrap().shown.starts_with("3.10"));
        let town =
            crate::day::zones::asks(time).and_then(|t| crate::day::weather::search(t, 1).pop());
        assert_eq!(town.expect(time).zone, "Tokyo Standard Time");
        assert!(crate::day::timer::Timer::is_meant(timer));
        assert!(crate::day::remind::read(reminder, 1_800_000_000).is_some());
    }
}
