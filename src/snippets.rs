//! Texts someone needs again and again, each with a short name: `;mail` finds it, and
//! `;mail = sam@example.com` saves it.

pub const MOST: usize = 40;
pub const LONGEST: usize = 10_000;
const NAME: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asks {
    /// Those that start like this, or all of them.
    For(String),
    Save(Snippet),
}

/// Someone types about one of them, and doesn't only write a smiley.
pub fn asked(typed: &str) -> Option<Asks> {
    let typed = typed.trim().strip_prefix(';')?;
    let (name, text) = typed.split_once('=').map_or((typed, ""), |(n, t)| (n, t.trim()));
    let name = name.trim().to_lowercase();
    if name.is_empty() && !typed.contains('=') {
        return Some(Asks::For(name));
    }
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
    let good = name.contains(char::is_alphanumeric) && name.chars().all(fits);
    if !good || name.chars().count() > NAME {
        return None;
    }
    let save = |text: &str| Asks::Save(Snippet { name: name.clone(), text: text.into() });
    Some(if text.is_empty() { Asks::For(name) } else { save(text) })
}

/// By their names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snippets(Vec<Snippet>);

impl Snippets {
    pub fn parse(text: &str) -> Self {
        let mut new = Self::default();
        for (name, text) in text.lines().filter_map(|l| l.split_once(' ')) {
            new.save(Snippet { name: name.into(), text: plain(text) });
        }
        new
    }

    /// One on each line, so those with more lines are written as `\\n`.
    pub fn write(&self) -> String {
        self.0.iter().map(|s| format!("{} {}\n", s.name, line(&s.text))).collect()
    }

    /// In place of the one that's called the same. False if there's no room.
    pub fn save(&mut self, new: Snippet) -> bool {
        match self.0.binary_search_by(|s| s.name.cmp(&new.name)) {
            Ok(i) => self.0[i] = new,
            Err(_) if self.0.len() >= MOST => return false,
            Err(i) => self.0.insert(i, new),
        }
        true
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.0.len() {
            self.0.remove(i);
        }
    }

    pub fn all(&self) -> &[Snippet] {
        &self.0
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|s| s.name == name)
    }

    /// The one that's called just that comes first, as it's before all that go on.
    pub fn like(&self, name: &str) -> impl Iterator<Item = &Snippet> {
        self.0.iter().filter(move |s| s.name.starts_with(name))
    }
}

/// So it fits on one line of a file.
pub fn line(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

pub fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (c, if c == '\\' { chars.next() } else { None }) {
            (_, Some('n')) => out.push('\n'),
            (_, Some('r')) => out.push('\r'),
            (_, Some(c)) => out.push(c),
            (c, None) => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, text: &str) -> Snippet {
        Snippet { name: name.into(), text: text.into() }
    }

    #[test]
    fn it_tells_what_someone_wants() {
        let asks = |t: &str| Some(Asks::For(t.into()));
        assert_eq!(asked(" ;Mail "), asks("mail"));
        assert_eq!(asked(";"), asks(""));
        assert_eq!(asked(";mail ="), asks("mail"));
        let saved = one("mail", "sam@example.com");
        assert_eq!(asked(";mail = sam@example.com"), Some(Asks::Save(saved)));
        assert_eq!(asked(";sum=a = b"), Some(Asks::Save(one("sum", "a = b"))));
        for other in
            ["mail", ";)", ";-)", "; buy milk now", "; = a", &format!(";{}", "x".repeat(25))]
        {
            assert_eq!(asked(other), None, "{other}");
        }
    }

    #[test]
    fn they_are_kept_as_they_were() {
        let mut all = Snippets::default();
        let long = "Best wishes,\r\nSam \\n\n";
        for s in [one("sign", long), one("mail", "a"), one("mailing", "b"), one("mail", "c")] {
            assert!(all.save(s));
        }
        assert_eq!(all.write().lines().count(), 3);
        assert_eq!(Snippets::parse(&all.write()), all);
        assert_eq!(all.all()[2].text, long);
        let found: Vec<_> = all.like("mail").map(|s| s.text.as_str()).collect();
        assert_eq!(found, ["c", "b"]);
        all.remove(9);
        all.remove(0);
        assert!(!all.has("mail") && all.has("sign"));
        (0..MOST).for_each(|i| _ = all.save(one(&format!("x{i}"), "x")));
        assert_eq!(all.all().len(), MOST);
        assert!(!all.save(one("new", "x")) && all.save(one("sign", "short")));
    }
}
