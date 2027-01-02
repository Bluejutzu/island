//! Asks Windows every second for the notifications of other apps, and takes them off there.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use island::pc::apps;
use island::pc::inbox::Missed;
use island::pc::toasts::{Seen, Toast};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus as Access,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, ToastNotificationManager, ToastNotificationMode,
    UserNotification,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

use crate::win::music::media;

// Windows only tells apps from the Store by itself when there's a new one
const LOOKS: Duration = Duration::from_secs(1);

pub enum News {
    /// Whether Windows doesn't let the island see them.
    Refused(bool),
    /// Someone who sent one before: what people call it, and Windows' name.
    From(String, String),
    New(Toast),
    /// Everything Windows has right now.
    All(Vec<Missed>),
}

/// Reads them for as long as it's there.
pub struct Reader {
    news: Receiver<News>,
    /// Those to take off.
    off: Sender<Vec<u32>>,
}

impl Reader {
    pub fn start() -> Self {
        let (tell, news) = channel();
        let (off, seen) = channel();
        std::thread::spawn(move || watch(&tell, &seen));
        Self { news, off }
    }

    pub fn news(&self) -> impl Iterator<Item = News> {
        self.news.try_iter()
    }

    /// They're gone in Windows as well then.
    pub fn take_off(&self, ids: Vec<u32>) {
        let _ = self.off.send(ids);
    }
}

fn watch(tell: &Sender<News>, seen_there: &Receiver<Vec<u32>>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (mut seen, mut there) = (Seen::default(), Vec::new());
    let (mut refused, mut asked) = (false, false);
    loop {
        let allowed = may_look(&mut asked).unwrap_or(false);
        if refused == allowed {
            refused = !allowed;
            let _ = tell.send(News::Refused(refused));
        }
        if allowed {
            let _ = look(&mut seen, &mut there, tell);
        }
        match seen_there.recv_timeout(LOOKS) {
            Ok(ids) => take_off(&ids),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Someone can change that in Windows at any time. It only asks them once.
fn may_look(asked: &mut bool) -> Result<bool> {
    let listener = UserNotificationListener::Current()?;
    let mut access = listener.GetAccessStatus()?;
    if access == Access::Unspecified && !std::mem::replace(asked, true) {
        access = listener.RequestAccessAsync()?.join()?;
    }
    Ok(access == Access::Allowed)
}

fn take_off(ids: &[u32]) {
    let Ok(listener) = UserNotificationListener::Current() else { return };
    for id in ids {
        // someone may have done that in Windows already
        let _ = listener.RemoveNotification(*id);
    }
}

fn look(seen: &mut Seen, there: &mut Vec<u32>, tell: &Sender<News>) -> Result<()> {
    let listener = UserNotificationListener::Current()?;
    let all = media::wait(listener.GetNotificationsAsync(NotificationKinds::Toast)?)?;
    let all: Vec<_> = all.into_iter().filter_map(|n| Some((n.Id().ok()?, n))).collect();
    let first = seen.is_empty();
    let ids: Vec<_> = all.iter().map(|(id, _)| *id).collect();
    if first || *there != ids {
        let _ = tell.send(News::All(all.iter().filter_map(|(id, n)| missed(*id, n)).collect()));
        there.clone_from(&ids);
    }
    let new = seen.look(ids);
    let quiet = !new.is_empty() && is_quiet();
    for (id, n) in &all {
        let is_new = new.contains(id);
        if !first && !is_new {
            continue;
        }
        let Some((name, app)) = sender(n) else { continue };
        let _ = tell.send(if is_new && !quiet {
            News::New(Toast { app, name, lines: lines(n).unwrap_or_default() })
        } else {
            News::From(name, app)
        });
    }
    Ok(())
}

fn missed(id: u32, n: &UserNotification) -> Option<Missed> {
    let (name, app) = sender(n)?;
    // since 1601, in steps of 100 nanoseconds
    let at = n.CreationTime().map_or(0, |t| t.universal_time / 10_000_000 - 11_644_473_600);
    Some(Missed { id, toast: Toast { app, name, lines: lines(n).unwrap_or_default() }, at })
}

/// Do Not Disturb is on. Older versions of Windows don't say.
fn is_quiet() -> bool {
    let mode = ToastNotificationManager::GetDefault().and_then(|m| m.NotificationMode());
    mode.is_ok_and(|m| m != ToastNotificationMode::Unrestricted)
}

fn sender(n: &UserNotification) -> Option<(String, String)> {
    let info = n.AppInfo().ok()?;
    let app = info.AppUserModelId().map(|a| a.to_string_lossy()).unwrap_or_default();
    let name = info.DisplayInfo().and_then(|d| d.DisplayName());
    let name = name.map(|n| n.to_string_lossy()).unwrap_or_default();
    let name = if name.trim().is_empty() { apps::name(&app) } else { name };
    // that's what's between two of them in the settings
    let name = name.replace(';', ",").trim().to_string();
    (!name.is_empty()).then_some((name, app))
}

fn lines(n: &UserNotification) -> Result<Vec<String>> {
    let kind = KnownNotificationBindings::ToastGeneric()?;
    let texts = n.Notification()?.Visual()?.GetBinding(&kind)?.GetTextElements()?;
    texts.into_iter().map(|t| Ok(t.Text()?.to_string_lossy())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Says only how many there are, as what's in them is nobody's business.
    #[test]
    #[ignore]
    fn reads_what_is_there() {
        let reader = Reader::start();
        std::thread::sleep(Duration::from_secs(3));
        let (mut from, mut new, mut left, mut refused) = (0, 0, 0, false);
        for n in reader.news() {
            match n {
                News::Refused(r) => refused = r,
                News::From(..) => from += 1,
                News::New(_) => new += 1,
                News::All(all) => left = all.len(),
            }
        }
        println!(
            "refused: {refused}, there before: {from}, new: {new}, on the list: {left}, quiet: {}",
            is_quiet()
        );
    }
}
