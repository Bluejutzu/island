//! Asks Windows how busy the PC is.

use std::time::Instant;

use island::load::{Count, Load};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

pub struct Meter {
    started: Instant,
    last: Option<Count>,
    pub now: Load,
}

impl Meter {
    pub fn new() -> Self {
        Self { started: Instant::now(), last: None, now: Load::default() }
    }

    /// Looks again if it's time for that.
    pub fn look(&mut self) {
        let at = self.started.elapsed().as_secs_f64();
        if self.last.as_ref().is_some_and(|l| !l.is_old(at, self.now.net.is_some())) {
            return;
        }
        let (idle, all) = times().unwrap_or_default();
        let new = Count { at, idle, all, nets: nets() };
        let (cpu, net) = self.last.as_ref().map(|l| new.since(l)).unwrap_or_default();
        self.now = Load { cpu, memory: memory(), net };
        self.last = Some(new);
    }

    /// Nobody wants to know any more.
    pub fn rest(&mut self) {
        (self.last, self.now) = (None, Load::default());
    }
}

fn times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = Default::default();
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let whole = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    // that of the kernel has the idle time in it
    Some((whole(idle), whole(kernel) + whole(user)))
}

fn memory() -> Option<u8> {
    let mut all = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..MEMORYSTATUSEX::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut all) }.ok()?;
    Some(all.dwMemoryLoad as u8)
}

/// Only real adapters, as what goes through a VPN goes through one of those as well.
fn nets() -> Vec<(u64, u64, u64)> {
    let mut table = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return Vec::new();
        }
        let rows = &raw const (*table).Table;
        let rows = std::slice::from_raw_parts(rows.cast(), (*table).NumEntries as usize);
        let real = |r: &&windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2| {
            // the first bit is for hardware, the second for filters on top of that
            r.InterfaceAndOperStatusFlags._bitfield & 0b11 == 1
        };
        let all = rows.iter().filter(real);
        let all = all.map(|r| (r.InterfaceLuid.Value, r.InOctets, r.OutOctets)).collect();
        FreeMibTable(table.cast());
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_says_how_busy_it_is() {
        let mut m = Meter::new();
        m.look();
        assert_eq!((m.now.cpu, m.now.net), (None, None));
        assert!(m.now.memory.is_some_and(|p| (1..=100).contains(&p)));
        std::thread::sleep(std::time::Duration::from_millis(450));
        m.look();
        assert!(m.now.cpu.is_some_and(|p| p <= 100) && m.now.net.is_some());
        m.rest();
        assert_eq!(m.now, Load::default());
    }
}
