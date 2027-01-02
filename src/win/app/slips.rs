//! Cards and pages that scripts fill.

use island::desk::loads;
use island::program::slips::is_site;
use island::shape::places::{self, Button, Page};

use super::super::draw::ink::SlipFace;
use super::super::pc::others;
use super::*;

impl App {
    pub(super) fn slip_size(&self) -> places::Slip {
        let open = self.slips.open().map(|(s, _)| s);
        places::Slip {
            lines: open.map_or(0, |s| s.lines.len()),
            others: self.slips.count() > 1,
            link: open.is_some_and(|s| !s.link.is_empty()),
        }
    }

    pub(super) fn slip_face(&self) -> SlipFace {
        let size = self.slip_size();
        let Some((s, heard)) = self.slips.open() else {
            return SlipFace { size, ..SlipFace::default() };
        };
        SlipFace {
            size,
            by: self.emblem(s.logo.as_ref()),
            title: s.title.clone(),
            about: loads::ago(unix().saturating_sub(*heard as u64)),
            lines: s.lines.clone(),
        }
    }

    /// Those that nobody spoke of for long enough are gone.
    pub(super) fn see_slips(&mut self) {
        self.slips.forget(unix() as i64);
    }

    /// Whether that was one on its page.
    pub(super) fn click_slip(&mut self, b: Button) -> bool {
        if !matches!(self.view(), View::Open(Page::Slip(_))) {
            return false;
        }
        match b {
            Button::Turn(next) => {
                self.slips.turn(next);
                self.view_since = Instant::now();
            }
            Button::Site => {
                if let Some((s, _)) = self.slips.open().filter(|(s, _)| is_site(&s.link)) {
                    others::open(&s.link);
                }
            }
            Button::Forget => {
                if let Some(id) = self.slips.open().map(|(s, _)| s.id.clone()) {
                    self.slips.drop(&id);
                }
                if self.slips.count() == 0 {
                    self.brain.close();
                }
            }
            _ => return false,
        }
        true
    }
}
