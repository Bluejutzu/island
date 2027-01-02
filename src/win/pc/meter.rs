//! Asks Windows how busy the PC is.

use std::time::Instant;

use island::pc::load::{Close, Count, Load, Past, Run};
use windows::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS, SystemProcessInformation,
    SystemProcessorPerformanceInformation,
};
use windows::Win32::Foundation::{FILETIME, STATUS_INFO_LENGTH_MISMATCH};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::System::WindowsProgramming::{
    SYSTEM_PROCESS_INFORMATION, SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION,
};
use windows::core::HSTRING;

pub struct Meter {
    started: Instant,
    last: Option<Count>,
    pub now: Load,
    /// Only while its page is open.
    pub close: Close,
    /// Stays when nobody looks any more.
    pub past: Past,
}

impl Meter {
    pub fn new() -> Self {
        let (now, close, past) = Default::default();
        Self { started: Instant::now(), last: None, now, close, past }
    }

    /// Looks again if it's time for that, for the page more closely.
    pub fn look(&mut self, closely: bool) {
        let at = self.started.elapsed().as_secs_f64();
        let known = self.close.apps.first().is_some_and(|a| a.cpu.is_some());
        let known = self.now.net.is_some() && (known || !closely);
        if self.last.as_ref().is_some_and(|l| !l.is_old(at, known)) {
            return;
        }
        let (idle, all) = times().unwrap_or_default();
        let (cores, runs) = if closely { (cores(), runs()) } else { Default::default() };
        let new = Count { at, idle, all, nets: nets(), cores, runs };
        let last = self.last.as_ref();
        let (cpu, net) = last.map(|l| new.since(l)).unwrap_or_default();
        let (memory, ram) = memory().unzip();
        self.now = Load { cpu, memory, net, ram };
        if cpu.is_some() {
            self.past.add(at, self.now);
        }
        self.close = if closely {
            // after a long gap that's no more than a start
            let last = last.filter(|_| cpu.is_some());
            Close {
                cores: last.map(|l| new.cores(l)).unwrap_or_default(),
                apps: new.apps(last),
                disk: disk(),
                on: unsafe { GetTickCount64() } / 60_000,
            }
        } else {
            Close::default()
        };
        self.last = Some(new);
    }

    /// Nobody wants to know any more.
    pub fn rest(&mut self) {
        (self.last, self.now, self.close) = Default::default();
    }
}

fn times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = Default::default();
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let whole = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    // that of the kernel has the idle time in it
    Some((whole(idle), whole(kernel) + whole(user)))
}

/// In percent, and in bytes.
fn memory() -> Option<(u8, (u64, u64))> {
    let mut all = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..MEMORYSTATUSEX::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut all) }.ok()?;
    let taken = all.ullTotalPhys.saturating_sub(all.ullAvailPhys);
    Some((all.dwMemoryLoad as u8, (taken, all.ullTotalPhys)))
}

/// The drive with Windows on it.
fn disk() -> Option<(u64, u64)> {
    let drive = std::env::var("SystemDrive").unwrap_or("C:".into());
    let (mut all, mut free) = (0, 0);
    let name = HSTRING::from(format!("{drive}\\"));
    unsafe { GetDiskFreeSpaceExW(&name, None, Some(&mut all), Some(&mut free)) }.ok()?;
    (all > 0).then(|| (all.saturating_sub(free), all))
}

/// A list from Windows that says itself how long it is, and how many bytes that were.
fn list(what: SYSTEM_INFORMATION_CLASS) -> Option<(Vec<u64>, usize)> {
    // one kind only answers if whole entries of its size fit
    let whole = size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>() / 8;
    let mut room = whole * 10_000;
    for _ in 0..4 {
        let (mut all, mut long) = (vec![0u64; room], 0);
        let bytes = (room * 8) as u32;
        let said =
            unsafe { NtQuerySystemInformation(what, all.as_mut_ptr().cast(), bytes, &mut long) };
        if said.is_ok() {
            return Some((all, long as usize));
        }
        if said != STATUS_INFO_LENGTH_MISMATCH {
            return None;
        }
        room = (room * 2).max((long as usize / 8 / whole + 1) * whole);
    }
    None
}

fn cores() -> Vec<(u64, u64)> {
    type Core = SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;
    let Some((all, long)) = list(SystemProcessorPerformanceInformation) else { return Vec::new() };
    let count = long / size_of::<Core>();
    let cores = unsafe { std::slice::from_raw_parts(all.as_ptr().cast::<Core>(), count) };
    // that of the kernel has the idle time in it here as well
    cores.iter().map(|c| (c.IdleTime as u64, (c.KernelTime + c.UserTime) as u64)).collect()
}

fn runs() -> Vec<Run> {
    let Some((all, long)) = list(SystemProcessInformation) else { return Vec::new() };
    let mut out = Vec::new();
    let mut at = 0;
    while at + size_of::<SYSTEM_PROCESS_INFORMATION>() <= long {
        let p = unsafe {
            all.as_ptr().byte_add(at).cast::<SYSTEM_PROCESS_INFORMATION>().read_unaligned()
        };
        // its own memory, when it started, and its time in programs and in Windows
        let of = |i: usize| i64::from_ne_bytes(p.Reserved1[i..i + 8].try_into().unwrap());
        let id = p.UniqueProcessId.0 as usize;
        // the first stands for doing nothing
        if id != 0 && !p.ImageName.Buffer.is_null() {
            let letters = p.ImageName.Length as usize / 2;
            let name = unsafe { std::slice::from_raw_parts(p.ImageName.Buffer.0, letters) };
            let name = String::from_utf16_lossy(name);
            let name = name.strip_suffix(".exe").unwrap_or(&name).to_owned();
            let (memory, spent) = (of(0) as u64, (of(32) + of(40)) as u64);
            out.push(Run { id, born: of(24), name, spent, memory });
        }
        if p.NextEntryOffset == 0 {
            break;
        }
        at += p.NextEntryOffset as usize;
    }
    out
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
        m.look(false);
        assert_eq!((m.now.cpu, m.now.net), (None, None));
        assert!(m.now.memory.is_some_and(|p| (1..=100).contains(&p)));
        assert_eq!(m.close, Close::default());
        std::thread::sleep(std::time::Duration::from_millis(450));
        m.look(true);
        assert!(m.now.cpu.is_some_and(|p| p <= 100) && m.now.net.is_some());
        assert!(m.now.ram.is_some_and(|(taken, all)| taken > 0 && taken < all));
        assert!(m.close.disk.is_some_and(|(taken, all)| taken <= all));
        // this one didn't do anything that counts yet
        assert!(m.close.apps.iter().all(|a| a.cpu.is_none()));
        let until = Instant::now() + std::time::Duration::from_millis(450);
        while Instant::now() < until {
            std::hint::black_box(0);
        }
        m.look(true);
        let c = &m.close;
        assert_eq!(c.cores.len(), std::thread::available_parallelism().unwrap().get());
        assert!(c.cores.iter().all(|p| *p <= 100));
        let sum: f32 = c.apps.iter().filter_map(|a| a.cpu).sum();
        assert!(sum > 0.0 && sum < 101.0, "{:?}", c.apps);
        assert!(c.apps.iter().all(|a| a.memory < m.now.ram.unwrap().1), "{:?}", c.apps);
        m.rest();
        assert_eq!((m.now, &m.close), (Load::default(), &Close::default()));
        assert!(m.past.most().is_some());
    }
}
