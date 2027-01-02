//! Where the `island` command reaches the island. Only programs of the person
//! it runs for get through, and never those from another PC.

use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use island::program::call;
use island::program::log;
use island::program::talk::{LONGEST, Origin, Reply, Said};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, HSTRING, Result, w};

use super::crash;
use crate::win::draw::window::COMMAND_MESSAGE;
use crate::win::pc::others::{self, Caller};

/// How many can talk to it at once.
const CALLERS: u32 = 16;

pub enum News {
    /// Something was said by this caller, who waits for a reply.
    Said(Box<Said>, u64, Box<Whence>, Sender<Reply>),
    /// This caller hung up.
    Gone(u64),
}

/// Where something that was said comes from.
pub struct Whence {
    /// By its own account.
    pub origin: Origin,
    /// And by that of Windows.
    pub caller: Caller,
}

pub fn start(window: HWND) -> Receiver<News> {
    let (news, list) = channel();
    let window = window.0 as isize;
    // without it only the command is missing
    std::thread::spawn(move || listen(window, news));
    list
}

fn listen(window: isize, news: Sender<News>) -> Result<()> {
    let name = HSTRING::from(call::pipe(call::session()?));
    let mut only_me = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("D:P(A;;GA;;;OW)"),
            SDDL_REVISION_1,
            &mut only_me,
            None,
        )?;
    }
    let who = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: only_me.0,
        bInheritHandle: false.into(),
    };
    // fails if someone else already took the name
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    for caller in 0.. {
        let pipe = loop {
            let kind = PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
            let open = PIPE_ACCESS_DUPLEX | first;
            let pipe = unsafe {
                CreateNamedPipeW(&name, open, kind, CALLERS, 4096, 4096, 0, Some(&raw const who))
            };
            if !pipe.is_invalid() {
                break pipe;
            }
            let e = Error::from_thread();
            if e.code() != ERROR_PIPE_BUSY.to_hresult() {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        first = FILE_FLAGS_AND_ATTRIBUTES(0);
        let there = match unsafe { ConnectNamedPipe(pipe, None) } {
            Ok(()) => true,
            // quicker than us, or gone again already
            Err(e) => e.code() == ERROR_PIPE_CONNECTED.to_hresult(),
        };
        let mut pipe = unsafe { File::from_raw_handle(pipe.0) };
        if there {
            let news = news.clone();
            std::thread::spawn(move || {
                let tell = |n| {
                    let _ = news.send(n);
                    let window = HWND(window as *mut _);
                    let _ = unsafe {
                        PostMessageW(Some(window), COMMAND_MESSAGE, WPARAM(0), LPARAM(0))
                    };
                };
                serve(&mut pipe, caller, &tell);
                tell(News::Gone(caller));
            });
        }
    }
    Ok(())
}

/// Until they hang up or make no sense.
fn serve(pipe: &mut File, caller: u64, tell: &impl Fn(News)) -> Option<()> {
    let mut heard = Vec::new();
    let mut process = 0;
    let who = unsafe { GetNamedPipeClientProcessId(HANDLE(pipe.as_raw_handle()), &mut process) };
    // now, because later it may be gone
    let from = if who.is_ok() { others::caller(process) } else { Caller::default() };
    loop {
        let end = loop {
            if let Some(at) = heard.windows(2).position(|w| w == b"\n\n") {
                break at + 2;
            }
            let mut part = [0; 1024];
            let n = pipe.read(&mut part).ok().filter(|n| *n > 0 && heard.len() < LONGEST)?;
            heard.extend(&part[..n]);
        };
        let message: Vec<u8> = heard.drain(..end).collect();
        let message = String::from_utf8_lossy(&message);
        let Some(said) = Said::read(&message) else {
            pipe.write_all(Reply::No.write().as_bytes()).ok()?;
            return None;
        };
        if said == Said::Quit {
            // here, as the main loop may never hear of it
            crash::detail(|| log::said(&said));
        }
        let (reply, answer) = channel();
        let whence = Box::new(Whence { origin: Origin::read(&message), caller: from.clone() });
        tell(News::Said(Box::new(said), caller, whence, reply));
        let answer = loop {
            match answer.recv_timeout(Duration::from_millis(200)) {
                Ok(a) => break a,
                Err(RecvTimeoutError::Timeout) => is_there(pipe).then_some(())?,
                Err(RecvTimeoutError::Disconnected) => break Reply::No,
            }
        };
        pipe.write_all(answer.write().as_bytes()).ok()?;
    }
}

fn is_there(pipe: &File) -> bool {
    let pipe = HANDLE(pipe.as_raw_handle());
    unsafe { PeekNamedPipe(pipe, None, 0, None, None, None) }.is_ok()
}
