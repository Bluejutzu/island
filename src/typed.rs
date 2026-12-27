//! What's in a text box: the words, where the cursor is and what's marked, and what
//! the usual keys do with them.

use std::ops::{Deref, Range};

/// So many steps can be taken back.
const STEPS: usize = 100;

const END: u16 = 0x23;
const HOME: u16 = 0x24;
const LEFT: u16 = 0x25;
const RIGHT: u16 = 0x27;
const DELETE: u16 = 0x2E;

/// What's left to do after a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    /// The key means nothing here.
    Nothing,
    /// Only the cursor or what's marked.
    Moved,
    /// The words are others now.
    Changed,
    /// These should be copied. If they were cut, the words are others as well.
    Copied(String, bool),
    /// Whatever was copied goes in here.
    Pastes,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typed {
    text: String,
    /// The cursor, and where the marked part starts, in bytes.
    at: usize,
    from: usize,
    before: Vec<(String, usize)>,
    after: Vec<(String, usize)>,
    /// Letters typed one after the other are taken back together.
    flows: bool,
}

impl Deref for Typed {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl From<String> for Typed {
    fn from(text: String) -> Self {
        Self { at: text.len(), from: text.len(), text, ..Self::default() }
    }
}

impl From<&str> for Typed {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl Typed {
    /// All of it marked, so that typing replaces it.
    pub fn marked(text: String) -> Self {
        Self { from: 0, ..text.into() }
    }

    /// Without what could be taken back, to draw it.
    pub fn face(&self) -> Self {
        Self { text: self.text.clone(), at: self.at, from: self.from, ..Self::default() }
    }

    pub fn cursor(&self) -> usize {
        self.at
    }

    pub fn marks(&self) -> Range<usize> {
        self.at.min(self.from)..self.at.max(self.from)
    }

    /// Whether there's anything to take back, or to do again.
    pub fn has_steps(&self) -> bool {
        !self.before.is_empty() || !self.after.is_empty()
    }

    /// Whoever typed went on to something else, so it stays as it is.
    pub fn settle(&mut self) {
        (self.before, self.after, self.flows) = Default::default();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Puts words where the cursor is, or in place of what's marked. No more than fit
    /// into `most` letters.
    pub fn insert(&mut self, words: &str, most: usize) -> Did {
        let marks = self.marks();
        let room = most.saturating_sub(self.chars().count() - self[marks.clone()].chars().count());
        let words: String = words.chars().filter(|c| !c.is_control()).take(room).collect();
        if words.is_empty() {
            return Did::Nothing;
        }
        self.replace(marks, &words);
        Did::Changed
    }

    /// Something that was typed, as Windows says it. With Ctrl, letters are the marks
    /// from 1 to 26.
    pub fn write(&mut self, c: char, most: usize) -> Did {
        let marks = self.marks();
        match c {
            '\u{1}' => {
                (self.from, self.at, self.flows) = (0, self.text.len(), false);
                Did::Moved
            }
            '\u{3}' | '\u{18}' if marks.is_empty() => Did::Nothing,
            '\u{3}' => Did::Copied(self[marks].into(), false),
            '\u{18}' => {
                let words = self[marks.clone()].to_owned();
                self.remove(marks);
                Did::Copied(words, true)
            }
            '\u{16}' => Did::Pastes,
            '\u{19}' => self.step(false),
            '\u{1a}' => self.step(true),
            '\u{8}' if marks.is_empty() => self.remove(self.letter(false)..self.at),
            // with Ctrl
            '\u{7f}' if marks.is_empty() => self.remove(self.word(false)..self.at),
            '\u{8}' | '\u{7f}' => self.remove(marks),
            c if c.is_control() => Did::Nothing,
            c => {
                let flows = self.flows && marks.is_empty() && c != ' ';
                let kept = self.before.len();
                let did = self.insert(c.encode_utf8(&mut [0; 4]), most);
                if did == Did::Changed {
                    if flows {
                        self.before.truncate(kept);
                    }
                    self.flows = true;
                }
                did
            }
        }
    }

    /// A key that types nothing. With nothing typed, all of them are for someone else.
    pub fn press(&mut self, key: u16, ctrl: bool, shift: bool) -> Did {
        if self.text.is_empty() {
            return Did::Nothing;
        }
        let marks = self.marks();
        let to = match key {
            // what's marked is left at that end of it
            LEFT if !ctrl && !shift && !marks.is_empty() => marks.start,
            RIGHT if !ctrl && !shift && !marks.is_empty() => marks.end,
            LEFT | RIGHT if ctrl => self.word(key == RIGHT),
            LEFT | RIGHT => self.letter(key == RIGHT),
            HOME => 0,
            END => self.text.len(),
            DELETE if !marks.is_empty() => return self.remove(marks),
            DELETE if ctrl => return self.remove(self.at..self.word(true)),
            DELETE => return self.remove(self.at..self.letter(true)),
            _ => return Did::Nothing,
        };
        self.at = to;
        if !shift {
            self.from = to;
        }
        self.flows = false;
        Did::Moved
    }

    fn remove(&mut self, what: Range<usize>) -> Did {
        if what.is_empty() {
            return Did::Nothing;
        }
        self.replace(what, "");
        Did::Changed
    }

    fn replace(&mut self, what: Range<usize>, with: &str) {
        self.before.push((self.text.clone(), self.at));
        if self.before.len() > STEPS {
            self.before.remove(0);
        }
        self.after.clear();
        self.flows = false;
        self.at = what.start + with.len();
        self.from = self.at;
        self.text.replace_range(what, with);
    }

    /// Takes the last step back, or that once more.
    fn step(&mut self, back: bool) -> Did {
        let (from, to) = match back {
            true => (&mut self.before, &mut self.after),
            false => (&mut self.after, &mut self.before),
        };
        let Some((text, at)) = from.pop() else { return Did::Nothing };
        to.push((std::mem::replace(&mut self.text, text), self.at));
        (self.at, self.from, self.flows) = (at, at, false);
        Did::Changed
    }

    /// Where the next letter ends, or the one before starts.
    fn letter(&self, on: bool) -> usize {
        if on {
            self[self.at..].chars().next().map_or(self.at, |c| self.at + c.len_utf8())
        } else {
            self[..self.at].chars().next_back().map_or(0, |c| self.at - c.len_utf8())
        }
    }

    /// Where the next word starts, or the one before.
    fn word(&self, on: bool) -> usize {
        if on {
            let rest = &self[self.at..];
            let gap = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let next = rest[gap..].find(|c: char| !c.is_whitespace());
            next.map_or(self.text.len(), |n| self.at + gap + n)
        } else {
            let before = self[..self.at].trim_end();
            let gap = before.char_indices().rev().find(|(_, c)| c.is_whitespace());
            gap.map_or(0, |(i, c)| i + c.len_utf8())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(t: &mut Typed, words: &str) {
        words.chars().for_each(|c| _ = t.write(c, 40));
    }

    /// The words with the marked part in brackets, or a line where the cursor is.
    fn shows(t: &Typed) -> String {
        let m = t.marks();
        if m.is_empty() {
            return format!("{}|{}", &t[..m.start], &t[m.start..]);
        }
        format!("{}[{}]{}", &t[..m.start], &t[m.clone()], &t[m.end..])
    }

    #[test]
    fn everything_can_be_marked_and_replaced() {
        let mut t = Typed::default();
        all(&mut t, "tea 5");
        assert_eq!((t.write('\u{1}', 40), shows(&t).as_str()), (Did::Moved, "[tea 5]"));
        assert_eq!(t.write('\u{3}', 40), Did::Copied("tea 5".into(), false));
        all(&mut t, "x");
        assert_eq!(shows(&t), "x|");
        t.write('\u{1}', 40);
        assert_eq!(t.write('\u{18}', 40), Did::Copied("x".into(), true));
        // there's nothing to copy, and that takes nothing off the clipboard
        assert_eq!((shows(&t).as_str(), t.write('\u{3}', 40)), ("|", Did::Nothing));
        assert_eq!(t.write('\u{16}', 40), Did::Pastes);
        assert_eq!((t.insert("a\nb", 40), shows(&t).as_str()), (Did::Changed, "ab|"));
    }

    #[test]
    fn the_cursor_goes_anywhere() {
        let mut t = Typed::from("call Zoë  at 6");
        for (key, ctrl, shift, is) in [
            (LEFT, false, false, "call Zoë  at |6"),
            (LEFT, true, false, "call Zoë  |at 6"),
            (LEFT, true, true, "call [Zoë  ]at 6"),
            (RIGHT, false, false, "call Zoë  |at 6"),
            (HOME, false, false, "|call Zoë  at 6"),
            (RIGHT, true, false, "call |Zoë  at 6"),
            (RIGHT, false, true, "call [Z]oë  at 6"),
            (RIGHT, true, true, "call [Zoë  ]at 6"),
            (DELETE, false, false, "call |at 6"),
            (DELETE, false, false, "call |t 6"),
            (DELETE, true, false, "call |6"),
            (END, false, true, "call [6]"),
            (LEFT, false, false, "call |6"),
        ] {
            assert_ne!(t.press(key, ctrl, shift), Did::Nothing);
            assert_eq!(shows(&t), is);
        }
        all(&mut t, "at ");
        assert_eq!(shows(&t), "call at |6");
        t.write('\u{7f}', 40);
        t.write('\u{8}', 40);
        assert_eq!(shows(&t), "call|6");
        // nothing typed, so the page can have them
        assert_eq!(Typed::default().press(HOME, false, false), Did::Nothing);
        assert_eq!(t.press(0x26, false, false), Did::Nothing);
    }

    #[test]
    fn steps_can_be_taken_back() {
        let mut t = Typed::default();
        all(&mut t, "tea 5\u{1}\u{8}");
        assert_eq!(shows(&t), "|");
        for is in ["tea 5|", "tea|", "|"] {
            assert_eq!((t.write('\u{1a}', 40), shows(&t).as_str()), (Did::Changed, is));
        }
        assert_eq!(t.write('\u{1a}', 40), Did::Nothing);
        t.write('\u{19}', 40);
        assert_eq!(shows(&t), "tea|");
        // something new, so there's nothing left to do again
        all(&mut t, "m");
        assert_eq!((t.write('\u{19}', 40), shows(&t).as_str()), (Did::Nothing, "team|"));
        assert!(t.has_steps());
        t.settle();
        assert_eq!((t.has_steps(), t.write('\u{1a}', 40)), (false, Did::Nothing));
    }

    #[test]
    fn only_so_much_fits() {
        let mut t = Typed::from("abc");
        assert_eq!((t.write('d', 3), t.insert("de", 4)), (Did::Nothing, Did::Changed));
        assert_eq!(shows(&t), "abcd|");
        // what's marked makes room
        t.write('\u{1}', 4);
        t.insert("vwxyz", 4);
        assert_eq!(shows(&t), "vwxy|");
        let t = Typed::marked("Profile 1".into());
        assert_eq!((shows(&t).as_str(), t.face() == t), ("[Profile 1]", true));
    }
}
