//! Asks Windows every second for the notifications of other apps.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use island::apps;
use island::toasts::{Seen, Toast};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus as Access,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, ToastNotificationManager, ToastNotificationMode,
    UserNotification,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

use super::media;

// Windows only tells apps from the Store by itself when there's a new one
const LOOKS: Duration = Duration::from_secs(1);

pub enum News {
    /// Whether Windows doesn't let the island see them.
    Refused(bool),
    /// Someone who sent one before: what people call it, and Windows' name.
    From(String, String),
    New(Toast),
}

/// Reads them for as long as it's there.
pub struct Reader {
    news: Receiver<News>,
    _stays: Sender<()>,
}

impl Reader {
    pub fn start() -> Self {
        let (tell, news) = channel();
        let (stays, gone) = channel();
        std::thread::spawn(move || watch(&tell, &gone));
        Self { news, _stays: stays }
    }

    pub fn news(&self) -> impl Iterator<Item = News> {
        self.news.try_iter()
    }
}

fn watch(tell: &Sender<News>, gone: &Receiver<()>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut seen = Seen::default();
    let (mut refused, mut asked) = (false, false);
    loop {
        let allowed = may_look(&mut asked).unwrap_or(false);
        if refused == allowed {
            refused = !allowed;
            let _ = tell.send(News::Refused(refused));
        }
        if allowed {
            let _ = look(&mut seen, tell);
        }
        if gone.recv_timeout(LOOKS) != Err(RecvTimeoutError::Timeout) {
            return;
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

fn look(seen: &mut Seen, tell: &Sender<News>) -> Result<()> {
    let listener = UserNotificationListener::Current()?;
    let all = media::wait(listener.GetNotificationsAsync(NotificationKinds::Toast)?)?;
    let all: Vec<_> = all.into_iter().filter_map(|n| Some((n.Id().ok()?, n))).collect();
    let first = seen.is_empty();
    let new = seen.look(all.iter().map(|(id, _)| *id).collect());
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
        let (mut from, mut new, mut refused) = (0, 0, false);
        for n in reader.news() {
            match n {
                News::Refused(r) => refused = r,
                News::From(..) => from += 1,
                News::New(_) => new += 1,
            }
        }
        println!("refused: {refused}, there before: {from}, new: {new}, quiet: {}", is_quiet());
    }
}
