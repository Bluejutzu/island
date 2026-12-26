//! One thing on GitHub looked at more closely: the commits of a branch, what changed in
//! one of them or in a pull request, and who someone is. That's as far as it goes.

use serde_json::Value;

use crate::diff::{Fate, File};
use crate::github::{Person, link, picture, when, word};

/// So many commits of a branch are asked for, and files of a pull request.
const COMMITS: usize = 30;
const FILES: usize = 100;
/// GitHub gives no more files of a commit at once.
const COMMIT_FILES: usize = 300;
/// Letters of a title, as some have a whole book in their first line.
const TITLE: usize = 200;
/// So many lines are made ready before anyone looks at them.
const READY: usize = 12_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The last commits of a branch, and those of a pull request.
    Branch {
        repo: String,
        name: String,
    },
    Commits {
        repo: String,
        number: u64,
    },
    Commit {
        repo: String,
        id: String,
    },
    Pull {
        repo: String,
        number: u64,
    },
    Person(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub id: String,
    pub words: String,
    pub address: String,
    pub by: Person,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub title: String,
    pub by: Person,
    pub at: i64,
    pub lines: (u64, u64),
    /// Of a pull request.
    pub commits: usize,
    /// What someone wrote about it comes first, if they did.
    pub files: Vec<File>,
    /// There are files GitHub didn't send along.
    pub more: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    pub about: String,
    pub by: Person,
    pub repos: u64,
    pub followers: u64,
    /// The year they signed up.
    pub since: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Commits(Vec<Commit>),
    Change(Change),
    Person(Profile),
}

/// Safe in an address, whatever is in there.
pub fn safe(text: &str) -> String {
    let one = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
            (b as char).to_string()
        }
        _ => format!("%{b:02X}"),
    };
    text.bytes().map(one).collect()
}

impl Goal {
    /// The repository it's in. Someone isn't in any.
    pub fn repo(&self) -> Option<&str> {
        match self {
            Self::Branch { repo, .. }
            | Self::Commits { repo, .. }
            | Self::Commit { repo, .. }
            | Self::Pull { repo, .. } => Some(repo),
            Self::Person(_) => None,
        }
    }

    /// It never changes, so it's enough to ask once.
    pub fn stays(&self) -> bool {
        matches!(self, Self::Commit { .. })
    }

    /// What to ask api.github.com for.
    pub fn asks(&self) -> Vec<String> {
        match self {
            Self::Branch { repo, name } => {
                vec![format!("repos/{repo}/commits?per_page={COMMITS}&sha={}", safe(name))]
            }
            // the last ones may be on another page, but these are what it began with
            Self::Commits { repo, number } => {
                vec![format!("repos/{repo}/pulls/{number}/commits?per_page={FILES}")]
            }
            Self::Commit { repo, id } => vec![format!("repos/{repo}/commits/{}", safe(id))],
            Self::Pull { repo, number } => vec![
                format!("repos/{repo}/pulls/{number}"),
                format!("repos/{repo}/pulls/{number}/files?per_page={FILES}"),
            ],
            Self::Person(name) => vec![format!("users/{}", safe(name))],
        }
    }

    /// Reads the pages that came back, in the same order.
    pub fn read(&self, pages: &[Vec<u8>]) -> Option<Found> {
        let page = |i: usize| serde_json::from_slice::<Value>(pages.get(i)?).ok();
        let first = page(0)?;
        Some(match self {
            Self::Branch { .. } => Found::Commits(first.as_array()?.iter().map(commit).collect()),
            Self::Commits { .. } => {
                // the newest first, as everywhere else
                Found::Commits(first.as_array()?.iter().rev().map(commit).collect())
            }
            Self::Commit { .. } => {
                let c = commit(&first);
                let files = list(&first["files"]);
                let more = files.len() >= COMMIT_FILES;
                let n = |name| first["stats"][name].as_u64().unwrap_or(0);
                let lines = (n("additions"), n("deletions"));
                let words = word(&first["commit"], "message");
                let about = words.split_once('\n').map_or("", |(_, rest)| rest);
                let files = with_words("Message", about, files);
                let title = c.words;
                Found::Change(Change { title, by: c.by, at: c.at, lines, commits: 0, files, more })
            }
            Self::Pull { .. } => {
                let files = list(&page(1)?);
                let n = |name: &str| first[name].as_u64();
                Found::Change(Change {
                    // without it that's something else
                    title: title(first["title"].as_str()?),
                    by: person(&first["user"]),
                    at: when(&first["updated_at"]),
                    lines: (n("additions").unwrap_or(0), n("deletions").unwrap_or(0)),
                    commits: n("commits").unwrap_or(0) as usize,
                    more: n("changed_files").is_some_and(|all| all as usize > files.len()),
                    files: with_words("Description", &word(&first, "body"), files),
                })
            }
            Self::Person(_) => {
                let by = person(&first);
                if by.name.is_empty() {
                    return None;
                }
                let name = Some(word(&first, "name")).filter(|n| !n.trim().is_empty());
                Found::Person(Profile {
                    name: name.unwrap_or_else(|| by.name.clone()),
                    about: word(&first, "bio").split_whitespace().collect::<Vec<_>>().join(" "),
                    repos: first["public_repos"].as_u64().unwrap_or(0),
                    followers: first["followers"].as_u64().unwrap_or(0),
                    since: word(&first, "created_at").chars().take(4).collect(),
                    by,
                })
            }
        })
    }
}

impl Found {
    /// About how many bytes of memory it takes.
    pub fn weight(&self) -> usize {
        match self {
            Self::Change(c) => {
                // letters and colours take more room than the text they're from
                let of = |f: &File| f.patch.len() * if f.ready.get().is_some() { 11 } else { 1 };
                c.files.iter().map(|f| of(f) + f.name.len() + 200).sum()
            }
            Self::Commits(all) => all.len() * 1000,
            Self::Person(_) => 1000,
        }
    }
    /// Takes files apart before anyone opens them, until there are enough or
    /// something else is to be done.
    pub fn prepare(&self, goes_on: impl Fn() -> bool) {
        let Self::Change(c) = self else { return };
        let mut lines = 0;
        for f in &c.files {
            if lines >= READY || !goes_on() {
                return;
            }
            lines += f.ready.get_or_init(|| f.open()).len();
        }
    }

    /// Where the pictures of everyone in there are.
    pub fn pictures(&self) -> Vec<&str> {
        let people: Vec<&Person> = match self {
            Self::Commits(all) => all.iter().map(|c| &c.by).collect(),
            Self::Change(c) => vec![&c.by],
            Self::Person(p) => vec![&p.by],
        };
        let mut all: Vec<&str> = Vec::new();
        for p in people {
            if !p.picture.is_empty() && !all.contains(&p.picture.as_str()) {
                all.push(&p.picture);
            }
        }
        all
    }
}

fn title(words: &str) -> String {
    words.chars().take(TITLE).collect()
}

fn person(v: &Value) -> Person {
    let (name, at) = (word(v, "login"), picture(&word(v, "avatar_url")));
    let bot = v["type"] == "Bot" || name.ends_with("[bot]");
    // no larger than it's drawn
    let picture = if at.contains('?') { format!("{at}&s=96") } else { at };
    Person { name, picture, bot }
}

fn commit(v: &Value) -> Commit {
    let c = &v["commit"];
    let mut by = person(&v["author"]);
    if by.name.is_empty() {
        // someone without an account
        by.name = word(&c["author"], "name");
    }
    Commit {
        id: word(v, "sha"),
        words: title(c["message"].as_str().and_then(|m| m.lines().next()).unwrap_or_default()),
        address: link(v, "html_url"),
        by,
        at: when(&c["committer"]["date"]),
    }
}

fn list(v: &Value) -> Vec<File> {
    v.as_array().into_iter().flatten().map(file).collect()
}

fn file(v: &Value) -> File {
    let name = word(v, "filename");
    let n = |name: &str| v[name].as_u64().unwrap_or(0);
    let lines = (n("additions"), n("deletions"));
    let fate = match v["status"].as_str() {
        Some("added" | "copied") => Fate::Added,
        Some("removed") => Fate::Removed,
        Some("renamed") => Fate::Renamed,
        _ => Fate::Changed,
    };
    File {
        patch: word(v, "patch"),
        empty: match (fate, lines) {
            (_, l) if l != (0, 0) => "Too long for here, but it’s on GitHub",
            (Fate::Renamed, _) => "Only its name or place changed",
            _ => "There are no lines to show",
        },
        name,
        fate,
        lines,
        words: false,
        ready: Default::default(),
    }
}

fn with_words(name: &str, about: &str, files: Vec<File>) -> Vec<File> {
    let about = Some(about).filter(|a| !a.trim().is_empty()).map(|a| File::about(name, a));
    about.into_iter().chain(files).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(goal: &Goal, pages: &[Value]) -> Option<Found> {
        goal.read(&pages.iter().map(|p| p.to_string().into_bytes()).collect::<Vec<_>>())
    }

    fn a_commit() -> Value {
        json!({ "sha": "abc", "html_url": "https://github.com/sea/harbour/commit/abc",
                "commit": { "message": "Tide\n\nIt comes and goes.\nTwice.",
                            "author": { "name": "Ann" },
                            "committer": { "date": "1970-01-01T00:01:00Z" } },
                "author": { "login": "ann", "type": "User",
                            "avatar_url": "https://avatars.githubusercontent.com/u/1?v=4" } })
    }

    #[test]
    fn asks_only_for_what_it_should() {
        let repo = || "sea/harbour".to_owned();
        let of = |g: Goal| g.asks().join(" ");
        assert_eq!(
            of(Goal::Branch { repo: repo(), name: "a/b&c=#?".into() }),
            "repos/sea/harbour/commits?per_page=30&sha=a%2Fb%26c%3D%23%3F"
        );
        assert_eq!(of(Goal::Person("../x".into())), "users/..%2Fx");
        assert_eq!(Goal::Pull { repo: repo(), number: 3 }.asks().len(), 2);
        // whoever it is, there's no way on from there
        assert_eq!(Goal::Person("ann".into()).repo(), None);
    }

    #[test]
    fn reads_a_commit() {
        let mut page = a_commit();
        page["stats"] = json!({ "additions": 2, "deletions": 1 });
        page["files"] = json!([
            { "filename": "a.rs", "status": "modified", "additions": 1, "deletions": 1,
              "patch": "@@ -1 +1 @@\n-a\n+b" },
            { "filename": "b.png", "status": "added", "additions": 0, "deletions": 0 },
            { "filename": "c.lock", "status": "modified", "additions": 9000, "deletions": 0 },
        ]);
        let goal = Goal::Commit { repo: "sea/harbour".into(), id: "abc".into() };
        let Some(Found::Change(c)) = read(&goal, &[page]) else { panic!() };
        assert_eq!((c.title.as_str(), c.lines, c.at, c.more), ("Tide", (2, 1), 60, false));
        assert_eq!(c.by.picture, "https://avatars.githubusercontent.com/u/1?v=4&s=96");
        let names: Vec<_> = c.files.iter().map(|f| (f.name.as_str(), f.open().len())).collect();
        assert_eq!(names, [("Message", 2), ("a.rs", 2), ("b.png", 0), ("c.lock", 0)]);
        assert!(c.files[0].words && c.files[2].empty != c.files[3].empty);
    }

    #[test]
    fn reads_a_pull_request_and_its_commits() {
        let goal = Goal::Pull { repo: "sea/harbour".into(), number: 3 };
        let page = json!({ "title": "Buoys", "body": null, "commits": 4, "changed_files": 200,
                           "additions": 5, "deletions": 0, "user": { "login": "ann" },
                           "updated_at": "1970-01-01T00:00:09Z" });
        let files = json!([{ "filename": "a", "status": "renamed" }]);
        let Some(Found::Change(c)) = read(&goal, &[page, files]) else { panic!() };
        assert_eq!((c.commits, c.more, c.files.len(), c.at), (4, true, 1, 9));
        assert_eq!(c.files[0].fate, Fate::Renamed);
        // GitHub said no
        let no = json!({ "message": "Not Found" });
        assert_eq!(read(&goal, &[no.clone(), no.clone()]), None);
        let goal = Goal::Commits { repo: "sea/harbour".into(), number: 3 };
        assert_eq!(read(&goal, &[no]), None);
        let mut last = a_commit();
        (last["sha"], last["author"]) = ("def".into(), Value::Null);
        let found = read(&goal, &[json!([a_commit(), last])]).unwrap();
        let Found::Commits(all) = &found else { panic!() };
        assert_eq!((all[0].id.as_str(), all[0].by.name.as_str()), ("def", "Ann"));
        assert_eq!((all[1].by.name.as_str(), found.pictures().len()), ("ann", 1));
    }

    #[test]
    fn makes_only_so_much_ready() {
        let patch = "+one\n".repeat(3000);
        let file = |i: usize| File { name: i.to_string(), patch: patch.clone(), ..File::default() };
        let change =
            || Found::Change(Change { files: (0..50).map(file).collect(), ..Change::default() });
        let ready = |f: &Found| {
            let Found::Change(c) = f else { panic!() };
            c.files.iter().filter(|f| f.ready.get().is_some()).count()
        };
        let (found, light) = (change(), change().weight());
        found.prepare(|| true);
        assert_eq!(ready(&found), READY / 3000);
        assert!(found.weight() > light);
        let found = change();
        found.prepare(|| false);
        assert_eq!(ready(&found), 0);
    }

    #[test]
    fn reads_who_someone_is() {
        let goal = Goal::Person("ann".into());
        let page = json!({ "login": "ann", "name": null, "bio": "Boats.\r\n Mostly.",
                           "public_repos": 7, "followers": 3, "created_at": "2019-04-01T00:00:00Z",
                           "avatar_url": "https://evil.example/a.png" });
        let Some(Found::Person(p)) = read(&goal, &[page]) else { panic!() };
        assert_eq!((p.name.as_str(), p.about.as_str()), ("ann", "Boats. Mostly."));
        assert_eq!((p.repos, p.followers, p.since.as_str()), (7, 3, "2019"));
        assert_eq!(p.by.picture, "");
        assert_eq!(read(&goal, &[json!({ "message": "Not Found" })]), None);
    }
}
