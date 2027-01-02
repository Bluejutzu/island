//! The island as a package from the Microsoft Store. Windows gives those a folder of
//! their own, starts them in its own way and brings their updates.

use std::env;
use std::path::PathBuf;
use std::sync::OnceLock;

use windows::ApplicationModel::{StartupTask, StartupTaskState as State};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::core::{PWSTR, Result, h};

use crate::win::music::media::wait;

/// Its name in Windows, if this copy is one.
pub fn family() -> Option<&'static str> {
    static FAMILY: OnceLock<Option<String>> = OnceLock::new();
    let find = || {
        let mut name = [0u16; 128];
        let mut size = name.len() as u32;
        let out = Some(PWSTR(name.as_mut_ptr()));
        let found = unsafe { GetCurrentPackageFamilyName(&mut size, out) } == ERROR_SUCCESS;
        found.then(|| crate::win::from_wide(&name))
    };
    FAMILY.get_or_init(find).as_deref()
}

/// Its own folder. What a package writes elsewhere in the app data only it can see, so
/// no editor would find the settings and no other app the pictures.
pub fn folder() -> Option<PathBuf> {
    let base = PathBuf::from(env::var_os("LOCALAPPDATA")?);
    Some(base.join("Packages").join(family()?).join("LocalState"))
}

/// Its page in the Store.
pub fn page() -> String {
    format!("ms-windows-store://pdp/?PFN={}", family().unwrap_or_default())
}

/// Windows answers those elsewhere, so nothing here has to wait for itself.
fn with_task<T: Send + 'static>(
    work: impl FnOnce(StartupTask) -> Result<T> + Send + 'static,
) -> Option<Result<T>> {
    // named in store/AppxManifest.xml
    let all = move || wait(StartupTask::GetAsync(h!("Island"))?).and_then(work);
    std::thread::spawn(all).join().ok()
}

pub fn starts_with_windows() -> bool {
    let state = with_task(|t| t.State());
    matches!(state, Some(Ok(State::Enabled | State::EnabledByPolicy)))
}

/// Someone who switched it off in the Task Manager can only switch it on there or in the
/// settings of Windows, so it may still be off afterwards.
pub fn start_with_windows(on: bool) -> Result<()> {
    let change = move |t: StartupTask| {
        if on { wait(t.RequestEnableAsync()?).map(drop) } else { t.Disable() }
    };
    with_task(change).unwrap_or(Ok(()))
}
