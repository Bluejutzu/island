//! The program itself: what it saves, its updates, its log and its command.

pub mod backup;
#[cfg(windows)]
pub mod call;
pub mod fell;
pub mod history;
pub mod log;
pub mod rounds;
pub mod slips;
pub mod talk;
pub mod tasks;
pub mod update;
