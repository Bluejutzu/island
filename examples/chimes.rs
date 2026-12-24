//! Writes every sound of the island to a folder, to listen to.

use island::chime::{Cue, Tone, play, wav};

fn main() -> std::io::Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "chimes".into());
    std::fs::create_dir_all(&folder)?;
    for tone in Tone::ALL {
        for cue in Cue::ALL {
            let began = std::time::Instant::now();
            let file = wav(&play(cue, tone), 1.0);
            println!("{} on {}: {:.1?}", cue.word(), tone.word(), began.elapsed());
            std::fs::write(format!("{folder}/{}-{}.wav", tone.word(), cue.word()), file)?;
        }
    }
    Ok(())
}
