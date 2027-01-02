//! Puts files and folders into a zip. They're only read, and stay as they are.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use zip::write::SimpleFileOptions;
use zip::{DateTime, ZipWriter};

/// From here on a zip needs longer numbers, which it has to know beforehand.
const LARGE: u64 = 4_000_000_000;

/// Year, month, day, hour, minute and second on the clock on the wall.
pub type Wall = [u16; 6];

/// What a zip with only this is called.
pub fn name(path: &Path, folder: bool) -> String {
    let part = if folder { path.file_name() } else { path.file_stem() };
    let name = part.map_or_else(|| plain(path), |n| n.to_string_lossy().into());
    format!("{name}.zip")
}

/// A drive has no name but its letter, and that's no good in a zip with its colon.
fn plain(path: &Path) -> String {
    crate::desk::shelf::name(path).replace([':', '\\', '/'], "")
}

/// What each is called in there. Two from different folders can have the same name.
fn names(files: &[PathBuf]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for file in files {
        let whole = plain(file);
        let (start, end) = match whole.rfind('.') {
            Some(at) if at > 0 => whole.split_at(at),
            _ => (whole.as_str(), ""),
        };
        let taken = |n: &String| all.iter().any(|a| a.to_lowercase() == n.to_lowercase());
        let more = (2..).map(|i| format!("{start} ({i}){end}"));
        let free = std::iter::once(whole.clone()).chain(more).find(|n| !taken(n));
        all.extend(free);
    }
    all
}

/// Makes a new zip. If one of them can't be read, there's no point in the rest.
pub fn pack(
    files: &[PathBuf],
    into: &Path,
    wall: impl Fn(SystemTime) -> Option<Wall>,
) -> io::Result<()> {
    let mut zip = ZipWriter::new(BufWriter::new(File::create_new(into)?));
    for (name, file) in names(files).iter().zip(files) {
        add(&mut zip, file, name, &wall)?;
    }
    zip.finish()?.flush()
}

fn add<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    path: &Path,
    name: &str,
    wall: &impl Fn(SystemTime) -> Option<Wall>,
) -> io::Result<()> {
    let about = fs::metadata(path)?;
    let at = about.modified().ok().and_then(wall).and_then(|[y, m, d, h, min, s]| {
        DateTime::from_date_and_time(y, m as u8, d as u8, h as u8, min as u8, s as u8).ok()
    });
    let how = SimpleFileOptions::default()
        .last_modified_time(at.unwrap_or_default())
        .large_file(about.len() > LARGE);
    if about.is_dir() {
        zip.add_directory(name, how)?;
        let mut inside = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
        inside.sort_by_key(|e| e.file_name());
        for e in inside {
            // a link to a folder can lead back to the one it's in
            if e.file_type()?.is_symlink() && e.path().is_dir() {
                continue;
            }
            let name = format!("{name}/{}", e.file_name().to_string_lossy());
            add(zip, &e.path(), &name, wall)?;
        }
        return Ok(());
    }
    zip.start_file(name, how)?;
    // no further than it was long, or a log that's written to would never end
    io::copy(&mut File::open(path)?.take(about.len()), zip)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_with_one_name_both_fit() {
        let files = ["a/x.png", "b/X.PNG", "c/x.png", "d/.env", "e/.env", "f/read me"];
        let all = names(&files.map(PathBuf::from));
        assert_eq!(all, ["x.png", "X (2).PNG", "x (3).png", ".env", ".env (2)", "read me"]);
        let one = |p: &str, folder| name(Path::new(p), folder);
        assert_eq!(one("a/photo.old.png", false), "photo.old.zip");
        assert_eq!(one("a/photo.old", true), "photo.old.zip");
    }

    #[test]
    fn what_goes_in_comes_out_again() {
        let folder = std::env::temp_dir().join(format!("island-zips-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for inner in ["a/Ordner ü/leer", "b"] {
            fs::create_dir_all(folder.join(inner)).unwrap();
        }
        let long = "again and again ".repeat(9000);
        let put = |name: &str, text: &str| {
            fs::write(folder.join(name), text).unwrap();
            folder.join(name)
        };
        let files = [
            put("a/Größe 日本 😀.txt", &long),
            put("b/Größe 日本 😀.txt", "another"),
            folder.join("a/Ordner ü"),
        ];
        put("a/Ordner ü/é.txt", "inside");
        let into = folder.join("all.zip");
        pack(&files, &into, |_| Some([2026, 12, 24, 18, 30, 12])).unwrap();

        let mut zip = zip::ZipArchive::new(File::open(&into).unwrap()).unwrap();
        let mut found = Vec::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let at = f.last_modified().unwrap();
            assert_eq!((at.year(), at.day(), at.minute()), (2026, 24, 30));
            let mut text = String::new();
            f.read_to_string(&mut text).unwrap();
            found.push((f.name().unwrap().into_owned(), text));
        }
        let want = [
            ("Größe 日本 😀.txt", long.as_str()),
            ("Größe 日本 😀 (2).txt", "another"),
            ("Ordner ü/", ""),
            ("Ordner ü/leer/", ""),
            ("Ordner ü/é.txt", "inside"),
        ];
        let found: Vec<_> = found.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        assert_eq!(found, want);
        assert!(fs::metadata(&into).unwrap().len() < 3000);
        assert_eq!(fs::read_to_string(&files[0]).unwrap(), long);

        // never over another, and not without all of them
        assert!(pack(&files, &into, |_| None).is_err());
        let gone = [folder.join("gone.txt")];
        assert!(pack(&gone, &folder.join("new.zip"), |_| None).is_err());
        let _ = fs::remove_dir_all(folder);
    }
}
