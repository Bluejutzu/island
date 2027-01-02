//! Backups: what the buttons for them do, and starting again with one.

use super::super::backup::{Deed, Own, Why, Worker};
use super::*;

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
}

impl Backups {
    pub(super) fn new(window: HWND, store: &Store) -> Self {
        let folder = store.path.parent().unwrap_or(&store.path).to_path_buf();
        let worker = Worker::new(window, folder);
        let restored = store.restored;
        let mut new =
            Self { worker, goes: None, why: None, copied: false, passkey: false, restored };
        new.look(store);
        new
    }

    fn look(&mut self, store: &Store) {
        let own = store.path.parent().and_then(|f| Own::find(f).ok()?);
        self.copied = own.as_ref().is_some_and(|o| o.copied);
        self.passkey = own.is_some_and(|o| o.passkey.is_some());
    }
}

/// The button that began it.
fn part(what: Deed) -> Part {
    match what {
        Deed::Save => Part::Backup,
        Deed::Add => Part::Passkey,
        Deed::Restore => Part::Restore,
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
        }
    }

    pub(super) fn forget_backups(&mut self) {
        let b = &mut self.more.backups;
        (b.why, b.copied, b.passkey) = (None, false, false);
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
            Part::Passkey if self.more.backups.passkey => {
                let done = self.change_own(|own| own.passkey = None);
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
            self.more.backups.goes = None;
            self.more.backups.look(&self.store);
            self.more.backups.why = how.err().map(|why| (what, why));
            self.went(part(what), how.is_ok());
            if how.is_err() {
                continue;
            }
            let b = &self.more.backups;
            let words = match what {
                Deed::Save if !b.copied && !b.passkey => {
                    "Saved. Copy your recovery key too, as nothing else opens it"
                }
                Deed::Save => "Your backup is saved",
                Deed::Add => "Backups you save from now on open with your passkey too",
                Deed::Restore => {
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
