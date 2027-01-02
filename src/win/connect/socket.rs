//! A WebSocket, with what Windows brings for it. Whoever listens sleeps until something comes.

use std::ffi::c_void;
use std::sync::Arc;

use island::connect::feeds::is_near;
use island::music::lyrics::introduction;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, HRESULT, HSTRING, Result, w};

use crate::win::pc::others::Web;

/// More than any message needs.
const MOST: usize = 24 << 20;

/// Why there are no more messages.
#[derive(Debug, PartialEq)]
pub enum Closed {
    /// With the number the other side gave.
    By(u16),
    Lost,
}

pub struct Socket {
    line: Web,
    /// These have to stay for as long as the line does, and go after it.
    _site: Web,
    _all: Web,
}

// one may listen while another one speaks
unsafe impl Send for Socket {}
unsafe impl Sync for Socket {}

impl Socket {
    /// For an address with `ws` or `wss`.
    pub fn open(address: &str) -> Result<Arc<Self>> {
        let failed = || Error::from_hresult(E_FAIL);
        let (kind, rest) = address.split_once("://").ok_or_else(failed)?;
        let (place, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let secure = kind == "wss";
        let (host, port) = match place.split_once(':') {
            Some((host, port)) => (host, port.parse().map_err(|_| failed())?),
            None => (place, if secure { 443 } else { 80 }),
        };
        let proxy = match is_near(host) {
            true => WINHTTP_ACCESS_TYPE_NO_PROXY,
            false => WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        };
        unsafe {
            let all =
                Web::new(WinHttpOpen(&HSTRING::from(introduction(address)), proxy, None, None, 0))?;
            WinHttpSetTimeouts(all.0, 10_000, 10_000, 10_000, 15_000)?;
            let site = Web::new(WinHttpConnect(all.0, &HSTRING::from(host), port, 0))?;
            let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let none = std::ptr::null();
            let page = WinHttpOpenRequest(
                site.0,
                w!("GET"),
                &HSTRING::from(path),
                None,
                None,
                none,
                flags,
            );
            let page = Web::new(page)?;
            WinHttpSetOption(Some(page.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None)?;
            WinHttpSendRequest(page.0, None, None, 0, 0, 0)?;
            WinHttpReceiveResponse(page.0, std::ptr::null_mut())?;
            let said = page.status()?;
            if said != 101 {
                return Err(Error::new(HRESULT(said as i32), ""));
            }
            // from here on, silence is fine
            WinHttpSetOption(
                Some(page.0),
                WINHTTP_OPTION_RECEIVE_TIMEOUT,
                Some(&0u32.to_ne_bytes()),
            )?;
            let line = Web::new(WinHttpWebSocketCompleteUpgrade(page.0, None))?;
            Ok(Arc::new(Self { line, _site: site, _all: all }))
        }
    }

    pub fn send(&self, text: &str) -> bool {
        let kind = WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE;
        unsafe { WinHttpWebSocketSend(self.line.0, kind, Some(text.as_bytes())) == 0 }
    }

    /// Waits for the next one.
    pub fn hear(&self) -> std::result::Result<String, Closed> {
        let mut all = Vec::new();
        let mut part = vec![0u8; 16 << 10];
        loop {
            let (mut n, mut kind) = (0, WINHTTP_WEB_SOCKET_BUFFER_TYPE::default());
            let (to, size) = (part.as_mut_ptr().cast::<c_void>(), part.len() as u32);
            let said = unsafe { WinHttpWebSocketReceive(self.line.0, to, size, &mut n, &mut kind) };
            if said != 0 {
                return Err(Closed::Lost);
            }
            if kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
                return Err(self.why());
            }
            all.extend(&part[..n as usize]);
            if all.len() > MOST {
                return Err(Closed::Lost);
            }
            if kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE
                || kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE
            {
                return Ok(String::from_utf8_lossy(&all).into_owned());
            }
        }
    }

    fn why(&self) -> Closed {
        let (mut number, mut n) = (0u16, 0);
        let said =
            unsafe { WinHttpWebSocketQueryCloseStatus(self.line.0, &mut number, None, 0, &mut n) };
        // there may be words as well, which nobody needs
        if number == 0 && said != 0 { Closed::Lost } else { Closed::By(number) }
    }

    /// Says goodbye, so that whoever listens hears that it's over.
    pub fn leave(&self) {
        unsafe { WinHttpWebSocketShutdown(self.line.0, 1000, None, 0) };
    }
}
