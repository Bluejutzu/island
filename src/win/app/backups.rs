//! Backups: what the buttons for them do, and starting again with one.

use island::desk::loads;

use super::super::program::backup::{self as made, Deed, Own, Why, Worker};
use super::*;

const DAY: u64 = 24 * 60 * 60;
/// How long it waits after it didn't work.
const AGAIN: Duration = Duration::from_secs(60 * 60);

pub(super) struct Backups {
    worker: Worker,
    /// What's going on right now.
    goes: Option<Deed>,
    /// Why the last one didn't work.
    why: Option<(Deed, Why)>,
    /// Whether the key was ever copied, and whether a passkey opens them too.
    copied: bool,
    passkey: bool,
    /// One was put back with this start, and nobody has heard yet.
    restored: Option<bool>,
    /// When the cloud last had the same as this PC, in seconds since 1970, and whether another one has
    /// since.
    cloud: Option<u64>,
    taken: bool,
    /// It saves by itself right now, when it last tried to, and whether it said that it
    /// can't.
    alone: bool,
    tried: Option<Instant>,
    told: bool,
}

impl Backups {
    pub(super) fn new(window: HWND, store: &Store) -> Self {
        let folder = store.path.parent().unwrap_or(&store.path).to_path_buf();
        let worker = Worker::new(window, folder);
        let restored = store.restored;
        let mut new = Self {
            worker,
            goes: None,
            why: None,
            copied: false,
            passkey: false,
            restored,
            cloud: None,
            taken: false,
            alone: false,
            tried: None,
            told: false,
        };
        new.look(store);
        new
    }

    fn look(&mut self, store: &Store) {
        let own = store.path.parent().and_then(|f| Own::find(f).ok()?);
        self.copied = own.as_ref().is_some_and(|o| o.copied);
        self.passkey = own.as_ref().is_some_and(|o| o.passkey.is_some());
        self.cloud = own.and_then(|o| Some(o.cloud?.1));
    }
}

/// The button that began it.
fn part(what: Deed) -> Part {
    match what {
        Deed::Save => Part::Backup,
        Deed::Add => Part::Passkey,
        Deed::Restore => Part::Restore,
        Deed::Cloud => Part::Cloud,
        Deed::Fetch => Part::Fetch,
        Deed::Wipe => Part::Wipe,
    }
}

impl App {
    pub(super) fn backup_facts(&self) -> panel::BackupFacts {
        let b = &self.more.backups;
        panel::BackupFacts {
            goes: b.goes.map(part),
            why: b.why.map(|(what, why)| (part(what), why)),
            copied: b.copied,
            passkey: b.passkey,
            cloud: b
                .cloud
                .map(|at| format!("Up to date as of {}", loads::ago(unix().saturating_sub(at)))),
            taken: b.taken,
        }
    }

    pub(super) fn forget_backups(&mut self) {
        let b = &mut self.more.backups;
        (b.why, b.copied, b.passkey) = (None, false, false);
        (b.cloud, b.taken, b.tried) = (None, false, None);
    }

    /// A click on one of the buttons for it.
    pub(super) fn click_backup(&mut self, p: Part) {
        let Some(window) = self.settings_window.as_ref().map(|s| s.window) else { return };
        if self.more.backups.goes.is_some() {
            return;
        }
        self.more.backups.why = None;
        match p {
            Part::Backup => self.picker.ask(For::Backup, window),
            Part::Restore => self.picker.ask(For::Restore, window),
            Part::Cloud => {
                let b = &mut self.more.backups;
                b.worker.cloud(b.taken, unix());
                (b.goes, b.alone) = (Some(Deed::Cloud), false);
            }
            Part::Fetch => {
                let copied = others::secret(self.windows.island);
                self.more.backups.worker.fetch(copied, window, unix());
                self.more.backups.goes = Some(Deed::Fetch);
            }
            Part::Wipe => {
                // or it would be there again tomorrow
                self.change(|s| s.cloud = false);
                self.more.backups.worker.wipe();
                self.more.backups.goes = Some(Deed::Wipe);
            }
            Part::Passkey if self.more.backups.passkey => {
                let done = self.change_own(Own::take_off);
                self.went(p, done);
                if done {
                    let words = "Backups you save from now on don’t open with it";
                    self.tell_of_change(words.into(), None);
                }
            }
            Part::Passkey if !passkey::able() => {
                self.more.backups.why = Some((Deed::Add, "Windows is too old for that"));
                self.went(p, false);
            }
            Part::Passkey => {
                self.more.backups.worker.add(window);
                self.more.backups.goes = Some(Deed::Add);
            }
            _ => {
                let mut key = None;
                let island = self.windows.island;
                let done = self.change_own(|own| key = Some(own.key))
                    && key.is_some_and(|k| others::copy_secret(island, &backup::write_key(&k)))
                    && self.change_own(|own| own.copied = true);
                self.went(p, done);
                let words = match done {
                    true => "Copied. Paste it into your password manager",
                    false => "That couldn’t be copied",
                };
                self.tell_of_change(words.into(), None);
            }
        }
    }

    fn change_own(&mut self, change: impl FnOnce(&mut Own)) -> bool {
        let Some(folder) = self.store.path.parent() else { return false };
        let done = Own::of(folder).and_then(|mut own| {
            change(&mut own);
            own.keep(folder)
        });
        self.more.backups.look(&self.store);
        done.is_ok()
    }

    /// Someone picked a file for it.
    pub(super) fn picked_backup(&mut self, what: For, file: String) {
        let Some(window) = self.settings_window.as_ref().map(|s| s.window) else { return };
        let worker = &self.more.backups.worker;
        self.more.backups.goes = Some(if matches!(what, For::Backup) {
            worker.save(file.into());
            Deed::Save
        } else {
            worker.restore(file.into(), others::secret(self.windows.island), window);
            Deed::Restore
        });
    }

    pub(super) fn hear_backups(&mut self) -> Result<()> {
        for (what, how) in self.more.backups.worker.done.try_iter().collect::<Vec<_>>() {
            let first = self.more.backups.cloud.is_none();
            let b = &mut self.more.backups;
            // a daily one may have begun while someone picked a file
            if b.goes == Some(what) {
                b.goes = None;
            }
            b.look(&self.store);
            if matches!(what, Deed::Cloud | Deed::Fetch | Deed::Wipe) {
                b.taken = how == Err(made::TAKEN);
            }
            let alone = what == Deed::Cloud && std::mem::take(&mut b.alone);
            self.more.backups.why = how.err().map(|why| (what, why));
            self.went(part(what), how.is_ok());
            if let Err(why) = how {
                // the internet comes back by itself
                if alone
                    && why != made::AWAY
                    && !std::mem::replace(&mut self.more.backups.told, true)
                {
                    let words = "The island can’t save to the cloud, look at its settings";
                    self.say(words.into(), Icon::Ended(false), Tap::Nothing, None);
                }
                continue;
            }
            let b = &self.more.backups;
            let words = match what {
                Deed::Cloud if alone && !first => continue,
                Deed::Save | Deed::Cloud if !b.copied && !b.passkey => {
                    "Saved. Copy your recovery key too, as nothing else opens it"
                }
                Deed::Save => "Your backup is saved",
                Deed::Add => "Backups you save from now on open with your passkey too",
                Deed::Cloud => "Your backup is in the cloud",
                Deed::Wipe => "Your backup is gone from the cloud",
                Deed::Restore | Deed::Fetch => {
                    // the next one puts it back before it reads anything
                    self.starts_again = true;
                    self.leaving = true;
                    self.look_around()?;
                    continue;
                }
            };
            self.tell_of_change(words.into(), None);
        }
        Ok(())
    }

    /// Saves to the cloud once a day, if someone wants that.
    pub(super) fn save_daily(&mut self) {
        let b = &mut self.more.backups;
        let due = b.cloud.is_none_or(|at| unix().abs_diff(at) >= DAY);
        let waits = b.taken || b.goes.is_some() || b.tried.is_some_and(|at| at.elapsed() < AGAIN);
        if self.settings.cloud && due && !waits {
            b.worker.cloud(false, unix());
            (b.goes, b.alone, b.tried) = (Some(Deed::Cloud), true, Some(Instant::now()));
        }
    }

    /// Says that it's all back, once someone can see it.
    pub(super) fn tell_of_backup(&mut self) {
        if self.is_seen()
            && let Some(well) = self.more.backups.restored.take()
        {
            let words = match well {
                true => "Your backup is back",
                false => "Not everything could be restored, try it again",
            };
            self.say(words.into(), Icon::Ended(true), Tap::Nothing, None);
        }
    }
}
