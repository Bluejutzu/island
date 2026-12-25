//! Everything about the island that doesn't need Windows: how it moves, what
//! shape it is and when it opens. Kept apart so it can be tested anywhere.

pub mod adlibs;
pub mod agents;
pub mod apps;
pub mod badge;
pub mod brain;
#[cfg(windows)]
pub mod call;
pub mod censor;
pub mod clip;
pub mod ease;
pub mod flow;
pub mod gadgets;
pub mod genius;
pub mod history;
pub mod hooks;
pub mod keys;
pub mod large;
pub mod live;
pub mod lyrics;
pub mod marks;
pub mod motion;
pub mod next;
pub mod outline;
pub mod panel;
pub mod places;
pub mod power;
pub mod privacy;
pub mod profiles;
pub mod roam;
pub mod settings;
pub mod shelf;
pub mod slime;
pub mod song;
pub mod spectrum;
pub mod stage;
pub mod stats;
pub mod talk;
pub mod tasks;
pub mod timer;
pub mod title;
pub mod tuck;
pub mod turn;
pub mod update;
pub mod weather;
