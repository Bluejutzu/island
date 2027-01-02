//! Locks what's personal, so that only this Windows account can read it again.

use std::sync::OnceLock;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::core::PCWSTR;

use super::update::sha256;

/// `N` numbers nobody can guess.
pub fn random<const N: usize>() -> Option<[u8; N]> {
    let mut out = [0; N];
    let how = BCRYPT_USE_SYSTEM_PREFERRED_RNG;
    unsafe { BCryptGenRandom(None, &mut out, how) }.is_ok().then_some(out)
}

/// Only this account on this PC can read it again. Good for a key, but slow for more.
pub fn lock(what: &[u8], open: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: what.len() as u32, pbData: what.as_ptr() as *mut _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    let quiet = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe {
        if open {
            CryptUnprotectData(&from, None, None, None, None, quiet, &mut to).ok()?;
        } else {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, quiet, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(out)
    }
}

/// The key of whatever is sealed while the island runs, and how it's locked.
static KEY: OnceLock<([u8; 32], Vec<u8>)> = OnceLock::new();
const NONCE: usize = 12;
const TAG: usize = 16;

/// The same for anything longer: the locked key comes first, how long that is before it,
/// and then what was sealed with it.
pub fn seal(what: &[u8]) -> Option<Vec<u8>> {
    if KEY.get().is_none() {
        let key = random()?;
        let _ = KEY.set((key, lock(&key, false)?));
    }
    let (key, locked) = KEY.get()?;
    let (mut nonce, mut tag) = (random::<NONCE>()?, [0; TAG]);
    let sealed = aes(key, &mut nonce, &mut tag, what, false)?;
    let long = (locked.len() as u16).to_le_bytes();
    Some([&long[..], locked, &nonce, &tag, &sealed].concat())
}

/// What was sealed, unless someone else did that or changed it.
pub fn unseal(all: &[u8]) -> Option<Vec<u8>> {
    let (long, rest) = all.split_first_chunk()?;
    let (locked, rest) = rest.split_at_checked(u16::from_le_bytes(*long) as usize)?;
    let (nonce, rest) = rest.split_first_chunk::<NONCE>()?;
    let (tag, sealed) = rest.split_first_chunk::<TAG>()?;
    aes(&lock(locked, true)?, &mut nonce.clone(), &mut tag.clone(), sealed, true)
}

/// Locks it with a secret that isn't from this PC, so another one can open it. `what_for`
/// keeps what's locked with the same secret apart.
pub fn seal_with(what_for: &str, secret: &[u8], what: &[u8]) -> Option<Vec<u8>> {
    let key = sha256(&[what_for.as_bytes(), b"\0", secret].concat())?;
    let (mut nonce, mut tag) = (random::<NONCE>()?, [0; TAG]);
    let sealed = aes(&key, &mut nonce, &mut tag, what, false)?;
    Some([&nonce[..], &tag, &sealed].concat())
}

pub fn unseal_with(what_for: &str, secret: &[u8], all: &[u8]) -> Option<Vec<u8>> {
    let key = sha256(&[what_for.as_bytes(), b"\0", secret].concat())?;
    let (nonce, rest) = all.split_first_chunk::<NONCE>()?;
    let (tag, sealed) = rest.split_first_chunk::<TAG>()?;
    aes(&key, &mut nonce.clone(), &mut tag.clone(), sealed, true)
}

/// AES-GCM, which also notices when something was changed.
fn aes(
    key: &[u8],
    nonce: &mut [u8; NONCE],
    tag: &mut [u8; TAG],
    from: &[u8],
    open: bool,
) -> Option<Vec<u8>> {
    let with = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
        pbNonce: nonce.as_mut_ptr(),
        cbNonce: NONCE as u32,
        pbTag: tag.as_mut_ptr(),
        cbTag: TAG as u32,
        ..Default::default()
    };
    let with = Some((&raw const with).cast());
    let (mut to, mut long, none) = (vec![0; from.len()], 0, BCRYPT_FLAGS::default());
    let mut own = BCRYPT_KEY_HANDLE::default();
    unsafe {
        BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut own, None, key, 0).ok().ok()?;
        let how = if open {
            BCryptDecrypt(own, Some(from), with, None, Some(&mut to), &mut long, none)
        } else {
            BCryptEncrypt(own, Some(from), with, None, Some(&mut to), &mut long, none)
        };
        let _ = BCryptDestroyKey(own);
        how.is_ok().then_some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_account_can_read_it() {
        let secret = b"0123456789abcdef0123456789abcdef\nrefresh";
        let locked = lock(secret, false).unwrap();
        assert!(!locked.windows(7).any(|w| w == b"refresh"));
        assert_eq!(lock(&locked, true).unwrap(), secret);
        assert_eq!(lock(b"something else", true), None);
        assert_ne!(random::<16>().unwrap(), random::<16>().unwrap());
    }

    #[test]
    fn nobody_changes_whats_sealed() {
        let words = "one song\n".repeat(200_000);
        let sealed = seal(words.as_bytes()).unwrap();
        assert!(!sealed.windows(8).any(|w| w == b"one song"));
        assert!(unseal(&sealed).unwrap() == words.as_bytes());
        // the same words look different each time
        assert!(seal(words.as_bytes()).unwrap() != sealed);
        let own = 2 + u16::from_le_bytes([sealed[0], sealed[1]]) as usize;
        for at in [0, 1, own, own + NONCE, own + NONCE + TAG, sealed.len() - 1] {
            let mut other = sealed.clone();
            other[at] ^= 1;
            assert!(unseal(&other).is_none(), "{at}");
        }
        for long in [0, 1, 2, 100, sealed.len() - 1] {
            assert!(unseal(&sealed[..long]).is_none(), "{long}");
        }
    }

    /// `cargo test --profile checks --bin island -- --ignored --nocapture how_long`
    #[test]
    #[ignore = "only tells how long it takes"]
    fn how_long_it_takes() {
        let words = vec![7; 1_300_000];
        seal(b"first").unwrap();
        let since = std::time::Instant::now();
        let all: Vec<_> = (0..50).map(|_| seal(&words).unwrap()).collect();
        println!("seals 1.3 MB in {:?}", since.elapsed() / 50);
        let since = std::time::Instant::now();
        all.iter().for_each(|a| _ = unseal(a).unwrap());
        println!("opens it in {:?}", since.elapsed() / 50);
    }
}
