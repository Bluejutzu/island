//! A backup: what the island saved, in one file that a recovery key or a passkey opens.
//! What's in front of the locked part only says which passkey fits.

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const FIRST: &str = "island backup 1";
const PASSKEY: &str = "passkey ";
/// What a passkey finds in the cloud, where nobody knows the recovery key yet.
const FINDS: &str = "island key 1";
/// No zero next to an O, and no one next to an I.
const SIGNS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// More than anyone has, so a broken file doesn't fill up the memory.
const MOST: u64 = 2_000_000_000;

/// What opens every backup.
pub type Key = [u8; 20];

/// The key as someone keeps it: eight times four signs.
pub fn write_key(key: &Key) -> String {
    let mut out = String::new();
    for (i, part) in key.chunks(5).enumerate() {
        let n = part.iter().fold(0u64, |n, b| n << 8 | *b as u64);
        for j in 0..8 {
            if j == 4 || (i > 0 && j == 0) {
                out.push('-');
            }
            out.push(SIGNS[(n >> (35 - 5 * j) & 31) as usize] as char);
        }
    }
    out
}

/// The same back, also if someone typed it off a piece of paper.
pub fn read_key(text: &str) -> Option<Key> {
    let mut all = Vec::new();
    for c in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        all.push(SIGNS.iter().position(|s| *s as char == c)? as u64);
    }
    if all.len() != 32 {
        return None;
    }
    let mut key = Key::default();
    for (to, part) in key.chunks_mut(5).zip(all.chunks(8)) {
        let n = part.iter().fold(0, |n, v| n << 5 | v);
        to.copy_from_slice(&n.to_be_bytes()[3..]);
    }
    Some(key)
}

/// A passkey that opens backups too, and the key locked with what only it knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Passkey {
    pub id: Vec<u8>,
    pub key: Vec<u8>,
    /// Where the cloud has that for it, locked with the key. Empty if it isn't known.
    pub door: Vec<u8>,
}

impl Passkey {
    pub fn write(&self) -> String {
        let hex = |all: &[u8]| all.iter().map(|b| format!("{b:02x}")).collect::<String>();
        format!("{PASSKEY}{} {} {}", hex(&self.id), hex(&self.key), hex(&self.door))
    }

    pub fn read(line: &str) -> Option<Self> {
        let hex = |text: &str| {
            let (pairs, rest) = text.as_bytes().as_chunks::<2>();
            let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
            let all = pairs.iter().map(|[a, b]| Some(digit(*a)? << 4 | digit(*b)?));
            all.collect::<Option<Vec<_>>>().filter(|a| rest.is_empty() && !a.is_empty())
        };
        let mut all = line.strip_prefix(PASSKEY)?.split(' ');
        let (id, key) = (hex(all.next()?)?, hex(all.next()?)?);
        let door = all.next().and_then(hex).unwrap_or_default();
        Some(Self { id, key, door })
    }

    /// The same as a file of its own.
    pub fn alone(&self) -> Vec<u8> {
        format!("{FINDS}\n{}\n", self.write()).into_bytes()
    }

    pub fn read_alone(file: &[u8]) -> Option<Self> {
        let mut lines = str::from_utf8(file).ok()?.lines();
        (lines.next()? == FINDS).then(|| lines.find_map(Self::read))?
    }
}

/// The whole file around what's locked.
pub fn wrap(passkey: Option<&Passkey>, locked: &[u8]) -> Vec<u8> {
    let line = passkey.map_or(String::new(), |p| p.write() + "\n");
    [format!("{FIRST}\n{line}\n").as_bytes(), locked].concat()
}

/// Both of them again, or nothing if it isn't a backup.
pub fn unwrap(file: &[u8]) -> Option<(Option<Passkey>, &[u8])> {
    let end = file.windows(2).position(|w| w == b"\n\n")?;
    let mut lines = str::from_utf8(&file[..end]).ok()?.lines();
    (lines.next()? == FIRST).then_some(())?;
    Some((lines.find_map(Passkey::read), &file[end + 2..]))
}

/// What's in it, before it's locked. Each has a name.
pub type Files = Vec<(String, Vec<u8>)>;

pub fn pack(files: &Files) -> Option<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, what) in files {
        zip.start_file(name.as_str(), SimpleFileOptions::default()).ok()?;
        zip.write_all(what).ok()?;
    }
    Some(zip.finish().ok()?.into_inner())
}

pub fn unpack(all: &[u8]) -> Option<Files> {
    let mut zip = ZipArchive::new(Cursor::new(all)).ok()?;
    let mut left = MOST;
    (0..zip.len())
        .map(|i| {
            let file = zip.by_index(i).ok()?;
            let (name, mut what) = (file.name().ok()?.into_owned(), Vec::new());
            file.take(left + 1).read_to_end(&mut what).ok()?;
            left = left.checked_sub(what.len() as u64)?;
            Some((name, what))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_survives_paper() {
        let key: Key = std::array::from_fn(|i| (i * 37 + 11) as u8);
        let text = write_key(&key);
        assert_eq!((text.len(), text.matches('-').count()), (39, 7));
        assert_eq!(read_key(&text), Some(key));
        assert_eq!(read_key(&format!(" {}\r\n", text.to_lowercase().replace('-', " "))), Some(key));
        assert_eq!(read_key(&"O".repeat(32)), Some(Key::default()));
        assert_eq!(read_key(&"il1L".repeat(8)), read_key(&"1".repeat(32)));
        for bad in ["", "hello", &text[1..], &format!("{text}0"), &text.replace('-', "u")] {
            assert_eq!(read_key(bad), None, "{bad}");
        }
        assert_eq!(read_key(&write_key(&[255; 20])), Some([255; 20]));
    }

    #[test]
    fn a_file_says_which_passkey_fits() {
        let passkey = Passkey { id: vec![1, 171, 0], key: vec![9; 48], door: vec![3; 40] };
        assert_eq!(Passkey::read_alone(&passkey.alone()).as_ref(), Some(&passkey));
        assert_eq!(Passkey::read_alone(&wrap(Some(&passkey), b"")), None);
        let without = Passkey { door: Vec::new(), ..passkey.clone() };
        assert_eq!(Passkey::read(&without.write()), Some(without.clone()));
        assert_eq!(Passkey::read(without.write().trim_end()), Some(without));
        let locked = b"\n\nanything \xff";
        for p in [None, Some(passkey)] {
            let file = wrap(p.as_ref(), locked);
            assert_eq!(unwrap(&file), Some((p, &locked[..])));
        }
        for bad in [&b""[..], b"island-look look=edge", b"island backup 2\n\nx", b"\xff\n\n"] {
            assert_eq!(unwrap(bad), None);
        }
        for bad in ["passkey", "passkey ab", "passkey abc ab", "passkey  ab", "passkey gg ab"] {
            assert_eq!(Passkey::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_goes_in_comes_out() {
        let files = vec![
            ("settings.txt".to_owned(), b"bounce = 0.10".repeat(500)),
            ("voices/1f.locked".to_owned(), vec![0, 255, 7]),
        ];
        let all = pack(&files).unwrap();
        assert!(all.len() < 1000);
        assert_eq!(unpack(&all), Some(files));
        assert_eq!(unpack(b"no zip"), None);
    }
}
