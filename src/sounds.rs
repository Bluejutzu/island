//! Turns one of Windows' own sounds into what the island plays: as loud as someone
//! likes, and if it goes on for a while, softly at first.

/// How long a timer is heard, in seconds.
pub const LONG: f32 = 30.0;
/// From the start of one chime to the next.
pub const APART: f32 = 4.0;
/// What goes on for a while starts this loud, and takes so many seconds for the rest.
const SOFT: f32 = 0.25;
const RISES: f32 = 9.0;

/// Where the samples are in a file of 16 bits each: how many of them there are in a
/// second on all channels, how many channels, and which bytes.
fn samples(wav: &[u8]) -> Option<(usize, usize, std::ops::Range<usize>)> {
    let word = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format) = (12, None);
    loop {
        let (name, size) = (wav.get(at..at + 4)?, long(at + 4)? as usize);
        let from = at + 8;
        if name == b"fmt " {
            let (kind, channels, rate) = (word(from)?, word(from + 2)?, long(from + 4)?);
            if kind != 1 || word(from + 14)? != 16 || channels == 0 || rate == 0 {
                return None;
            }
            format = Some((rate as usize * channels as usize, channels as usize));
        } else if name == b"data" {
            let (rate, channels) = format?;
            let to = from.saturating_add(size).min(wav.len());
            return Some((rate, channels, from..from + (to - from) / 2 * 2));
        }
        // each of them starts at an even place
        at = from.checked_add(size)?.checked_add(size % 2)?;
    }
}

/// The same file, `loud` from 0 to 1 as it sounds. With `every`, it starts again after so
/// many seconds, for as long as a timer is heard.
pub fn render(wav: &[u8], loud: f32, every: Option<f32>) -> Option<Vec<u8>> {
    let (rate, channels, _) = samples(wav)?;
    let once = said(wav)?;
    let whole = |seconds: f32| (seconds * rate as f32) as usize / channels * channels;
    let (apart, long) = match every {
        Some(s) => (whole(s).max(once.len()).max(channels), whole(LONG)),
        None => (once.len().max(1), once.len()),
    };
    // twice as loud to the ear is far more than twice as much
    let loud = loud.clamp(0.0, 1.0).powi(2);
    let sample = |i: usize| {
        let rise = match every {
            Some(_) => SOFT + (1.0 - SOFT) * (i as f32 / rate as f32 / RISES).min(1.0),
            None => 1.0,
        };
        let s = once.get(i % apart).copied().unwrap_or(0);
        (s as f32 * loud * rise) as i16
    };
    let all: Vec<_> = (0..long).map(sample).collect();
    Some(file(&all, channels as u16, (rate / channels) as u32))
}

/// What was said, in a voice note of the island's own.
pub fn said(wav: &[u8]) -> Option<Vec<i16>> {
    let (_, _, all) = samples(wav)?;
    Some(wav[all].as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)).collect())
}

/// A file of these samples, so many each `second` on every channel.
pub fn file(all: &[i16], channels: u16, second: u32) -> Vec<u8> {
    let size = all.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + all.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(second.to_le_bytes());
    out.extend((second * channels as u32 * 2).to_le_bytes());
    out.extend((channels * 2).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(all.iter().flat_map(|s| s.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tenth of a second on two channels, with something else in front.
    fn wav(high: i16) -> Vec<u8> {
        let mut w = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0".to_vec();
        w.extend([1, 0, 2, 0]);
        w.extend(1000u32.to_le_bytes());
        w.extend(4000u32.to_le_bytes());
        w.extend([4, 0, 16, 0]);
        w.extend(b"data");
        w.extend(400u32.to_le_bytes());
        (0..200).for_each(|_| w.extend(high.to_le_bytes()));
        w
    }

    fn read(w: &[u8]) -> Vec<i16> {
        let (rate, channels, all) = samples(w).unwrap();
        assert_eq!((rate, channels), (2000, 2));
        w[all].as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)).collect()
    }

    #[test]
    fn it_is_as_loud_as_one_likes() {
        let same = |loud| read(&render(&wav(20_000), loud, None).unwrap());
        assert_eq!(same(1.0), [20_000; 200]);
        assert_eq!(same(0.5), [5_000; 200]);
        assert_eq!(same(0.0), [0; 200]);
        assert_eq!(same(9.0)[0], 20_000);
    }

    #[test]
    fn what_goes_on_starts_softly() {
        let all = read(&render(&wav(20_000), 1.0, Some(APART)).unwrap());
        assert_eq!(all.len(), 60_000);
        assert_eq!((all[0], all[200], all[7_999]), (5_000, 0, 0));
        assert!(all[8_000] > 9_000 && all[8_000] < 13_000);
        assert_eq!(all[40_000], 20_000);
        // the alarm follows right on itself
        let all = read(&render(&wav(20_000), 1.0, Some(0.0)).unwrap());
        assert!(all.iter().all(|s| *s >= 5_000) && all[59_999] == 20_000);
    }

    #[test]
    fn a_voice_is_a_file_as_well() {
        let wav = file(&[1, -2, 300], 1, 16_000);
        assert_eq!(samples(&wav), Some((16_000, 1, 44..50)));
        assert_eq!(wav[4..8], (wav.len() as u32 - 8).to_le_bytes());
        assert_eq!(said(&wav), Some(vec![1, -2, 300]));
        assert_eq!(render(&wav, 1.0, None), Some(wav));
    }

    #[test]
    fn other_files_are_left_alone() {
        assert_eq!(render(b"", 1.0, None), None);
        assert_eq!(render(b"RIFF\0\0\0\0WAVEdata\x04\0\0\0abcd", 1.0, None), None);
        let mut w = wav(9);
        w[32] = 3;
        assert_eq!(render(&w, 1.0, None), None);
        w.truncate(40);
        assert_eq!(render(&w, 1.0, None), None);
    }
}
