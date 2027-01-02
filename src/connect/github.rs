//! Repositories on GitHub: what's asked about them, what came back, what's new since
//! the last time, and what someone wants to hear of.

use std::fmt::Write;

use serde_json::Value;

use crate::connect::change::Goal;
use crate::day::calendar::days;

/// The most repositories to look after.
pub const MOST: usize = 12;
/// So many pull requests and branches of each are asked for.
const PULLS: usize = 15;
const BRANCHES: usize = 12;
/// Seconds between two looks, and while checks of yours run.
const EVERY: u64 = 60;
const SOON: u64 = 15;

/// What can happen in a repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Pulls,
    Reviews,
    Checks,
    Pushes,
    Releases,
    Issues,
    Stars,
}

impl Matter {
    pub const ALL: [Self; 7] = [
        Self::Pulls,
        Self::Reviews,
        Self::Checks,
        Self::Pushes,
        Self::Releases,
        Self::Issues,
        Self::Stars,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pulls => "Pull requests",
            Self::Reviews => "Reviews",
            Self::Checks => "Checks",
            Self::Pushes => "Pushes",
            Self::Releases => "Releases",
            Self::Issues => "Issues",
            Self::Stars => "Stars",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Pulls => "Opened, merged or closed",
            Self::Reviews => "Someone wants yours, or gave you theirs",
            Self::Checks => "On your pull requests and the main branch",
            Self::Pushes => "On every branch, or only on some",
            Self::Releases => "Once a new version is out",
            Self::Issues => "When someone opens one",
            Self::Stars => "When there are more",
        }
    }
}

/// How someone hears of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tell {
    /// A few words on the island, and it's on the page.
    Note,
    /// Only on the page.
    Page,
    Off,
}

impl Tell {
    pub const ALL: [Self; 3] = [Self::Note, Self::Page, Self::Off];
    pub const NAMES: &[&str] = &["Tell me", "Only on its page", "Off"];
    /// Of each `Matter`, unless someone wants it differently.
    pub const USUAL: [Self; 7] =
        [Self::Note, Self::Note, Self::Note, Self::Page, Self::Note, Self::Page, Self::Off];

    fn word(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Page => "page",
            Self::Off => "off",
        }
    }

    /// Seven words, and whatever is in `all` where one is missing.
    pub fn read(words: &str, mut all: [Self; 7]) -> [Self; 7] {
        for (to, word) in all.iter_mut().zip(words.split_whitespace()) {
            *to = Self::ALL.into_iter().find(|t| t.word() == word).unwrap_or(*to);
        }
        all
    }

    pub fn write(all: &[Self; 7]) -> String {
        all.map(Self::word).join(" ")
    }
}

/// A repository someone chose, and what they want to hear of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    /// Such as `owner/name`.
    pub name: String,
    pub tells: [Tell; 7],
    /// Pushes count only on these. All of them, if there are none.
    pub branches: Vec<String>,
}

impl Watch {
    pub fn new(name: &str) -> Option<Self> {
        Some(Self { name: repository(name)?, tells: Tell::USUAL, branches: Vec::new() })
    }

    /// All of them on one line of the settings file. No branch has a space in its name.
    pub fn list(line: &str) -> Vec<Self> {
        let mut all: Vec<Self> = Vec::new();
        for new in line.split(" ; ").filter_map(Self::parse) {
            if all.len() < MOST && !all.iter().any(|w| w.name.eq_ignore_ascii_case(&new.name)) {
                all.push(new);
            }
        }
        all
    }

    pub fn write_all(all: &[Self]) -> String {
        let all: Vec<_> = all.iter().map(Self::write).collect();
        if all.is_empty() { "none".into() } else { all.join(" ; ") }
    }

    pub fn tell(&self, m: Matter) -> Tell {
        self.tells[m as usize]
    }

    pub fn set(&mut self, m: Matter, to: Tell) {
        self.tells[m as usize] = to;
    }

    pub fn hears(&self, branch: &str) -> bool {
        self.branches.is_empty() || self.branches.iter().any(|b| b == branch)
    }

    /// Hears of a branch, or not any more. `all` are those there are.
    pub fn flip(&mut self, branch: &str, all: &[String]) {
        if self.branches.is_empty() {
            self.branches = all.iter().filter(|b| *b != branch).cloned().collect();
            // the only one there is stays
            return;
        }
        match self.branches.iter().position(|b| b == branch) {
            Some(i) => _ = self.branches.remove(i),
            None => self.branches.push(branch.into()),
        }
        if all.iter().all(|b| self.branches.contains(b)) {
            self.branches.clear();
        }
    }

    /// As it's in the settings file: the name, seven words, and the branches.
    pub fn write(&self) -> String {
        let mut line = format!("{} {}", self.name, Tell::write(&self.tells));
        self.branches.iter().for_each(|b| _ = write!(line, " {b}"));
        line
    }

    pub fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let mut new = Self::new(words.next()?)?;
        let rest: Vec<_> = words.collect();
        let (tells, branches) = rest.split_at(rest.len().min(new.tells.len()));
        new.tells = Tell::read(&tells.join(" "), new.tells);
        new.branches = branches.iter().map(|b| b.to_string()).collect();
        Some(new)
    }
}

/// `owner/name` out of what someone typed or copied, such as a link.
pub fn repository(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix("git@github.com:").unwrap_or(text);
    let text = text.trim_start_matches("https://").trim_start_matches("http://");
    let text = text.trim_start_matches("www.").trim_start_matches("github.com/");
    let mut parts = text.split(['/', '?', '#']);
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    // these go into a question as they are, so nothing else may be in there
    let fine = |s: &str, more: &[char]| {
        let good = |c: char| c.is_ascii_alphanumeric() || more.contains(&c);
        (1..=100).contains(&s.len()) && s.chars().all(good)
    };
    let good = fine(owner, &['-', '_']) && fine(name, &['-', '_', '.']) && !name.starts_with("..");
    good.then(|| format!("{owner}/{name}"))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub picture: String,
    pub bot: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Run {
    /// There are none.
    #[default]
    None,
    Busy,
    Passed,
    Failed,
}

/// The checks of a commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Checks {
    pub run: Run,
    pub done: usize,
    pub failed: usize,
    pub all: usize,
}

impl Checks {
    pub fn part(self) -> f32 {
        if self.all == 0 { 0.0 } else { self.done as f32 / self.all as f32 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verdict {
    #[default]
    None,
    Wanted,
    Approved,
    Changes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    #[default]
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub address: String,
    pub by: Person,
    pub stand: Stand,
    pub draft: bool,
    pub branch: String,
    pub checks: Checks,
    pub verdict: Verdict,
    /// Nothing is in the way of merging it.
    pub clean: bool,
    /// It can't be merged as it is.
    pub clashes: bool,
    pub mine: bool,
    pub wants_me: bool,
    /// Whoever gave a review.
    pub people: Vec<Person>,
    pub lines: (u64, u64),
    pub at: i64,
}

impl Pull {
    /// All that's left is to merge it.
    pub fn ready(&self) -> bool {
        let checked = matches!(self.checks.run, Run::Passed | Run::None);
        let open = self.stand == Stand::Open && !self.draft;
        open && self.clean && checked && !matches!(self.verdict, Verdict::Wanted | Verdict::Changes)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    /// Its last commit.
    pub commit: String,
    pub words: String,
    pub address: String,
    pub by: Person,
    pub checks: Checks,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub address: String,
    pub by: Person,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    pub address: String,
    pub icon: String,
    /// Whoever it's connected with may change something there.
    pub writes: bool,
    pub main: String,
    pub stars: u64,
    /// How many pull requests and issues are open.
    pub open: (u64, u64),
    pub pulls: Vec<Pull>,
    pub branches: Vec<Branch>,
    pub issues: Vec<Issue>,
    /// The latest version: its name, its page and when it came.
    pub release: Option<(String, String, i64)>,
}

impl Repo {
    /// Its name without whose it is.
    pub fn short(&self) -> &str {
        self.name.split_once('/').map_or(&self.name, |(_, n)| n)
    }
}

/// Everything that came back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub me: Person,
    /// Those that were asked for, without any that can't be seen.
    pub repos: Vec<Repo>,
    /// Names of others that could be chosen, the busiest first.
    pub others: Vec<String>,
    /// How many questions are left this hour.
    pub left: u64,
}

impl Answer {
    /// Where all the pictures are, those of the repositories first.
    pub fn pictures(&self) -> Vec<&str> {
        let icons = self.repos.iter().map(|r| r.icon.as_str());
        let people = self.repos.iter().flat_map(|r| {
            let pulls = r.pulls.iter().flat_map(|p| p.people.iter().chain([&p.by]));
            pulls.chain(r.branches.iter().map(|b| &b.by)).chain(r.issues.iter().map(|i| &i.by))
        });
        let mut all: Vec<&str> = Vec::new();
        for at in icons.chain(people.map(|p| p.picture.as_str())) {
            if !at.is_empty() && !all.contains(&at) {
                all.push(at);
            }
        }
        all
    }
}

/// What someone types on GitHub's page to let the island in, and what it keeps to itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Door {
    pub code: String,
    secret: String,
    /// Seconds between two tries, and until it's too late.
    pub every: u64,
    pub lasts: u64,
}

impl Door {
    pub fn read(page: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(page).ok()?;
        let (code, secret) = (word(&v, "user_code"), word(&v, "device_code"));
        let fine = |c: char| c.is_ascii_alphanumeric() || c == '-';
        let good = !code.is_empty() && code.chars().all(fine) && is_key(&secret);
        let every = v["interval"].as_u64().unwrap_or(5).max(1);
        let lasts = v["expires_in"].as_u64().unwrap_or(900);
        good.then_some(Self { code, secret, every, lasts })
    }

    /// Asks whether someone typed it.
    pub fn form(&self, client: &str) -> String {
        let kind = "urn:ietf:params:oauth:grant-type:device_code";
        format!("client_id={client}&device_code={}&grant_type={kind}", self.secret)
    }
}

/// What GitHub knows someone by. The one from the browser lasts for hours, and comes with
/// something to get the next one with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: String,
    next: Option<String>,
    /// When it's over, in seconds since 1970.
    until: i64,
}

impl Key {
    /// One that lasts, as that of the command line.
    pub fn lasting(key: &str) -> Option<Self> {
        is_key(key).then(|| Self { key: key.into(), next: None, until: 0 })
    }

    fn read(v: &Value, now: i64) -> Option<Self> {
        let next = Some(word(v, "refresh_token")).filter(|n| is_key(n));
        let until = now + v["expires_in"].as_i64().unwrap_or(0);
        Self::lasting(&word(v, "access_token")).map(|k| Self { next, until, ..k })
    }

    /// As it's in the file, and out of there again.
    pub fn kept(&self) -> String {
        match &self.next {
            Some(n) => format!("{} {n} {}", self.key, self.until),
            None => self.key.clone(),
        }
    }

    pub fn open(kept: &str) -> Option<Self> {
        let mut words = kept.split(' ');
        let key = Self::lasting(words.next()?)?;
        let Some(next) = words.next() else { return Some(key) };
        let until = words.next()?.parse().ok()?;
        is_key(next).then(|| Self { next: Some(next.into()), until, ..key })
    }

    /// Asks for the next one, once this one is nearly over.
    pub fn renews(&self, client: &str, now: i64) -> Option<String> {
        let next = self.next.as_ref().filter(|_| now > self.until - 5 * 60)?;
        Some(format!("client_id={client}&grant_type=refresh_token&refresh_token={next}"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Key(Key),
    Waits,
    /// It asks too often.
    Slower,
    No,
}

pub fn opened(page: &[u8], now: i64) -> Opened {
    let v: Value = serde_json::from_slice(page).unwrap_or_default();
    if let Some(key) = Key::read(&v, now) {
        return Opened::Key(key);
    }
    match v["error"].as_str() {
        Some("access_denied" | "expired_token") => Opened::No,
        // these are about the next key
        Some("bad_refresh_token" | "incorrect_client_credentials") => Opened::No,
        Some("slow_down") => Opened::Slower,
        _ => Opened::Waits,
    }
}

/// Nothing else can go along with it to GitHub.
pub fn is_key(text: &str) -> bool {
    let fine = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    text.len() >= 20 && text.chars().all(fine)
}

/// The question about all of these.
pub fn question(names: &[&str]) -> String {
    let who = "login avatarUrl(size: 96) __typename";
    let checks = "statusCheckRollup { state contexts(first: 1) { \
                  checkRunCountsByState { state count } statusContextCountsByState { state count } } }";
    let mut all = format!(
        "query {{ rateLimit {{ remaining }} viewer {{ {who} repositories(first: 40, \
         orderBy: {{field: PUSHED_AT, direction: DESC}}, \
         affiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], \
         ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]) \
         {{ nodes {{ nameWithOwner }} }} }}"
    );
    for (i, name) in names.iter().filter_map(|n| repository(n)).enumerate() {
        let (owner, name) = name.split_once('/').unwrap_or_default();
        let _ = write!(
            all,
            " r{i}: repository(owner: \"{owner}\", name: \"{name}\") {{ nameWithOwner url \
             viewerPermission stargazerCount owner {{ avatarUrl(size: 96) }} defaultBranchRef {{ name }} \
             latestRelease {{ tagName url publishedAt }} \
             issues(first: 5, states: OPEN, orderBy: {{field: CREATED_AT, direction: DESC}}) \
             {{ totalCount nodes {{ number title url createdAt author {{ {who} }} }} }} \
             open: pullRequests(states: OPEN) {{ totalCount }} \
             refs(refPrefix: \"refs/heads/\", first: {BRANCHES}, \
             orderBy: {{field: TAG_COMMIT_DATE, direction: DESC}}) {{ nodes {{ name target {{ \
             ... on Commit {{ oid messageHeadline committedDate url \
             author {{ name user {{ {who} }} }} {checks} }} }} }} }} \
             pullRequests(first: {PULLS}, orderBy: {{field: UPDATED_AT, direction: DESC}}) \
             {{ nodes {{ number title url state isDraft headRefName updatedAt additions deletions \
             reviewDecision mergeable mergeStateStatus author {{ {who} }} \
             reviewRequests(first: 10) {{ nodes {{ requestedReviewer {{ \
             ... on User {{ login }} }} }} }} \
             latestReviews(first: 5) {{ nodes {{ author {{ {who} }} }} }} \
             commits(last: 1) {{ nodes {{ commit {{ {checks} }} }} }} }} }} }}"
        );
    }
    all + " }"
}

pub(crate) fn word(v: &Value, name: &str) -> String {
    v[name].as_str().unwrap_or_default().to_owned()
}

pub(crate) fn nodes(v: &Value) -> impl Iterator<Item = &Value> {
    v["nodes"].as_array().into_iter().flatten().filter(|n| !n.is_null())
}

/// Seconds since 1970 out of `2026-12-26T09:29:44Z`.
pub(crate) fn when(v: &Value) -> i64 {
    let text = v.as_str().unwrap_or_default();
    let n = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let all = || {
        let day = days(n(0..4)?, n(5..7)?, n(8..10)?);
        Some(day * 86_400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
    };
    all().unwrap_or(0)
}

pub(crate) fn person(v: &Value) -> Person {
    let name = word(v, "login");
    let bot = v["__typename"] == "Bot" || name.ends_with("[bot]");
    Person { bot, picture: picture(&word(v, "avatarUrl")), name }
}

/// Pictures come only from GitHub itself.
pub(crate) fn picture(address: &str) -> String {
    let host = address.strip_prefix("https://").and_then(|a| a.split('/').next());
    let theirs = host.is_some_and(|h| h.ends_with(".githubusercontent.com"));
    if theirs { address.to_owned() } else { String::new() }
}

/// Links lead only to GitHub.
pub(crate) fn link(v: &Value, name: &str) -> String {
    let at = word(v, name);
    if at.starts_with("https://github.com/") { at } else { String::new() }
}

pub(crate) fn checks(v: &Value) -> Checks {
    let all = &v["statusCheckRollup"];
    let mut c = Checks::default();
    for list in ["checkRunCountsByState", "statusContextCountsByState"] {
        for one in all["contexts"][list].as_array().into_iter().flatten() {
            let n = one["count"].as_u64().unwrap_or(0) as usize;
            c.all += n;
            match one["state"].as_str().unwrap_or_default() {
                "IN_PROGRESS" | "PENDING" | "QUEUED" | "WAITING" | "EXPECTED" | "REQUESTED" => {}
                "FAILURE" | "ERROR" | "TIMED_OUT" | "STARTUP_FAILURE" | "ACTION_REQUIRED" => {
                    (c.done, c.failed) = (c.done + n, c.failed + n);
                }
                _ => c.done += n,
            }
        }
    }
    c.run = match all["state"].as_str() {
        None => Run::None,
        // one failed already, but the others still run
        _ if c.done < c.all => Run::Busy,
        Some("SUCCESS") => Run::Passed,
        Some("FAILURE" | "ERROR") => Run::Failed,
        _ => Run::Busy,
    };
    c
}

/// How it stands, and whether it's only a draft.
pub(crate) fn stand(v: &Value) -> (Stand, bool) {
    let stand = match v["state"].as_str() {
        Some("MERGED") => Stand::Merged,
        Some("CLOSED") => Stand::Closed,
        _ => Stand::Open,
    };
    (stand, v["isDraft"] == true)
}

pub(crate) fn verdict(v: &Value) -> Verdict {
    match v["reviewDecision"].as_str() {
        Some("APPROVED") => Verdict::Approved,
        Some("CHANGES_REQUESTED") => Verdict::Changes,
        Some("REVIEW_REQUIRED") => Verdict::Wanted,
        _ => Verdict::None,
    }
}

fn pull(v: &Value, me: &str) -> Pull {
    let by = person(&v["author"]);
    let (stand, draft) = stand(v);
    let asked = |r: &Value| r["requestedReviewer"]["login"] == me;
    Pull {
        number: v["number"].as_u64().unwrap_or(0),
        title: word(v, "title"),
        address: link(v, "url"),
        stand,
        draft,
        branch: word(v, "headRefName"),
        checks: nodes(&v["commits"]).next().map(|c| checks(&c["commit"])).unwrap_or_default(),
        verdict: verdict(v),
        clean: v["mergeStateStatus"] == "CLEAN",
        clashes: v["mergeable"] == "CONFLICTING",
        mine: !me.is_empty() && by.name == me,
        wants_me: nodes(&v["reviewRequests"]).any(asked),
        people: nodes(&v["latestReviews"]).map(|r| person(&r["author"])).collect(),
        lines: (v["additions"].as_u64().unwrap_or(0), v["deletions"].as_u64().unwrap_or(0)),
        at: when(&v["updatedAt"]),
        by,
    }
}

fn branch(v: &Value) -> Branch {
    let c = &v["target"];
    let mut by = person(&c["author"]["user"]);
    if by.name.is_empty() {
        // someone without an account
        by.name = word(&c["author"], "name");
    }
    Branch {
        name: word(v, "name"),
        commit: word(c, "oid"),
        words: word(c, "messageHeadline"),
        address: link(c, "url"),
        by,
        checks: checks(c),
        at: when(&c["committedDate"]),
    }
}

fn repo(v: &Value, me: &str) -> Repo {
    let issue = |v: &Value| Issue {
        number: v["number"].as_u64().unwrap_or(0),
        title: word(v, "title"),
        address: link(v, "url"),
        by: person(&v["author"]),
        at: when(&v["createdAt"]),
    };
    let r = &v["latestRelease"];
    Repo {
        name: word(v, "nameWithOwner"),
        address: link(v, "url"),
        icon: picture(&word(&v["owner"], "avatarUrl")),
        writes: ["WRITE", "MAINTAIN", "ADMIN"].iter().any(|p| v["viewerPermission"] == *p),
        main: word(&v["defaultBranchRef"], "name"),
        stars: v["stargazerCount"].as_u64().unwrap_or(0),
        open: (
            v["open"]["totalCount"].as_u64().unwrap_or(0),
            v["issues"]["totalCount"].as_u64().unwrap_or(0),
        ),
        pulls: nodes(&v["pullRequests"]).map(|p| pull(p, me)).collect(),
        branches: nodes(&v["refs"]).map(branch).collect(),
        issues: nodes(&v["issues"]).map(issue).collect(),
        release: r["tagName"]
            .is_string()
            .then(|| (word(r, "tagName"), link(r, "url"), when(&r["publishedAt"]))),
    }
}

/// Reads what came back. Some repositories may be missing in there.
pub fn answer(page: &[u8]) -> Option<Answer> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let data = v["data"].as_object()?;
    let me = person(data.get("viewer")?);
    let repos = data.iter().filter(|(k, v)| k.starts_with('r') && v["nameWithOwner"].is_string());
    let repos = repos.map(|(_, v)| repo(v, &me.name)).collect();
    let others = nodes(&data["viewer"]["repositories"]).map(|r| word(r, "nameWithOwner"));
    let left = v["data"]["rateLimit"]["remaining"].as_u64().unwrap_or(0);
    Some(Answer { repos, others: others.collect(), left, me })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Plain,
    Good,
    Bad,
}

/// Something that happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub matter: Matter,
    pub repo: String,
    pub words: String,
    /// The title of what it's about, if that's not the repository itself.
    pub about: String,
    pub address: String,
    pub by: Person,
    pub mood: Mood,
    pub at: i64,
}

/// Whose news someone wants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Whose {
    /// Also what they did themselves.
    pub mine: bool,
    pub bots: bool,
}

/// What happened in one of them between two looks, the most important first.
pub fn news(old: &Repo, new: &Repo, watch: &Watch, me: &str, whose: Whose) -> Vec<Event> {
    let mut all: Vec<(u8, Event)> = Vec::new();
    let quiet = |p: &Person| p.name == me && !whose.mine || p.bot && !whose.bots;
    let mut add =
        |rank: u8, matter, words: String, about: &str, address: &str, by: &Person, mood, at| {
            if watch.tell(matter) != Tell::Off {
                let (repo, by) = (new.name.clone(), by.clone());
                let (about, address) = (about.to_owned(), address.to_owned());
                all.push((rank, Event { matter, repo, words, about, address, by, mood, at }));
            }
        };
    let last = old.pulls.iter().map(|p| p.number).max().unwrap_or(0);
    for p in &new.pulls {
        let was = old.pulls.iter().find(|o| o.number == p.number);
        let (title, at, by) = (p.title.as_str(), p.address.as_str(), &p.by);
        let Some(was) = was else {
            // others may only have come up again
            if p.number > last && p.stand == Stand::Open {
                if p.wants_me {
                    let words = format!("{} wants your review", by.name);
                    add(0, Matter::Reviews, words, title, at, by, Mood::Plain, p.at);
                } else if !quiet(by) {
                    let words = format!("{} opened a pull request", by.name);
                    add(5, Matter::Pulls, words, title, at, by, Mood::Plain, p.at);
                }
            }
            continue;
        };
        if p.stand != was.stand && p.stand != Stand::Open && !quiet(by) {
            let (words, mood) = match p.stand {
                Stand::Merged => ("Merged", Mood::Good),
                _ => ("Closed", Mood::Plain),
            };
            add(3, Matter::Pulls, words.into(), title, at, by, mood, p.at);
        }
        if p.stand != Stand::Open {
            continue;
        }
        if p.wants_me && !was.wants_me {
            let words = format!("{} wants your review", by.name);
            add(0, Matter::Reviews, words, title, at, by, Mood::Plain, p.at);
        }
        if !p.mine {
            continue;
        }
        let ready = p.ready() && !was.ready();
        if p.checks.run == Run::Failed && was.checks.run != Run::Failed {
            add(1, Matter::Checks, "Checks failed".into(), title, at, by, Mood::Bad, p.at);
        } else if ready {
            add(2, Matter::Checks, "Ready to merge".into(), title, at, by, Mood::Good, p.at);
        } else if p.checks.run == Run::Passed && was.checks.run == Run::Busy {
            add(4, Matter::Checks, "Checks passed".into(), title, at, by, Mood::Good, p.at);
        }
        let who = p.people.iter().find(|w| !was.people.contains(w)).or(p.people.first());
        let name = who.map_or("Someone", |w| &w.name);
        match p.verdict {
            v if v == was.verdict => {}
            Verdict::Changes => {
                let words = format!("{name} wants changes");
                add(1, Matter::Reviews, words, title, at, who.unwrap_or(by), Mood::Bad, p.at);
            }
            Verdict::Approved => {
                let words = format!("{name} approved it");
                add(2, Matter::Reviews, words, title, at, who.unwrap_or(by), Mood::Good, p.at);
            }
            _ => {}
        }
    }
    let mut pushed: Vec<&Branch> = Vec::new();
    for b in &new.branches {
        let was = old.branches.iter().find(|o| o.name == b.name);
        // one that wasn't there may only be new in the list
        let newer = |o: &&Branch| b.at > o.at;
        let moved = match was {
            Some(o) => o.commit != b.commit,
            None => old.branches.iter().max_by_key(|o| o.at).is_none_or(|o| newer(&o)),
        };
        if moved && watch.hears(&b.name) && !quiet(&b.by) {
            pushed.push(b);
        }
        let done = b.checks.run == Run::Failed && was.is_some_and(|o| o.checks.run != Run::Failed);
        if b.name == new.main && done {
            let words = format!("Checks failed on {}", b.name);
            add(1, Matter::Checks, words, &b.words, &b.address, &b.by, Mood::Bad, b.at);
        }
    }
    // whoever pushes to many at once is one line
    while let Some(b) = pushed.first().copied() {
        let same = pushed.extract_if(.., |o| o.by == b.by).count();
        let words = match same {
            1 => format!("{} pushed to {}", b.by.name, b.name),
            n => format!("{} pushed to {n} branches", b.by.name),
        };
        add(6, Matter::Pushes, words, &b.words, &b.address, &b.by, Mood::Plain, b.at);
    }
    if let Some((tag, at, time)) = &new.release
        && old.release.as_ref().is_none_or(|(o, ..)| o != tag)
    {
        let (words, by) = (format!("{tag} is out"), Person::default());
        let by = Person { picture: new.icon.clone(), ..by };
        add(3, Matter::Releases, words, "", at, &by, Mood::Good, *time);
    }
    let last = old.issues.iter().map(|i| i.number).max().unwrap_or(0);
    for i in new.issues.iter().filter(|i| i.number > last && !quiet(&i.by)) {
        let words = format!("{} opened an issue", i.by.name);
        add(5, Matter::Issues, words, &i.title, &i.address, &i.by, Mood::Plain, i.at);
    }
    if new.stars > old.stars {
        let words =
            if new.stars == 1 { "The first star".into() } else { format!("{} stars", new.stars) };
        let by = Person { picture: new.icon.clone(), ..Person::default() };
        add(7, Matter::Stars, words, "", &new.address, &by, Mood::Good, 0);
    }
    all.sort_by_key(|(rank, _)| *rank);
    all.into_iter().map(|(_, e)| e).collect()
}

/// Why something is on the page, those that need you first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    WantsYou,
    Broken,
    Changes,
    Clashes,
    Ready,
    Runs,
    Mine,
    Open,
    Pushed,
}

impl Why {
    /// You're the one who has to do something.
    pub fn is_yours(self) -> bool {
        self <= Self::Ready
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::WantsYou => "Wants your review",
            Self::Broken => "Checks failed",
            Self::Changes => "Changes wanted",
            Self::Clashes => "Has conflicts",
            Self::Ready => "Ready to merge",
            Self::Runs => "Checks run",
            Self::Mine => "Waits for others",
            Self::Open => "Still open",
            Self::Pushed => "Pushed",
        }
    }
}

/// A line of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub why: Why,
    /// Which of the repositories it's in.
    pub repo: usize,
    pub title: String,
    /// The number of a pull request, or the name of a branch.
    pub mark: String,
    pub address: String,
    /// What to look at more closely.
    pub goal: Goal,
    pub by: Person,
    pub people: Vec<Person>,
    pub checks: Checks,
    pub lines: (u64, u64),
    pub at: i64,
}

/// What's on the page, the most important first and then the latest.
pub fn items(repos: &[Repo], watches: &[Watch], whose: Whose) -> Vec<Item> {
    let mut all = Vec::new();
    for (repo, r) in repos.iter().enumerate() {
        let Some(w) = watches.iter().find(|w| w.name.eq_ignore_ascii_case(&r.name)) else {
            continue;
        };
        let shows = |m| w.tell(m) != Tell::Off;
        for p in r.pulls.iter().filter(|p| p.stand == Stand::Open) {
            let why = match p.checks.run {
                _ if p.wants_me && shows(Matter::Reviews) => Why::WantsYou,
                Run::Failed if p.mine && shows(Matter::Checks) => Why::Broken,
                _ if p.mine && p.verdict == Verdict::Changes => Why::Changes,
                _ if p.mine && p.clashes => Why::Clashes,
                _ if p.mine && p.ready() => Why::Ready,
                Run::Busy if p.mine && shows(Matter::Checks) => Why::Runs,
                _ if !shows(Matter::Pulls) || p.by.bot && !whose.bots => continue,
                _ if p.mine => Why::Mine,
                _ => Why::Open,
            };
            all.push(Item {
                why,
                repo,
                title: p.title.clone(),
                mark: format!("#{}", p.number),
                address: p.address.clone(),
                goal: Goal::Pull { repo: r.name.clone(), number: p.number },
                by: p.by.clone(),
                people: p.people.clone(),
                checks: p.checks,
                lines: p.lines,
                at: p.at,
            });
        }
        let pushes = r.branches.iter().filter(|b| w.hears(&b.name) && (whose.bots || !b.by.bot));
        for b in pushes.filter(|_| shows(Matter::Pushes)).take(4) {
            // that one is there already
            if r.pulls.iter().any(|p| p.stand == Stand::Open && p.branch == b.name) {
                continue;
            }
            let broken = b.name == r.main && b.checks.run == Run::Failed && shows(Matter::Checks);
            all.push(Item {
                why: if broken { Why::Broken } else { Why::Pushed },
                repo,
                title: b.words.clone(),
                mark: b.name.clone(),
                address: b.address.clone(),
                goal: Goal::Commit { repo: r.name.clone(), id: b.commit.clone() },
                by: b.by.clone(),
                people: Vec::new(),
                checks: b.checks,
                lines: (0, 0),
                at: b.at,
            });
        }
    }
    all.sort_by_key(|i| (i.why, -i.at));
    all
}

/// Seconds until the next look. `left` are the questions left this hour.
pub fn rest(repos: &[Repo], left: u64) -> u64 {
    let busy = |r: &Repo| {
        let mine = r.pulls.iter().any(|p| p.mine && p.checks.run == Run::Busy);
        mine || r.branches.iter().any(|b| b.name == r.main && b.checks.run == Run::Busy)
    };
    match left {
        0..100 => 15 * EVERY,
        100..500 => 3 * EVERY,
        _ if repos.iter().any(busy) => SOON,
        _ => EVERY,
    }
}

/// How long ago, in a few letters.
pub fn ago(seconds: i64) -> String {
    match seconds.max(0) {
        0..60 => "now".into(),
        s @ 60..3600 => format!("{} min", s / 60),
        s @ 3600..86_400 => format!("{} h", s / 3600),
        s => format!("{} d", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn who(name: &str) -> Person {
        let picture = "https://avatars.githubusercontent.com/u/1".into();
        Person { name: name.into(), picture, bot: name.ends_with("[bot]") }
    }

    fn a_pull(number: u64, by: &str) -> Pull {
        Pull {
            number,
            title: format!("Pull {number}"),
            by: who(by),
            mine: by == "me",
            ..Pull::default()
        }
    }

    fn a_branch(name: &str, commit: &str, by: &str, at: i64) -> Branch {
        Branch { name: name.into(), commit: commit.into(), by: who(by), at, ..Branch::default() }
    }

    fn a_repo(pulls: Vec<Pull>, branches: Vec<Branch>) -> Repo {
        Repo { name: "sea/harbour".into(), main: "main".into(), pulls, branches, ..Repo::default() }
    }

    fn runs(run: Run) -> Checks {
        Checks { run, done: 1, failed: 0, all: 2 }
    }

    fn words(old: &Repo, new: &Repo, watch: &Watch) -> Vec<String> {
        news(old, new, watch, "me", Whose::default()).into_iter().map(|e| e.words).collect()
    }

    #[test]
    fn finds_the_name_in_a_link() {
        for text in [
            "sea/harbour",
            " https://github.com/sea/harbour/pull/3?x=1 ",
            "git@github.com:sea/harbour.git",
            "github.com/sea/harbour#readme",
        ] {
            assert_eq!(repository(text).as_deref(), Some("sea/harbour"), "{text}");
        }
        for text in ["", "sea", "sea/", "/harbour", "a\"b/c", "sea/har bour", "sea/..", "ö/a"] {
            assert_eq!(repository(text), None, "{text}");
        }
    }

    #[test]
    fn a_choice_is_kept() {
        let mut w = Watch::new("sea/harbour").unwrap();
        w.set(Matter::Stars, Tell::Note);
        let all = ["main", "dev", "x/y"].map(String::from);
        assert!(w.hears("anything"));
        w.flip("dev", &all);
        assert!(!w.hears("dev") && w.hears("main") && w.hears("x/y"));
        assert_eq!(Watch::parse(&w.write()), Some(w.clone()));
        w.flip("dev", &all);
        assert!(w.branches.is_empty());
        // whatever is missing or unknown is as it came
        let half = Watch::parse("sea/harbour off what").unwrap();
        assert_eq!((half.tell(Matter::Pulls), half.tell(Matter::Reviews)), (Tell::Off, Tell::Note));
        assert_eq!(Watch::parse("nothing"), None);
    }

    #[test]
    fn signs_in() {
        let secret = "3584d83530557fdd1f46af8289938c8ef79f9dc5";
        let page = json!({ "device_code": secret, "user_code": "WDJB-MJHT", "interval": 5,
                           "verification_uri": "https://github.com/login/device", "expires_in": 900 });
        let door = Door::read(page.to_string().as_bytes()).unwrap();
        assert_eq!((door.code.as_str(), door.every, door.lasts), ("WDJB-MJHT", 5, 900));
        assert!(door.form("me").contains(&format!("&device_code={secret}&")));
        assert_eq!(Door::read(b"{\"error\":\"not_found\"}"), None);
        assert_eq!(opened(b"{\"error\":\"authorization_pending\"}", 0), Opened::Waits);
        assert_eq!(opened(b"{\"error\":\"access_denied\"}", 0), Opened::No);
        let page = format!("{{\"access_token\":\"{secret}\"}}");
        let lasts = Key::lasting(secret).unwrap();
        assert_eq!(opened(page.as_bytes(), 0), Opened::Key(lasts.clone()));
        assert_eq!((lasts.renews("me", i64::MAX), Key::open(secret)), (None, Some(lasts)));
        assert!(!is_key("short") && !is_key("something\r\nelse: as a header"));
    }

    #[test]
    fn gets_the_next_key_in_time() {
        let (one, two) = ("ghu_0123456789abcdefghij", "ghr_0123456789abcdefghij");
        let page = json!({ "access_token": one, "expires_in": 28800, "refresh_token": two });
        let Opened::Key(key) = opened(page.to_string().as_bytes(), 1000) else { panic!() };
        assert_eq!(Key::open(&key.kept()), Some(key.clone()));
        assert_eq!(key.renews("me", 1000 + 28800 - 600), None);
        let form = key.renews("me", 1000 + 28800 - 60).unwrap();
        assert!(form.ends_with(&format!("grant_type=refresh_token&refresh_token={two}")));
        // no answer is no reason to sign in again, but a key it doesn't take is
        assert_eq!(opened(b"<html>", 0), Opened::Waits);
        assert_eq!(opened(b"{\"error\":\"bad_refresh_token\"}", 0), Opened::No);
        assert_eq!(Key::open(&format!("{one} {two}")), None);
    }

    #[test]
    fn asks_for_what_it_reads() {
        let q = question(&["sea/harbour", "no\"pe/x", "sea/boats"]);
        assert!(q.contains("r0: repository(owner: \"sea\", name: \"harbour\")"));
        assert!(
            q.contains("r1: repository(owner: \"sea\", name: \"boats\")") && !q.contains("no\"pe")
        );
        assert_eq!(q.matches('{').count(), q.matches('}').count());
    }

    /// Prints the question, to try it on GitHub.
    #[test]
    #[ignore]
    fn prints_the_question() {
        println!("ASK {}", question(&["Bluejutzu/island"]));
    }

    #[test]
    fn reads_what_came_back() {
        let by = |n: &str| {
            json!({ "login": n, "__typename": "User",
                    "avatarUrl": "https://avatars.githubusercontent.com/u/1?s=96" })
        };
        let rollup = json!({ "state": "PENDING", "contexts": {
            "checkRunCountsByState": [{ "state": "SUCCESS", "count": 3 },
                                      { "state": "IN_PROGRESS", "count": 1 }],
            "statusContextCountsByState": [{ "state": "FAILURE", "count": 1 }] } });
        let page = json!({ "data": {
            "rateLimit": { "remaining": 4990 },
            "viewer": { "login": "me", "avatarUrl": "https://elsewhere.example/a.png",
                        "repositories": { "nodes": [{ "nameWithOwner": "sea/boats" }] } },
            "r0": null,
            "r1": {
                "nameWithOwner": "sea/harbour", "url": "https://github.com/sea/harbour",
                "stargazerCount": 7, "owner": by("sea"), "defaultBranchRef": { "name": "main" },
                "latestRelease": { "tagName": "v1", "url": "https://evil.example/", "publishedAt": "1970-01-02T00:00:01Z" },
                "issues": { "totalCount": 3, "nodes": [] }, "open": { "totalCount": 1 },
                "refs": { "nodes": [{ "name": "main", "target": { "oid": "abc",
                    "messageHeadline": "Tide", "committedDate": "1970-01-01T01:01:01Z",
                    "url": "https://github.com/sea/harbour/commit/abc",
                    "author": { "name": "Ann", "user": null }, "statusCheckRollup": null } }] },
                "pullRequests": { "nodes": [{ "number": 4, "title": "Buoys", "state": "OPEN",
                    "url": "https://github.com/sea/harbour/pull/4", "isDraft": false,
                    "headRefName": "buoys", "updatedAt": "1970-01-01T00:00:09Z",
                    "additions": 12, "deletions": 3, "reviewDecision": "REVIEW_REQUIRED",
                    "mergeable": "MERGEABLE", "mergeStateStatus": "BLOCKED", "author": by("ann"),
                    "reviewRequests": { "nodes": [{ "requestedReviewer": { "login": "me" } }] },
                    "latestReviews": { "nodes": [{ "author": by("ben") }] },
                    "commits": { "nodes": [{ "commit": { "statusCheckRollup": rollup } }] } }] }
            }
        } });
        let a = answer(page.to_string().as_bytes()).unwrap();
        assert_eq!((a.me.name.as_str(), a.me.picture.as_str(), a.left), ("me", "", 4990));
        assert_eq!(a.others, ["sea/boats"]);
        let [r] = &a.repos[..] else { panic!("{:?}", a.repos) };
        assert_eq!((r.short(), r.stars, r.branches[0].by.name.as_str()), ("harbour", 7, "Ann"));
        assert_eq!(r.open, (1, 3));
        assert_eq!(a.pictures(), ["https://avatars.githubusercontent.com/u/1?s=96"]);
        // a link somewhere else isn't one
        assert_eq!(r.release, Some(("v1".into(), String::new(), 86_401)));
        assert_eq!((r.branches[0].at, r.branches[0].checks.run), (3661, Run::None));
        let p = &r.pulls[0];
        assert!(p.wants_me && !p.mine && !p.ready() && p.lines == (12, 3));
        assert_eq!(p.checks, Checks { run: Run::Busy, done: 4, failed: 1, all: 5 });
        assert_eq!(answer(b"{\"message\":\"Bad credentials\"}"), None);
    }

    #[test]
    fn tells_what_is_new() {
        let w = Watch::new("sea/harbour").unwrap();
        let old =
            a_repo(vec![a_pull(3, "me"), a_pull(2, "ann")], vec![a_branch("main", "a", "ann", 1)]);
        assert_eq!(words(&old, &old, &w), [""; 0]);
        // yours says nothing, nor does one that was only old
        let more =
            vec![a_pull(5, "ann"), a_pull(4, "me"), a_pull(1, "ben"), a_pull(6, "help[bot]")];
        let new = Repo { pulls: [old.pulls.clone(), more].concat(), ..old.clone() };
        assert_eq!(words(&old, &new, &w), ["ann opened a pull request"]);
        let mut new = old.clone();
        new.pulls[1].wants_me = true;
        new.pulls[0].checks = runs(Run::Failed);
        assert_eq!(words(&old, &new, &w), ["ann wants your review", "Checks failed"]);
        new.pulls[1].stand = Stand::Merged;
        assert_eq!(words(&old, &new, &w), ["Checks failed", "Merged"]);
        let mut off = w.clone();
        off.set(Matter::Checks, Tell::Off);
        assert_eq!(words(&old, &new, &off), ["Merged"]);
    }

    #[test]
    fn says_once_that_it_is_ready() {
        let w = Watch::new("sea/harbour").unwrap();
        let at = |run, clean, verdict| {
            let p = Pull { checks: runs(run), clean, verdict, ..a_pull(3, "me") };
            a_repo(vec![Pull { people: vec![who("ann")], ..p }], Vec::new())
        };
        let runs = at(Run::Busy, false, Verdict::Wanted);
        let passed = at(Run::Passed, false, Verdict::Wanted);
        let ready = at(Run::Passed, true, Verdict::Approved);
        assert_eq!(words(&runs, &passed, &w), ["Checks passed"]);
        assert_eq!(words(&passed, &ready, &w), ["Ready to merge", "ann approved it"]);
        assert_eq!(words(&ready, &ready, &w), [""; 0]);
        assert_eq!(
            words(&ready, &at(Run::Passed, false, Verdict::Changes), &w),
            ["ann wants changes"]
        );
    }

    #[test]
    fn many_pushes_are_one_line() {
        let mut w = Watch::new("sea/harbour").unwrap();
        let old = a_repo(Vec::new(), ["main", "dev"].map(|n| a_branch(n, "a", "ann", 5)).into());
        let new = ["main", "dev"].map(|n| a_branch(n, "b", "ann", 9));
        // an old one that's only in the list again isn't a push
        let new =
            [&new[..], &[a_branch("late", "x", "ben", 2), a_branch("new", "y", "ben", 8)]].concat();
        let new = a_repo(Vec::new(), new);
        assert_eq!(words(&old, &new, &w), ["ann pushed to 2 branches", "ben pushed to new"]);
        w.branches = vec!["dev".into()];
        assert_eq!(words(&old, &new, &w), ["ann pushed to dev"]);
        // the main branch counts whoever broke it
        let mut broken = old.clone();
        broken.branches[0].checks = runs(Run::Failed);
        assert_eq!(words(&old, &broken, &w), ["Checks failed on main"]);
    }

    #[test]
    fn says_its_repository_only_once() {
        let mut w = Watch::new("sea/harbour").unwrap();
        w.set(Matter::Stars, Tell::Note);
        let old = a_repo(Vec::new(), Vec::new());
        let release = Some(("v2".into(), String::new(), 5));
        let new = Repo { stars: 2, release, ..old.clone() };
        let all = news(&old, &new, &w, "me", Whose::default());
        assert_eq!(all.len(), 2);
        assert!(all.iter().all(|e| e.about.is_empty() && e.repo == "sea/harbour"));
    }

    #[test]
    fn what_needs_you_is_first() {
        let w = Watch::new("sea/harbour").unwrap();
        let wants = Pull { wants_me: true, ..a_pull(1, "ann") };
        let busy = Pull { checks: runs(Run::Busy), ..a_pull(2, "me") };
        let ready = Pull { clean: true, branch: "tide".into(), ..a_pull(3, "me") };
        let r = a_repo(
            vec![a_pull(4, "ben"), busy, ready, wants, a_pull(5, "help[bot]")],
            vec![a_branch("tide", "a", "me", 1), a_branch("main", "b", "ann", 2)],
        );
        let whys = |whose| {
            let all = items(std::slice::from_ref(&r), std::slice::from_ref(&w), whose);
            all.iter().map(|i| i.why).collect::<Vec<_>>()
        };
        let usual = [Why::WantsYou, Why::Ready, Why::Runs, Why::Open, Why::Pushed];
        assert_eq!(whys(Whose::default()), usual);
        assert_eq!(whys(Whose { bots: true, mine: false }).len(), 6);
        assert_eq!((rest(&[r], 4000), rest(&[], 4000), rest(&[], 0)), (SOON, EVERY, 15 * EVERY));
    }

    #[test]
    fn says_how_long_ago() {
        assert_eq!([5, 60, 7200, 200_000].map(ago), ["now", "1 min", "2 h", "2 d"]);
    }
}
