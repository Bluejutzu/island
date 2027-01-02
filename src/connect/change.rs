//! One thing on GitHub looked at more closely: a pull request with everything about it,
//! the commits of a branch, what changed in one of them, what Actions did, and who someone
//! is. That's as far as it goes.

use std::sync::Arc;

use serde_json::Value;

use crate::connect::diff::{Fate, File};
use crate::connect::github::{
    self, Checks, Person, Run, Stand, Verdict, checks, link, nodes, picture, stand, verdict, when,
    word,
};
use crate::connect::post::{Block, Shape};

/// So many commits of a branch are asked for, and of a pull request.
const COMMITS: usize = 30;
const PULLED: usize = 60;
/// Files of a pull request.
const FILES: usize = 100;
/// GitHub gives no more files of a commit at once.
const COMMIT_FILES: usize = 300;
/// What people said about a pull request, and so many pieces of it are kept.
const SAID: usize = 40;
const BLOCKS: usize = 600;
/// So many runs of Actions, and of each repository if there are several.
const RUNS: usize = 30;
const FEW: usize = 8;
const JOBS: usize = 50;
/// Letters of a title, as some have a whole book in their first line.
const TITLE: usize = 200;
/// So many lines are made ready before anyone looks at them.
const READY: usize = 12_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The last commits of a branch.
    Branch {
        repo: String,
        name: String,
    },
    Commit {
        repo: String,
        id: String,
    },
    /// A pull request, and all it changes.
    Pull {
        repo: String,
        number: u64,
    },
    Files {
        repo: String,
        number: u64,
    },
    /// What Actions did in these, one of those runs, and all that checked a commit.
    Runs(Vec<String>),
    Run {
        repo: String,
        id: u64,
    },
    Checks {
        repo: String,
        id: String,
    },
    Person(String),
}

/// How to ask api.github.com.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asks {
    Page(String),
    Question(String),
}

/// How a pull request gets into its branch, which the repository decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Merge,
    Squash,
    Rebase,
}

/// What someone can do there from the island. Nothing of it happens without a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// By GitHub's names for the pull request and its last commit, so nothing gets
    /// in that came after someone looked.
    Approve {
        pull: String,
        head: String,
    },
    Merge {
        pull: String,
        head: String,
        way: Way,
    },
    /// The jobs of a run that failed.
    Again {
        repo: String,
        id: u64,
    },
}

impl Act {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Approve { .. } => "Approve",
            Self::Merge { way: Way::Merge, .. } => "Merge",
            Self::Merge { way: Way::Squash, .. } => "Squash and merge",
            Self::Merge { way: Way::Rebase, .. } => "Rebase and merge",
            Self::Again { .. } => "Run failed jobs again",
        }
    }

    /// What others see right away is asked about once more.
    pub fn sure(&self) -> Option<&'static str> {
        match self {
            Self::Approve { .. } => Some("Really approve?"),
            Self::Merge { .. } => Some("Really merge?"),
            Self::Again { .. } => None,
        }
    }

    pub fn asks(&self) -> Asks {
        let text = |t: &str| Value::from(t);
        match self {
            Self::Approve { pull, head } => Asks::Question(format!(
                "mutation {{ addPullRequestReview(input: {{pullRequestId: {}, commitOID: {}, \
                 event: APPROVE}}) {{ clientMutationId }} }}",
                text(pull),
                text(head)
            )),
            Self::Merge { pull, head, way } => Asks::Question(format!(
                "mutation {{ mergePullRequest(input: {{pullRequestId: {}, expectedHeadOid: {}, \
                 mergeMethod: {}}}) {{ clientMutationId }} }}",
                text(pull),
                text(head),
                match way {
                    Way::Merge => "MERGE",
                    Way::Squash => "SQUASH",
                    Way::Rebase => "REBASE",
                }
            )),
            Self::Again { repo, id } => {
                Asks::Page(format!("repos/{repo}/actions/runs/{id}/rerun-failed-jobs"))
            }
        }
    }

    /// Whether GitHub did it. A question is answered with a 200 even if it didn't.
    pub fn went(&self, status: u32, page: &[u8]) -> bool {
        match self {
            Self::Again { .. } => status == 201,
            _ => {
                let v: Value = serde_json::from_slice(page).unwrap_or_default();
                status == 200 && v["data"].is_object() && v["errors"].is_null()
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub id: String,
    pub words: String,
    pub address: String,
    pub by: Person,
    pub at: i64,
    pub checks: Checks,
    /// The pull request it came with.
    pub pull: Option<u64>,
}

impl Commit {
    /// As much of its name as people use.
    pub fn short(&self) -> &str {
        short(&self.id)
    }
}

pub fn short(id: &str) -> &str {
    id.get(..7).unwrap_or(id)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub title: String,
    pub by: Person,
    pub at: i64,
    pub lines: (u64, u64),
    pub checks: Checks,
    /// The pull request a commit came with.
    pub pull: Option<u64>,
    /// What someone wrote about it comes first, if they did.
    pub files: Vec<File>,
    /// There are files GitHub didn't send along.
    pub more: bool,
}

/// A pull request with all that was said about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    pub title: String,
    pub stand: Stand,
    pub draft: bool,
    pub by: Person,
    pub at: i64,
    pub address: String,
    pub lines: (u64, u64),
    pub files: usize,
    pub checks: Checks,
    /// The newest first, and how many there are.
    pub commits: Vec<Commit>,
    pub many: usize,
    /// How often someone said something.
    pub said: usize,
    /// What can be done with it by someone who may.
    pub acts: Vec<Act>,
    pub blocks: Arc<Vec<Block>>,
}

/// Something Actions did or do: a run, a job in it or a step of that.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub name: String,
    pub about: String,
    pub repo: String,
    pub run: Run,
    /// It didn't have to do anything, or someone stopped it.
    pub idle: &'static str,
    pub by: Person,
    pub at: i64,
    /// Seconds it took, once it's done.
    pub took: Option<i64>,
    pub number: u64,
    pub address: String,
    pub goal: Option<Goal>,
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
    Pull(Talk),
    Runs(Vec<Job>),
    /// The run, and its jobs with their steps.
    Run(Job, Vec<(Job, Vec<Job>)>),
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

const WHO: &str = "login avatarUrl(size: 96) __typename";
const COUNTS: &str = "statusCheckRollup { state contexts(first: 1) { \
                      checkRunCountsByState { state count } \
                      statusContextCountsByState { state count } } }";

/// A question about one repository.
fn about(repo: &str, what: &str) -> Asks {
    let (owner, name) = repo.split_once('/').unwrap_or_default();
    let (owner, name) = (Value::from(owner), Value::from(name));
    Asks::Question(format!("query {{ repository(owner: {owner}, name: {name}) {{ {what} }} }}"))
}

/// What's asked about each commit in a list.
fn a_commit() -> String {
    format!(
        "oid messageHeadline committedDate url author {{ name user {{ {WHO} }} }} {COUNTS} \
         associatedPullRequests(first: 1) {{ nodes {{ number }} }}"
    )
}

impl Goal {
    /// The repository it's in. Someone isn't in any.
    pub fn repo(&self) -> Option<&str> {
        match self {
            Self::Branch { repo, .. }
            | Self::Commit { repo, .. }
            | Self::Pull { repo, .. }
            | Self::Files { repo, .. }
            | Self::Run { repo, .. }
            | Self::Checks { repo, .. } => Some(repo),
            Self::Runs(all) if all.len() == 1 => Some(&all[0]),
            Self::Runs(_) | Self::Person(_) => None,
        }
    }

    /// It never changes, so it's enough to ask once.
    pub fn stays(&self) -> bool {
        matches!(self, Self::Commit { .. })
    }

    /// It goes on while someone looks.
    pub fn moves(&self) -> bool {
        matches!(self, Self::Runs(_) | Self::Run { .. } | Self::Checks { .. })
    }

    pub fn asks(&self) -> Vec<Asks> {
        use Asks::Page;
        match self {
            Self::Branch { repo, name } => {
                let (name, one) = (Value::from(format!("refs/heads/{name}")), a_commit());
                let what = format!(
                    "ref(qualifiedName: {name}) {{ target {{ ... on Commit {{ \
                     history(first: {COMMITS}) {{ nodes {{ {one} }} }} }} }} }}"
                );
                vec![about(repo, &what)]
            }
            Self::Commit { repo, id } => {
                let what = format!(
                    "object(expression: {}) {{ ... on Commit {{ {COUNTS} \
                     associatedPullRequests(first: 1) {{ nodes {{ number }} }} }} }}",
                    Value::from(id.as_str())
                );
                vec![Page(format!("repos/{repo}/commits/{}", safe(id))), about(repo, &what)]
            }
            Self::Pull { repo, number } => {
                let one = a_commit();
                let what = format!(
                    "viewerDefaultMergeMethod pullRequest(number: {number}) {{ id headRefOid \
                     viewerDidAuthor viewerLatestReview {{ state }} mergeStateStatus title url state isDraft body createdAt \
                     additions deletions changedFiles baseRefName headRefName reviewDecision \
                     mergeable author {{ {WHO} }} labels(first: 6) {{ nodes {{ name }} }} \
                     commits(last: {PULLED}) {{ totalCount nodes {{ commit {{ {one} }} }} }} \
                     comments(last: {SAID}) {{ totalCount nodes {{ author {{ {WHO} }} body \
                     createdAt }} }} reviews(last: {SAID}) {{ nodes {{ author {{ {WHO} }} body \
                     state submittedAt comments(first: 8) {{ nodes {{ path body }} }} }} }} }}"
                );
                vec![about(repo, &what)]
            }
            Self::Files { repo, number } => {
                let at = format!("repos/{repo}/pulls/{number}");
                vec![Page(at.clone()), Page(format!("{at}/files?per_page={FILES}"))]
            }
            Self::Runs(all) => {
                let many = if all.len() == 1 { RUNS } else { FEW };
                let one = |r: &String| Page(format!("repos/{r}/actions/runs?per_page={many}"));
                all.iter().map(one).collect()
            }
            Self::Run { repo, id } => {
                let at = format!("repos/{repo}/actions/runs/{id}");
                vec![Page(at.clone()), Page(format!("{at}/jobs?per_page={JOBS}"))]
            }
            Self::Checks { repo, id } => {
                let what = format!(
                    "object(expression: {}) {{ ... on Commit {{ statusCheckRollup {{ \
                     contexts(first: {JOBS}) {{ nodes {{ __typename ... on CheckRun {{ name \
                     status conclusion startedAt completedAt url checkSuite {{ app {{ name }} \
                     workflowRun {{ databaseId workflow {{ name }} }} }} }} \
                     ... on StatusContext {{ context state description createdAt }} \
                     }} }} }} }} }}",
                    Value::from(id.as_str())
                );
                vec![about(repo, &what)]
            }
            Self::Person(name) => vec![Page(format!("users/{}", safe(name)))],
        }
    }

    /// Reads the pages that came back, in the same order. One that didn't is empty.
    pub fn read(&self, pages: &[Vec<u8>]) -> Option<Found> {
        let page = |i: usize| serde_json::from_slice::<Value>(pages.get(i)?).ok();
        // what's in the answer to a question
        let said = |v: &Value| v["data"]["repository"].clone();
        if let Self::Runs(repos) = self {
            let several = repos.len() > 1;
            let one = |(i, r): (usize, &String)| {
                let runs = page(i)?["workflow_runs"].as_array()?.clone();
                Some(runs.iter().map(|v| a_run(v, r, several)).collect::<Vec<_>>())
            };
            let all: Vec<_> = repos.iter().enumerate().filter_map(one).collect();
            // without any of them GitHub said no
            let mut runs: Vec<_> = (!all.is_empty()).then(|| all.concat())?;
            runs.sort_by_key(|r| -r.at);
            runs.truncate(2 * RUNS);
            return Some(Found::Runs(runs));
        }
        let first = page(0)?;
        Some(match self {
            Self::Runs(_) => return None,
            Self::Branch { .. } => {
                let history = &said(&first)["ref"]["target"]["history"];
                history["nodes"].as_array()?;
                Found::Commits(nodes(history).map(listed).collect())
            }
            Self::Commit { .. } => {
                let c = commit(&first);
                if c.id.is_empty() {
                    return None;
                }
                let more = page(1).map(|v| said(&v)["object"].clone()).unwrap_or_default();
                let files = list(&first["files"]);
                let n = |name| first["stats"][name].as_u64().unwrap_or(0);
                let words = word(&first["commit"], "message");
                let about = words.split_once('\n').map_or("", |(_, rest)| rest);
                Found::Change(Change {
                    title: c.words,
                    by: c.by,
                    at: c.at,
                    lines: (n("additions"), n("deletions")),
                    checks: checks(&more),
                    pull: came_with(&more),
                    more: files.len() >= COMMIT_FILES,
                    files: with_words("Message", about, files),
                })
            }
            Self::Files { .. } => {
                let files = list(&page(1)?);
                let n = |name: &str| first[name].as_u64();
                Found::Change(Change {
                    // without it that's something else
                    title: title(first["title"].as_str()?),
                    by: person(&first["user"]),
                    at: when(&first["updated_at"]),
                    lines: (n("additions").unwrap_or(0), n("deletions").unwrap_or(0)),
                    more: n("changed_files").is_some_and(|all| all as usize > files.len()),
                    files,
                    ..Change::default()
                })
            }
            Self::Pull { .. } => {
                let repo = said(&first);
                let pull = &repo["pullRequest"];
                Found::Pull(Talk {
                    acts: acts(pull, &repo["viewerDefaultMergeMethod"]),
                    ..talk(pull)?
                })
            }
            Self::Run { repo, .. } => {
                let run = a_run(&first, repo, false);
                if run.address.is_empty() {
                    return None;
                }
                let jobs = page(1).unwrap_or_default();
                let jobs = jobs["jobs"].as_array().into_iter().flatten().map(|v| {
                    let steps = v["steps"].as_array().into_iter().flatten();
                    (a_job(v), steps.map(a_job).collect())
                });
                Found::Run(run, jobs.collect())
            }
            Self::Checks { repo, .. } => {
                let all = &said(&first)["object"]["statusCheckRollup"]["contexts"];
                let mut all: Vec<_> = nodes(all).map(|v| a_check(v, repo)).collect();
                // what went wrong first, and what's still going on
                all.sort_by_key(|j| match j.run {
                    Run::Failed => 0,
                    Run::Busy => 1,
                    Run::Passed => 2,
                    Run::None => 3,
                });
                Found::Runs(all)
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

/// What can be done with a pull request the way it is right now.
fn acts(v: &Value, way: &Value) -> Vec<Act> {
    let (pull, head) = (word(v, "id"), word(v, "headRefOid"));
    let known = !pull.is_empty() && !head.is_empty();
    if !known || stand(v) != (Stand::Open, false) {
        return Vec::new();
    }
    let mut all = Vec::new();
    // nobody can approve their own
    if v["viewerDidAuthor"] == false && v["viewerLatestReview"]["state"] != "APPROVED" {
        all.push(Act::Approve { pull: pull.clone(), head: head.clone() });
    }
    let way = match way.as_str() {
        Some("SQUASH") => Way::Squash,
        Some("REBASE") => Way::Rebase,
        _ => Way::Merge,
    };
    // unstable is when a check failed that doesn't have to pass, which GitHub allows too
    let state = v["mergeStateStatus"].as_str().unwrap_or_default();
    if matches!(state, "CLEAN" | "HAS_HOOKS" | "UNSTABLE") {
        all.push(Act::Merge { pull, head, way });
    }
    all
}

impl Found {
    /// What someone who may change something there can do with it.
    pub fn acts(&self, goal: &Goal) -> Vec<Act> {
        match (self, goal) {
            (Self::Pull(t), _) => t.acts.clone(),
            (Self::Run(run, _), Goal::Run { repo, id }) if run.run == Run::Failed => {
                vec![Act::Again { repo: repo.clone(), id: *id }]
            }
            _ => Vec::new(),
        }
    }

    /// About how many bytes of memory it takes.
    pub fn weight(&self) -> usize {
        match self {
            Self::Change(c) => {
                // letters and colours take more room than the text they're from
                let of = |f: &File| f.patch.len() * if f.ready.get().is_some() { 11 } else { 1 };
                c.files.iter().map(|f| of(f) + f.name.len() + 200).sum()
            }
            Self::Commits(all) => all.len() * 1000,
            Self::Pull(t) => t.commits.len() * 1000 + t.blocks.len() * 1000,
            Self::Runs(all) => all.len() * 1000,
            Self::Run(_, jobs) => jobs.iter().map(|(_, s)| (s.len() + 1) * 500).sum(),
            Self::Person(_) => 1000,
        }
    }

    /// Something in there isn't done yet.
    pub fn is_busy(&self) -> bool {
        match self {
            Self::Change(c) => c.checks.run == Run::Busy,
            Self::Runs(all) => all.iter().any(|j| j.run == Run::Busy),
            Self::Run(run, _) => run.run == Run::Busy,
            _ => false,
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
            Self::Pull(t) => {
                let said = t.blocks.iter().filter(|b| b.shape == Shape::Who).map(|b| &b.by);
                [&t.by].into_iter().chain(t.commits.iter().map(|c| &c.by)).chain(said).collect()
            }
            Self::Runs(all) => all.iter().map(|j| &j.by).collect(),
            Self::Run(run, _) => vec![&run.by],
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
        ..Commit::default()
    }
}

/// The same out of the answer to a question.
fn listed(v: &Value) -> Commit {
    let mut by = github::person(&v["author"]["user"]);
    if by.name.is_empty() {
        by.name = word(&v["author"], "name");
    }
    Commit {
        id: word(v, "oid"),
        words: title(&word(v, "messageHeadline")),
        address: link(v, "url"),
        by,
        at: when(&v["committedDate"]),
        checks: checks(v),
        pull: came_with(v),
    }
}

fn came_with(v: &Value) -> Option<u64> {
    nodes(&v["associatedPullRequests"]).next()?["number"].as_u64()
}

fn talk(v: &Value) -> Option<Talk> {
    let (stand, draft) = stand(v);
    let mut commits: Vec<_> = nodes(&v["commits"]).map(|c| listed(&c["commit"])).collect();
    // the newest first, as everywhere else
    commits.reverse();
    let n = |name: &str| v[name].as_u64().unwrap_or(0);
    let checks = commits.first().map(|c| c.checks).unwrap_or_default();
    let (by, at) = (github::person(&v["author"]), when(&v["createdAt"]));
    // without it that's something else
    let name = title(v["title"].as_str()?);

    let mut blocks = vec![Block::new(Shape::Title, &name)];
    let who =
        |by: &Person, does: &str, at| Block { by: by.clone(), at, ..Block::ours(Shape::Who, does) };
    blocks.push(who(&by, "opened it", at));
    let ways = format!("{} → {}", word(v, "headRefName"), word(v, "baseRefName"));
    blocks.push(Block { mark: "branch".into(), ..Block::new(Shape::Fact(Run::None), &ways) });
    let labels: Vec<_> = nodes(&v["labels"]).map(|l| word(l, "name")).collect();
    if !labels.is_empty() {
        let labels = Block::new(Shape::Fact(Run::None), &labels.join(" · "));
        blocks.push(Block { mark: "label".into(), ..labels });
    }
    let fact = |run, words: &str| Block::ours(Shape::Fact(run), words);
    if checks.run != Run::None {
        blocks.push(fact(checks.run, &went(checks)));
    }
    match verdict(v) {
        _ if stand != Stand::Open => {}
        Verdict::Approved => blocks.push(fact(Run::Passed, "Approved")),
        Verdict::Changes => blocks.push(fact(Run::Failed, "Changes wanted")),
        Verdict::Wanted => blocks.push(fact(Run::Busy, "Waits for a review")),
        Verdict::None => {}
    }
    if stand == Stand::Open && v["mergeable"] == "CONFLICTING" {
        blocks.push(fact(Run::Failed, "Has conflicts"));
    }
    blocks.push(Block::new(Shape::Rule, ""));
    let body = crate::connect::post::read(&word(v, "body"));
    if body.is_empty() {
        blocks.push(Block::ours(Shape::Text, "Nobody wrote a description"));
    }
    blocks.extend(body);

    let mut posts: Vec<(i64, Vec<Block>)> = Vec::new();
    for c in nodes(&v["comments"]) {
        let at = when(&c["createdAt"]);
        let mut post = vec![who(&github::person(&c["author"]), "wrote", at)];
        post.extend(crate::connect::post::read(&word(c, "body")));
        posts.push((at, post));
    }
    for r in nodes(&v["reviews"]) {
        let does = match r["state"].as_str() {
            Some("APPROVED") => "approved it",
            Some("CHANGES_REQUESTED") => "wants changes",
            Some("PENDING") => continue,
            _ => "looked at it",
        };
        let at = when(&r["submittedAt"]);
        let mut post = vec![who(&github::person(&r["author"]), does, at)];
        post.extend(crate::connect::post::read(&word(r, "body")));
        for c in nodes(&r["comments"]) {
            let file = Block::new(Shape::Fact(Run::None), &word(c, "path"));
            post.push(Block { mark: "file".into(), ..file });
            post.extend(crate::connect::post::read(&word(c, "body")));
        }
        posts.push((at, post));
    }
    posts.sort_by_key(|(at, _)| *at);
    // those that aren't here count as well
    let before = v["comments"]["totalCount"].as_u64().unwrap_or(0) as usize;
    let missing = before.saturating_sub(nodes(&v["comments"]).count());
    let said = posts.len() + missing;
    if missing > 0 {
        blocks.push(Block::new(Shape::Rule, ""));
        blocks.push(Block::ours(Shape::Text, "What was said before that is on GitHub"));
    }
    for (_, post) in posts {
        blocks.push(Block::new(Shape::Rule, ""));
        blocks.extend(post);
    }
    if blocks.len() > BLOCKS {
        blocks.truncate(BLOCKS);
        blocks.push(Block::ours(Shape::Text, "The rest is on GitHub"));
    }
    Some(Talk {
        title: name,
        stand,
        draft,
        by,
        at,
        address: link(v, "url"),
        lines: (n("additions"), n("deletions")),
        files: n("changedFiles") as usize,
        checks,
        many: v["commits"]["totalCount"].as_u64().unwrap_or(0) as usize,
        commits,
        said,
        acts: Vec::new(),
        blocks: Arc::new(blocks),
    })
}

/// How the checks went, in a few words.
pub fn went(c: Checks) -> String {
    match (c.run, c.all) {
        (Run::None, _) => String::new(),
        (Run::Busy, all) => format!("{} of {all} checks done", c.done),
        (Run::Failed, all) => format!("{} of {all} checks failed", c.failed.max(1)),
        (Run::Passed, 1) => "1 check passed".into(),
        (Run::Passed, all) => format!("{all} checks passed"),
    }
}

/// How something ended, and why it didn't do anything if it didn't.
fn ended(status: &str, end: &str) -> (Run, &'static str) {
    match (status.to_ascii_lowercase().as_str(), end.to_ascii_lowercase().as_str()) {
        ("completed", "success" | "neutral") => (Run::Passed, ""),
        ("completed", "skipped") => (Run::None, "Skipped"),
        ("completed", "cancelled" | "stale") => (Run::None, "Stopped"),
        ("completed", _) => (Run::Failed, ""),
        _ => (Run::Busy, ""),
    }
}

fn a_job(v: &Value) -> Job {
    let (run, idle) = ended(&word(v, "status"), &word(v, "conclusion"));
    let (from, to) = (when(&v["started_at"]), when(&v["completed_at"]));
    Job {
        name: title(&word(v, "name")),
        run,
        idle,
        at: from,
        took: (from > 0 && to >= from).then_some(to - from),
        address: link(v, "html_url"),
        ..Job::default()
    }
}

fn a_run(v: &Value, repo: &str, several: bool) -> Job {
    let (run, idle) = ended(&word(v, "status"), &word(v, "conclusion"));
    let (from, to) = (when(&v["run_started_at"]), when(&v["updated_at"]));
    let name = Some(word(v, "display_title")).filter(|t| !t.is_empty());
    let about = [word(v, "name"), word(v, "head_branch")];
    let short = repo.rsplit('/').next().unwrap_or(repo);
    let about = several.then(|| short.to_owned()).into_iter().chain(about);
    let id = v["id"].as_u64().unwrap_or(0);
    Job {
        name: title(&name.unwrap_or_else(|| word(v, "name"))),
        about: about.filter(|a| !a.is_empty()).collect::<Vec<_>>().join(" · "),
        repo: repo.into(),
        run,
        idle,
        by: person(&v["actor"]),
        at: from,
        took: (run != Run::Busy && from > 0 && to >= from).then_some(to - from),
        number: v["run_number"].as_u64().unwrap_or(0),
        address: link(v, "html_url"),
        goal: Some(Goal::Run { repo: repo.into(), id }),
    }
}

fn a_check(v: &Value, repo: &str) -> Job {
    if v["__typename"] == "StatusContext" {
        let run = match v["state"].as_str() {
            Some("SUCCESS") => Run::Passed,
            Some("FAILURE" | "ERROR") => Run::Failed,
            _ => Run::Busy,
        };
        let (name, about) = (title(&word(v, "context")), title(&word(v, "description")));
        return Job { name, about, run, at: when(&v["createdAt"]), ..Job::default() };
    }
    let (run, idle) = ended(&word(v, "status"), &word(v, "conclusion"));
    let (from, to) = (when(&v["startedAt"]), when(&v["completedAt"]));
    let suite = &v["checkSuite"];
    let flow = word(&suite["workflowRun"]["workflow"], "name");
    let id = suite["workflowRun"]["databaseId"].as_u64();
    Job {
        name: title(&word(v, "name")),
        about: if flow.is_empty() { word(&suite["app"], "name") } else { flow },
        repo: repo.into(),
        run,
        idle,
        at: from,
        took: (from > 0 && to >= from).then_some(to - from),
        address: link(v, "url"),
        goal: id.map(|id| Goal::Run { repo: repo.into(), id }),
        ..Job::default()
    }
}

/// How long something took, in a few letters.
pub fn lasted(seconds: i64) -> String {
    match seconds.max(0) {
        s @ 0..60 => format!("{s} s"),
        s @ 60..3600 => format!("{}:{:02} min", s / 60, s % 60),
        s => format!("{}:{:02} h", s / 3600, s / 60 % 60),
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
        let of = |g: Goal| g.asks();
        let page = |at: &str| Asks::Page(at.into());
        // a name can't be more than a name
        let branch = Goal::Branch { repo: repo(), name: "a\"b".into() };
        let [Asks::Question(q)] = &of(branch)[..] else { panic!() };
        assert!(q.contains(r#"ref(qualifiedName: "refs/heads/a\"b")"#), "{q}");
        assert!(q.contains(r#"repository(owner: "sea", name: "harbour")"#), "{q}");
        assert_eq!(of(Goal::Person("../x".into())), [page("users/..%2Fx")]);
        let all = of(Goal::Runs(vec![repo(), "sea/lamp".into()]));
        assert_eq!(all[1], page("repos/sea/lamp/actions/runs?per_page=8"));
        let commit = Goal::Commit { repo: repo(), id: "a/b".into() };
        assert_eq!(of(commit)[0], page("repos/sea/harbour/commits/a%2Fb"));
        // whoever it is, there's no way on from there
        assert_eq!(Goal::Person("ann".into()).repo(), None);
        for goal in [
            Goal::Pull { repo: repo(), number: 3 },
            Goal::Checks { repo: repo(), id: "abc".into() },
            Goal::Commit { repo: repo(), id: "abc".into() },
        ] {
            for ask in of(goal) {
                let Asks::Question(q) = ask else { continue };
                assert_eq!(q.matches('{').count(), q.matches('}').count(), "{q}");
            }
        }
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
        let from = json!({ "data": { "repository": { "object": {
            "associatedPullRequests": { "nodes": [{ "number": 7 }] },
            "statusCheckRollup": { "state": "SUCCESS", "contexts": {
                "checkRunCountsByState": [{ "state": "SUCCESS", "count": 2 }] } } } } } });
        let Some(Found::Change(c)) = read(&goal, &[page.clone(), from]) else { panic!() };
        assert_eq!((c.pull, c.checks.run, c.checks.all), (Some(7), Run::Passed, 2));
        // it's fine without that
        let Some(Found::Change(c)) = read(&goal, &[page]) else { panic!() };
        assert_eq!((c.title.as_str(), c.lines, c.at, c.more), ("Tide", (2, 1), 60, false));
        assert_eq!(c.pull, None);
        assert_eq!(c.by.picture, "https://avatars.githubusercontent.com/u/1?v=4&s=96");
        let names: Vec<_> = c.files.iter().map(|f| (f.name.as_str(), f.open().len())).collect();
        assert_eq!(names, [("Message", 2), ("a.rs", 2), ("b.png", 0), ("c.lock", 0)]);
        assert!(c.files[0].words && c.files[2].empty != c.files[3].empty);
    }

    fn listed(id: &str, who: &str) -> Value {
        json!({ "oid": id, "messageHeadline": id, "url": "https://github.com/sea/harbour/commit/x",
                "committedDate": "1970-01-01T00:01:00Z",
                "author": { "name": "Ann", "user": if who.is_empty() { Value::Null } else {
                    json!({ "login": who, "__typename": "User" }) } },
                "associatedPullRequests": { "nodes": [{ "number": 3 }] } })
    }

    #[test]
    fn only_offers_what_works() {
        let goal = Goal::Pull { repo: "sea/harbour".into(), number: 3 };
        let acts = |more: Value, way: &str| {
            let mut pull = json!({ "title": "Buoys", "state": "OPEN", "isDraft": false,
                "id": "PR_1", "headRefOid": "abc", "viewerDidAuthor": false,
                "viewerLatestReview": null, "mergeStateStatus": "CLEAN",
                "author": { "login": "ann", "__typename": "User" } });
            pull.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            let repo = json!({ "viewerDefaultMergeMethod": way, "pullRequest": pull });
            let page = json!({ "data": { "repository": repo } });
            let Some(found) = read(&goal, &[page]) else { panic!() };
            found.acts(&goal).iter().map(Act::name).collect::<Vec<_>>()
        };
        assert_eq!(acts(json!({}), "SQUASH"), ["Approve", "Squash and merge"]);
        assert_eq!(acts(json!({ "viewerDidAuthor": true }), "MERGE"), ["Merge"]);
        let approved = json!({ "viewerLatestReview": { "state": "APPROVED" } });
        assert_eq!(acts(approved, "REBASE"), ["Rebase and merge"]);
        for state in ["BLOCKED", "DIRTY", "BEHIND", "UNKNOWN"] {
            assert_eq!(acts(json!({ "mergeStateStatus": state }), "MERGE"), ["Approve"]);
        }
        for gone in [json!({ "isDraft": true }), json!({ "state": "MERGED" }), json!({ "id": "" })]
        {
            assert!(acts(gone, "MERGE").is_empty());
        }
        let run = |run| Found::Run(Job { run, ..Job::default() }, Vec::new());
        let goal = Goal::Run { repo: "sea/harbour".into(), id: 7 };
        assert!(run(Run::Busy).acts(&goal).is_empty() && run(Run::Passed).acts(&goal).is_empty());
        let again = &run(Run::Failed).acts(&goal)[0];
        let at = "repos/sea/harbour/actions/runs/7/rerun-failed-jobs";
        assert_eq!(again.asks(), Asks::Page(at.into()));
        assert!(again.went(201, b"{}") && !again.went(403, b"{}"));
    }

    #[test]
    fn knows_whether_it_worked() {
        let act = Act::Merge { pull: "P\"1".into(), head: "abc".into(), way: Way::Squash };
        let Asks::Question(q) = act.asks() else { panic!() };
        assert!(
            q.contains(r#"pullRequestId: "P\"1", expectedHeadOid: "abc", mergeMethod: SQUASH"#)
        );
        let yes = br#"{ "data": { "mergePullRequest": { "clientMutationId": null } } }"#;
        let no =
            br#"{ "data": { "mergePullRequest": null }, "errors": [{ "type": "FORBIDDEN" }] }"#;
        assert!(
            act.went(200, yes) && !act.went(200, no) && !act.went(502, b"") && !act.went(200, b"")
        );
    }

    #[test]
    fn reads_a_pull_request() {
        let goal = Goal::Pull { repo: "sea/harbour".into(), number: 3 };
        let ann = json!({ "login": "ann", "__typename": "User" });
        let page = json!({ "data": { "repository": { "pullRequest": {
            "title": "Buoys", "state": "OPEN", "isDraft": true, "body": "## Why\nThey *float*.",
            "headRefName": "buoys", "baseRefName": "main", "changedFiles": 4, "additions": 5,
            "createdAt": "1970-01-01T00:00:09Z", "author": ann, "mergeable": "CONFLICTING",
            "commits": { "totalCount": 80, "nodes": [
                { "commit": listed("old", "ann") }, { "commit": listed("new", "") }] },
            "comments": { "totalCount": 1, "nodes": [
                { "author": null, "body": "Last", "createdAt": "1970-01-01T00:09:00Z" }] },
            "reviews": { "nodes": [
                { "author": ann, "body": "", "state": "PENDING" },
                { "author": ann, "body": "", "state": "APPROVED",
                  "submittedAt": "1970-01-01T00:05:00Z",
                  "comments": { "nodes": [{ "path": "a.rs", "body": "Nice" }] } }] } } } } });
        let Some(Found::Pull(t)) = read(&goal, &[page]) else { panic!() };
        assert_eq!((t.draft, t.files, t.many, t.said, t.at), (true, 4, 80, 2, 9));
        assert_eq!(t.commits[0].by.name, "Ann");
        assert_eq!((t.commits[0].id.as_str(), t.commits[1].by.name.as_str()), ("new", "ann"));
        let texts: Vec<_> = t.blocks.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Buoys",
                "opened it",
                "buoys → main",
                "Has conflicts",
                "",
                "Why",
                "They float.",
                "",
                "approved it",
                "a.rs",
                "Nice",
                "",
                "wrote",
                "Last"
            ]
        );
        // GitHub said no
        for no in [json!({ "message": "Not Found" }), json!({ "data": { "repository": null } })] {
            assert_eq!(read(&goal, std::slice::from_ref(&no)), None);
            let goal = Goal::Branch { repo: "sea/harbour".into(), name: "x".into() };
            assert_eq!(read(&goal, &[no]), None);
        }
        let goal = Goal::Files { repo: "sea/harbour".into(), number: 3 };
        let page = json!({ "title": "Buoys", "changed_files": 200, "additions": 5 });
        let files = json!([{ "filename": "a", "status": "renamed" }]);
        let Some(Found::Change(c)) = read(&goal, &[page, files]) else { panic!() };
        assert_eq!((c.more, c.files.len(), c.files[0].fate), (true, 1, Fate::Renamed));
    }

    #[test]
    fn reads_what_actions_did() {
        let run = |id: u64, status: &str, end: Option<&str>, at: &str| {
            json!({ "id": id, "name": "Build", "display_title": "Tide", "head_branch": "main",
                    "status": status, "conclusion": end, "run_number": id,
                    "html_url": "https://github.com/sea/harbour/actions/runs/1",
                    "run_started_at": format!("1970-01-01T00:0{at}:00Z"),
                    "updated_at": "1970-01-01T00:09:30Z", "actor": { "login": "ann" } })
        };
        let goal = Goal::Runs(vec!["sea/harbour".into(), "sea/lamp".into(), "sea/gone".into()]);
        let one = json!({ "workflow_runs": [run(1, "completed", Some("failure"), "1")] });
        let two = json!({ "workflow_runs": [run(2, "in_progress", None, "5")] });
        let no = json!({ "message": "Not Found" });
        let found = read(&goal, &[one, two, no.clone()]).unwrap();
        let Found::Runs(all) = &found else { panic!() };
        assert_eq!((all[0].run, all[0].took), (Run::Busy, None));
        assert_eq!((all[1].run, all[1].took), (Run::Failed, Some(510)));
        assert_eq!(all[0].about, "lamp · Build · main");
        assert!(found.is_busy());
        assert_eq!(read(&goal, &[no.clone(), no.clone(), no]), None);

        let goal = Goal::Run { repo: "sea/harbour".into(), id: 1 };
        let jobs = json!({ "jobs": [{ "name": "tests", "status": "completed",
            "conclusion": "skipped", "steps": [{ "name": "Set up", "status": "queued" }] }] });
        let run = run(1, "completed", Some("success"), "1");
        let Some(Found::Run(r, jobs)) = read(&goal, &[run, jobs]) else { panic!() };
        assert_eq!((r.run, jobs[0].0.idle, jobs[0].1[0].run), (Run::Passed, "Skipped", Run::Busy));

        let goal = Goal::Checks { repo: "sea/harbour".into(), id: "abc".into() };
        let page = json!({ "data": { "repository": { "object": { "statusCheckRollup": {
            "contexts": { "nodes": [
                { "__typename": "StatusContext", "context": "Preview", "state": "SUCCESS" },
                { "__typename": "CheckRun", "name": "tests", "status": "COMPLETED",
                  "conclusion": "FAILURE", "checkSuite": { "workflowRun": {
                      "databaseId": 5, "workflow": { "name": "Build" } } } }] } } } } } });
        let Some(Found::Runs(all)) = read(&goal, &[page]) else { panic!() };
        assert_eq!((all[0].name.as_str(), all[0].about.as_str()), ("tests", "Build"));
        assert_eq!(all[0].goal, Some(Goal::Run { repo: "sea/harbour".into(), id: 5 }));
        assert_eq!((all[1].run, &all[1].goal), (Run::Passed, &None));
        assert_eq!(
            (lasted(9), lasted(137), lasted(3700)),
            ("9 s".into(), "2:17 min".into(), "1:01 h".into())
        );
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
