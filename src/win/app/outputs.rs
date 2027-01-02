//! Switches what sound comes out of.

use island::music::outputs::{self as outs, Kind, Output};

use super::*;

impl App {
    /// Those on the page with the controls.
    pub(super) fn outputs(&self) -> Vec<&Output> {
        match &self.sound {
            Some(s) if self.settings.outputs => outs::shown(&s.outputs, &self.settings.silent),
            _ => Vec::new(),
        }
    }

    pub(super) fn output_faces(&self) -> Vec<(String, Kind, bool)> {
        let all = self.sound.as_ref().map_or(&[][..], |s| &s.outputs);
        self.outputs().iter().map(|o| (o.short(all), o.kind, o.now)).collect()
    }

    pub(super) fn output_facts(&self) -> Vec<(Kind, String, String, bool)> {
        let all = self.sound.as_ref().map_or(&[][..], |s| &s.outputs);
        if !self.settings.outputs || all.len() < 2 {
            return Vec::new();
        }
        let fact = |o: &Output| {
            let about = if o.now { "Sound comes out of it now" } else { o.by.as_str() };
            let on = !self.settings.silent.contains(&o.whole());
            (o.kind, o.name.clone(), about.to_string(), on)
        };
        all.iter().take(outs::MOST).map(fact).collect()
    }

    /// Lets sound be switched to it, or not any more.
    pub(super) fn leave_out(&mut self, i: usize) {
        let Some(name) = self.sound.as_ref().and_then(|s| Some(s.outputs.get(i)?.whole())) else {
            return;
        };
        self.change(|s| match s.silent.iter().position(|n| *n == name) {
            Some(at) => _ = s.silent.remove(at),
            None => s.silent.push(name),
        });
    }

    pub(super) fn play_on(&mut self, id: &str) {
        let done = self.sound.as_ref().is_some_and(|s| s.play_on(id).is_ok());
        if !done {
            let words = self.smile("Windows didn’t switch the sound", ":(");
            self.say(words, Icon::Words, Tap::Nothing, None);
        }
    }

    pub(super) fn next_output(&mut self) {
        let Some(s) = &self.sound else { return };
        let next = outs::next(&s.outputs, &self.settings.silent).cloned();
        let Some(o) = next else {
            let words = "There’s nothing else to play sound on";
            return self.say(words.into(), Icon::Words, Tap::Open(Tab::Controls), None);
        };
        let name = o.short(&s.outputs);
        let words = format!("Sound from {name}");
        self.say(words, Icon::Output(o.kind), Tap::Open(Tab::Controls), None);
        self.play_on(&o.id);
    }
}
