//! Talks to the island that runs for the same person on the same desktop.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_PIPE_BUSY, HANDLE};
use windows::Win32::System::Pipes::GetNamedPipeServerSessionId;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;

use crate::program::talk::{Origin, Reply, Said};

/// So whoever answers can see who's calling, but not act as them.
const IDENTIFY_ONLY: u32 = 0x0010_0000 | 0x0001_0000;

/// Which desktop this runs on.
pub fn session() -> windows::core::Result<u32> {
    let mut id = 0;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut id)? };
    Ok(id)
}

pub fn pipe(session: u32) -> String {
    format!(r"\\.\pipe\Island-{session}")
}

pub struct Call(File);

impl Call {
    /// Fails when no island is there.
    pub fn new() -> io::Result<Self> {
        let session = session()?;
        let start = Instant::now();
        let file = loop {
            let mut how = OpenOptions::new();
            how.read(true).write(true).custom_flags(IDENTIFY_ONLY);
            match how.open(pipe(session)) {
                // someone else is just calling too
                Err(e)
                    if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32)
                        && start.elapsed() < Duration::from_secs(2) =>
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
                other => break other?,
            }
        };
        // another person's program could have taken the name, and answer for you
        let mut theirs = 0;
        unsafe { GetNamedPipeServerSessionId(HANDLE(file.as_raw_handle()), &mut theirs)? };
        if theirs != session {
            return Err(io::Error::other("That isn't your island."));
        }
        Ok(Self(file))
    }

    /// Waits for the answer, however long a question takes.
    pub fn say(&mut self, said: &Said, from: &Origin) -> io::Result<Reply> {
        self.0.write_all(said.write_from(from).as_bytes())?;
        let (mut line, mut byte) = (Vec::new(), [0]);
        while self.0.read(&mut byte)? == 1 && byte[0] != b'\n' && line.len() < 100 {
            line.push(byte[0]);
        }
        Ok(Reply::read(&String::from_utf8_lossy(&line)))
    }
}
