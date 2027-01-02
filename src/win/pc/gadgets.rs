//! Looks up what Windows knows about Bluetooth devices now and then.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use island::pc::gadgets::{Entry, Gadget, join};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPKEY_NAME, DEVPROPTYPE};
use windows::Win32::Foundation::{DEVPROPKEY, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{GUID, HSTRING};

use crate::win::draw::window::GADGET_MESSAGE;
use crate::win::from_wide;

const BATTERY: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const CONNECTED: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };

const OFTEN: Duration = Duration::from_secs(8);
/// On a PC without any.
const RARELY: Duration = Duration::from_secs(90);

/// The window gets a `GADGET_MESSAGE` when the list changed.
pub fn start(window: HWND) -> Receiver<Vec<Gadget>> {
    let (tell, news) = channel();
    let window = window.0 as isize;
    std::thread::spawn(move || {
        let mut last = Vec::new();
        loop {
            let entries = entries();
            let now = join(&entries);
            if now != last {
                last = now.clone();
                if tell.send(now).is_err() {
                    return;
                }
                let window = HWND(window as *mut _);
                let _ = unsafe { PostMessageW(Some(window), GADGET_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
            std::thread::sleep(if entries.is_empty() { RARELY } else { OFTEN });
        }
    });
    news
}

fn entries() -> Vec<Entry> {
    let mut list = Vec::new();
    for kind in ["BTHENUM", "BTHLE", "BTHLEDEVICE", "BTHHFENUM"] {
        let kind = HSTRING::from(kind);
        let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
        let mut size = 0;
        let ids = unsafe {
            if CM_Get_Device_ID_List_SizeW(&mut size, &kind, flags) != CR_SUCCESS {
                continue;
            }
            let mut ids = vec![0u16; size as usize];
            if CM_Get_Device_ID_ListW(&kind, &mut ids, flags) != CR_SUCCESS {
                continue;
            }
            ids
        };
        list.extend(ids.split(|c| *c == 0).filter(|id| !id.is_empty()).filter_map(entry));
    }
    list
}

fn entry(id: &[u16]) -> Option<Entry> {
    let id = String::from_utf16_lossy(id);
    let mut node = 0;
    let name = HSTRING::from(id.as_str());
    let found = unsafe { CM_Locate_DevNodeW(&mut node, &name, CM_LOCATE_DEVNODE_NORMAL) };
    if found != CR_SUCCESS {
        return None;
    }
    let read = |key: &DEVPROPKEY| {
        let mut out = [0u16; 256];
        let (mut kind, mut size) = (DEVPROPTYPE::default(), size_of_val(&out) as u32);
        let to = Some(out.as_mut_ptr().cast());
        let done = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, to, &mut size, 0) };
        (done == CR_SUCCESS && size > 0).then_some(out)
    };
    let byte = |v: [u16; 256]| v[0] as u8;
    Some(Entry {
        name: read(&DEVPKEY_NAME).map(|v| from_wide(&v)).unwrap_or_default(),
        percent: read(&BATTERY).map(byte),
        // Windows writes true as 255
        connected: read(&CONNECTED).map(|v| byte(v) != 0),
        id,
    })
}
