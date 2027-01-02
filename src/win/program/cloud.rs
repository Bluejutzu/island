//! Our own cloud. It keeps one backup for each recovery key, and can't open any of them.

use windows::core::HSTRING;

use super::update;

const HOME: &str = "https://cloud.islandapp.dev/v1/";
/// The same number is in cloud/src/index.ts.
pub const MOST: usize = 20_000_000;

/// The number it answers with, and what it says. `None` if it can't be reached.
pub type Said = Option<(u32, Vec<u8>)>;

/// Who keeps them, so the tests can do that themselves.
pub trait Cloud {
    /// `door` is the secret someone gets in with. `only` is a header with a condition.
    fn ask(&self, how: &str, page: &str, door: &str, only: &str, what: &[u8]) -> Said;
}

pub struct Ours;

impl Cloud for Ours {
    fn ask(&self, how: &str, page: &str, door: &str, only: &str, what: &[u8]) -> Said {
        let headers = format!("Authorization: Bearer {door}\r\n{only}");
        let how = HSTRING::from(how);
        let how = windows::core::PCWSTR(how.as_ptr());
        update::send(how, &format!("{HOME}{page}"), &headers, what, MOST, |_| {}).ok()
    }
}

/// A secret made from another one, which nobody finds out from this one.
pub fn door(what_for: &str, secret: &[u8]) -> Option<String> {
    let hash = update::sha256(&[what_for.as_bytes(), b"\n", secret].concat())?;
    Some(hash.iter().map(|b| format!("{b:02x}")).collect())
}
