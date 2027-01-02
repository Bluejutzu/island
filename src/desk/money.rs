//! Turns money into other money: `20 usd in eur`. The rates are the ones the European
//! Central Bank writes down each working day, and the whole list is the same for everyone,
//! so nobody hears what someone types.

use crate::desk::sums::{self, INTO};

pub const LIST: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";

/// Those on the list, and what people type. A dollar, pound or yen without more is the
/// one most people mean.
const ALL: [(&str, &str); 30] = [
    ("EUR", "eur € euro euros"),
    ("USD", "usd $ us$ dollar dollars dólar dólares"),
    ("GBP", "gbp £ pound pounds pfund libra libras livre livres sterling"),
    ("CHF", "chf sfr franken franc francs franco francos"),
    ("JPY", "jpy ¥ yen yenes yens"),
    ("CNY", "cny rmb yuan yuanes yuans renminbi"),
    ("INR", "inr ₹ rupee rupees rupie rupien rupia rupias roupie roupies"),
    ("AUD", "aud a$ au$"),
    ("CAD", "cad c$ ca$"),
    ("NZD", "nzd nz$"),
    ("HKD", "hkd hk$"),
    ("SGD", "sgd s$"),
    ("BRL", "brl r$ real reais reales"),
    ("MXN", "mxn mx$"),
    ("SEK", "sek"),
    ("NOK", "nok"),
    ("DKK", "dkk"),
    ("ISK", "isk"),
    ("PLN", "pln zł zloty zlotys złoty"),
    ("CZK", "czk kč"),
    ("HUF", "huf forint forints"),
    ("RON", "ron lei"),
    ("TRY", "try ₺ lira liras"),
    ("ILS", "ils ₪ shekel shekels schekel"),
    ("KRW", "krw ₩ won"),
    ("IDR", "idr rp"),
    ("MYR", "myr rm ringgit"),
    ("PHP", "php ₱"),
    ("THB", "thb ฿ baht"),
    ("ZAR", "zar rand"),
];

fn currency(word: &str) -> Option<&'static str> {
    let word = word.to_lowercase();
    ALL.iter().find(|(_, all)| all.split(' ').any(|w| w == word)).map(|(code, _)| *code)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asks {
    pub many: f64,
    pub from: &'static str,
    pub to: &'static str,
}

/// `20 usd in eur`, `$20 to €` or `20€ en dollars`.
pub fn asks(text: &str, comma: bool) -> Option<Asks> {
    let text = text.trim().trim_end_matches(['=', '?']).replace('→', " -> ");
    let words: Vec<_> = text.split_whitespace().collect();
    let [from @ .., into, to] = &words[..] else { return None };
    if text.len() > 100 || !INTO.contains(&into.to_lowercase().as_str()) {
        return None;
    }
    let (to, from) = (currency(to)?, from.join(" "));
    let (before, rest) = from.split_at(from.find(|c: char| c.is_ascii_digit())?);
    let (many, after) = sums::digits(rest, comma)?;
    let from = match (before.trim(), after.trim()) {
        (word, "") | ("", word) => currency(word)?,
        _ => return None,
    };
    (from != to).then_some(Asks { many, from, to })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rates {
    /// The day they're from: the year, the month and the day.
    pub day: (i64, usize, usize),
    /// What a euro is worth.
    euro: Vec<(String, f64)>,
}

impl Rates {
    /// The list as the bank writes it.
    pub fn read(xml: &str) -> Option<Self> {
        let value = |part: &str, name: &str| {
            let rest = &part[part.find(&format!("{name}="))? + name.len() + 1..];
            let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
            rest[1..].split_once(quote).map(|(v, _)| v.to_owned())
        };
        let parts = || xml.split("<Cube").skip(1).map(|p| p.split('>').next().unwrap_or(p));
        let day = parts().find_map(|p| value(p, "time"))?;
        let mut day = day.split('-');
        let (y, m, d) = (day.next()?, day.next()?, day.next()?);
        let euro: Vec<_> = parts()
            .filter_map(|p| Some((value(p, "currency")?, value(p, "rate")?.parse::<f64>().ok()?)))
            .filter(|(_, rate)| rate.is_finite() && *rate > 0.0)
            .collect();
        let day = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
        (!euro.is_empty()).then_some(Self { day, euro })
    }

    fn of(&self, code: &str) -> Option<f64> {
        if code == "EUR" {
            return Some(1.0);
        }
        self.euro.iter().find(|(c, _)| c == code).map(|(_, rate)| *rate)
    }

    /// `None` if one of them isn't on the list any more.
    pub fn turn(&self, a: Asks, comma: bool) -> Option<sums::Answer> {
        let v = a.many / self.of(a.from)? * self.of(a.to)?;
        if v >= 1e12 {
            return None;
        }
        // less than a cent would be nothing
        let value = if v == 0.0 || v >= 0.1 {
            format!("{:.2}", (v * 100.0).round() / 100.0)
        } else {
            sums::number(v, 3)?
        };
        let value = if comma { value.replace('.', ",") } else { value };
        Some(sums::Answer { shown: format!("{value} {}", a.to), value })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<?xml version=\"1.0\"?><gesmes:Envelope><Cube>\
        <Cube time='2026-01-02'><Cube currency='USD' rate='1.25'/>\
        <Cube currency='GBP' rate='0.8'/><Cube currency='IDR' rate='20000'/>\
        <Cube currency='JPY' rate='nothing'/></Cube></Cube></gesmes:Envelope>";

    #[test]
    fn hears_what_money_is_meant() {
        let of = |text| asks(text, false).map(|a| (a.many, a.from, a.to));
        for text in [
            "20 usd in eur",
            "20 USD to EUR?",
            "$20 in €",
            "20$ → euro",
            "usd 20 = eur",
            "20 dollars en euros",
            "20 Dollar in Euro",
        ] {
            assert_eq!(of(text), Some((20.0, "USD", "EUR")), "{text}");
        }
        assert_eq!(of("1,250.50 pounds in usd"), Some((1250.5, "GBP", "USD")));
        assert_eq!(asks("12,50 € in £", true).unwrap().many, 12.5);
        for text in ["", "20 usd", "usd in eur", "20 eur in eur", "20 kg in eur", "-5 usd in eur"] {
            assert_eq!(of(text), None, "{text}");
        }
        // that's a weight
        assert_eq!(of("20 pounds in kg"), None);
    }

    #[test]
    fn everyone_has_their_own_words() {
        let mut words: Vec<_> = ALL.iter().flat_map(|(_, all)| all.split(' ')).collect();
        let count = words.len();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), count);
        assert!(ALL.iter().all(|(code, all)| all.starts_with(&code.to_lowercase())));
    }

    #[test]
    fn turns_it_into_other_money() {
        let rates = Rates::read(XML).unwrap();
        assert_eq!(rates.day, (2026, 1, 2));
        let of = |text, comma| Some(rates.turn(asks(text, comma)?, comma)?.shown);
        assert_eq!(of("20 usd in eur", false).unwrap(), "16.00 EUR");
        assert_eq!(of("20 eur in usd", false).unwrap(), "25.00 USD");
        assert_eq!(of("10 gbp in usd", true).unwrap(), "15,63 USD");
        assert_eq!(of("100 idr in eur", false).unwrap(), "0.005 EUR");
        assert_eq!(of("20 jpy in eur", false), None);
        assert_eq!(of("999999999999 eur in idr", false), None);
    }

    #[test]
    fn strange_lists_are_no_trouble() {
        for xml in [
            "",
            "<Cube",
            "<Cube time=",
            "<Cube time='2026-01-02'>",
            "<Cube time='x'><Cube currency='USD' rate='1'/>",
            "<html>Not found</html>",
        ] {
            assert_eq!(Rates::read(xml), None, "{xml}");
        }
    }
}
