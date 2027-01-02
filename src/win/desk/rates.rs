//! Asks for the exchange rates, once someone wants to turn money into other money.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use island::desk::money::{LIST, Rates};

use crate::win::program::update::get;

/// More than the list ever has.
const MOST: usize = 1 << 16;
/// There are new ones once a day.
const FRESH: Duration = Duration::from_secs(3 * 3600);
/// Until it asks again after no answer.
const REST: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Teller {
    rates: Option<Rates>,
    /// When it asked last, and whether that helped.
    asked: Option<(Instant, bool)>,
    answer: Option<Receiver<Option<Rates>>>,
}

impl Teller {
    /// The newest there are, or what to say as long as there are none.
    pub fn rates(&mut self) -> Result<&Rates, &'static str> {
        if let Some(answer) = &self.answer {
            let rates = match answer.try_recv() {
                Err(TryRecvError::Empty) => None,
                other => Some(other.ok().flatten()),
            };
            if let Some(rates) = rates {
                self.answer = None;
                self.asked = Some((Instant::now(), rates.is_some()));
                self.rates = rates.or(self.rates.take());
            }
        }
        let rests = |(at, good): (Instant, bool)| at.elapsed() < if good { FRESH } else { REST };
        if self.answer.is_none() && !self.asked.is_some_and(rests) {
            let (tell, answer) = channel();
            self.answer = Some(answer);
            std::thread::spawn(move || {
                let page = get(LIST, MOST).ok();
                let _ = tell.send(page.and_then(|p| Rates::read(&String::from_utf8_lossy(&p))));
            });
        }
        let waits = self.answer.is_some();
        self.rates.as_ref().ok_or(if waits { "Looking up the rate" } else { "No rates right now" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the internet.
    #[test]
    #[ignore]
    fn the_bank_answers() {
        let mut t = Teller::default();
        assert_eq!(t.rates().err(), Some("Looking up the rate"));
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            if t.rates().is_ok() {
                break;
            }
        }
        let rates = t.rates().expect("an answer within ten seconds").clone();
        let of = |text: &str| rates.turn(island::desk::money::asks(text, false).unwrap(), false);
        for code in "usd gbp chf jpy cny inr aud cad nzd hkd sgd brl mxn sek nok dkk isk pln czk \
                     huf ron try ils krw idr myr php thb zar"
            .split_whitespace()
        {
            assert!(of(&format!("20 eur in {code}")).is_some(), "{code} isn't on the list");
        }
        println!("{:?}: 20 USD are {}", rates.day, of("20 usd in eur").unwrap().shown);
    }
}
