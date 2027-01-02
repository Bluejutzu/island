//! Works out what someone types where they'd write a note: `12*8`, `80 + 20%` or
//! `5 km in miles`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// With its unit, if it has one.
    pub shown: String,
    /// Only the number, to copy.
    pub value: String,
}

/// What it comes to, if it's anything to work out. With `comma`, people here write
/// 3,5 and not 3.5.
pub fn answer(text: &str, comma: bool) -> Option<Answer> {
    let text = text.trim().trim_end_matches('=').trim_end();
    if text.len() > 200 || !text.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let write = |v: f64, round| {
        let value = number(v, round)?;
        Some(if comma { value.replace('.', ",") } else { value })
    };
    if let Some((v, unit)) = convert(text, comma) {
        let value = write(v, 5)?;
        return Some(Answer { shown: format!("{value} {unit}"), value });
    }
    if is_date(text) {
        return None;
    }
    let mut sum = Sum { left: read(text, comma)?, works: false };
    let v = sum.adds(0)?;
    if !sum.left.is_empty() || !sum.works {
        return None;
    }
    let value = write(v.0, 12)?;
    Some(Answer { shown: value.clone(), value })
}

/// With so many digits that count, and none that say nothing.
pub(crate) fn number(v: f64, digits: i32) -> Option<String> {
    if !v.is_finite() || v.abs() >= 1e15 {
        return None;
    }
    if v == 0.0 {
        return Some("0".into());
    }
    let whole = v.abs().log10().floor() as i32 + 1;
    // all of what's before the point is always there
    let after = (digits - whole).clamp(0, 12) as usize;
    let text = format!("{v:.after$}");
    let text = if after > 0 { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    Some(if text == "-0" { "0" } else { text }.into())
}

/// `24-12-2026`, `12/24/26` and `030-1234567` are no sums.
fn is_date(text: &str) -> bool {
    let parts: Vec<_> = text.split(['-', '/']).map(str::trim).collect();
    let digits = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let zero = |p: &&str| p.len() > 1 && p.starts_with('0');
    parts.len() > 1
        && parts.iter().all(digits)
        && (parts.iter().any(zero) || parts.len() == 3 && !text.contains(' '))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Sign(char),
    Percent,
    /// `20% of 80`.
    Of,
    Root,
}

/// Its parts, the last one first.
fn read(text: &str, comma: bool) -> Option<Vec<Token>> {
    let mut list = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c.is_whitespace() {
            rest = after;
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            let (v, more) = digits(rest, comma)?;
            list.push(Token::Number(v));
            rest = more;
        } else if c.is_alphabetic() {
            let end = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
            let (word, more) = rest.split_at(end);
            list.push(match word.to_lowercase().as_str() {
                "x" => Token::Sign('*'),
                "of" | "von" | "de" => Token::Of,
                "sqrt" => Token::Root,
                "pi" => Token::Number(std::f64::consts::PI),
                _ => return None,
            });
            rest = more;
        } else {
            list.push(match c {
                '+' | '-' | '*' | '/' | '^' | '(' | ')' => Token::Sign(c),
                '×' | '·' => Token::Sign('*'),
                '÷' | ':' => Token::Sign('/'),
                '−' | '–' => Token::Sign('-'),
                '√' => Token::Root,
                'π' => Token::Number(std::f64::consts::PI),
                '%' => Token::Percent,
                _ => return None,
            });
            rest = after;
        }
    }
    list.reverse();
    Some(list)
}

/// A number and what's behind it. A sign in front of three digits only parts them
/// if it isn't the one people write before what's less than one.
pub(crate) fn digits(text: &str, comma: bool) -> Option<(f64, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
    let (mut own, mut rest) = text.split_at(end.unwrap_or(text.len()));
    // the end of a sentence
    if own.ends_with(['.', ',']) {
        let last = own.len() - 1;
        (own, rest) = (&own[..last], &text[last..]);
        if !rest[1..].trim().is_empty() {
            return None;
        }
        rest = "";
    }
    let (point, parts) = if comma { (',', '.') } else { ('.', ',') };
    let (whole, part) = own.split_once(point).unwrap_or((own, ""));
    let groups: Vec<_> = whole.split(parts).collect();
    let grouped = groups.iter().skip(1).all(|g| g.len() == 3) && (1..=3).contains(&groups[0].len());
    let whole = match groups.len() {
        1 => whole.to_owned(),
        _ if grouped => groups.concat(),
        // 3.5 is meant like that everywhere
        2 if part.is_empty() => groups.join("."),
        _ => return None,
    };
    if part.contains(['.', ',']) {
        return None;
    }
    let text = if part.is_empty() { whole } else { format!("{whole}.{part}") };
    Some((text.parse().ok()?, rest))
}

/// A number, and whether it's in percent.
type Value = (f64, bool);

struct Sum {
    left: Vec<Token>,
    /// There was anything to do.
    works: bool,
}

/// Brackets in brackets.
const DEEP: u8 = 40;

impl Sum {
    fn takes(&mut self, t: Token) -> bool {
        let there = self.left.last() == Some(&t);
        if there {
            self.left.pop();
        }
        there
    }

    fn sign(&mut self, of: &[char]) -> Option<char> {
        match self.left.last() {
            Some(Token::Sign(c)) if of.contains(c) => {
                let c = *c;
                self.left.pop();
                Some(c)
            }
            _ => None,
        }
    }

    fn adds(&mut self, deep: u8) -> Option<Value> {
        let mut now = self.times(deep)?;
        while let Some(c) = self.sign(&['+', '-']) {
            let (v, percent) = self.times(deep)?;
            // 80 + 20% is a fifth more, as on any calculator
            let v = if percent && !now.1 { now.0 * v } else { v };
            now.0 = if c == '+' { now.0 + v } else { now.0 - v };
            self.works = true;
        }
        Some(now)
    }

    fn times(&mut self, deep: u8) -> Option<Value> {
        let mut now = self.minus(deep)?;
        loop {
            let of = now.1 && self.takes(Token::Of);
            let c = if of { '*' } else { self.sign(&['*', '/']).unwrap_or(' ') };
            // 2(3 + 4) and 2 pi, but not two numbers in a row
            let open = matches!(self.left.last(), Some(Token::Sign('(') | Token::Root));
            if c == ' ' && !open {
                return Some(now);
            }
            let (v, _) = self.minus(deep)?;
            now = (if c == '/' { now.0 / v } else { now.0 * v }, false);
            self.works = true;
        }
    }

    fn minus(&mut self, deep: u8) -> Option<Value> {
        if deep > DEEP {
            return None;
        }
        match self.sign(&['+', '-']) {
            Some('-') => self.minus(deep + 1).map(|(v, p)| (-v, p)),
            Some(_) => self.minus(deep + 1),
            None => self.power(deep),
        }
    }

    fn power(&mut self, deep: u8) -> Option<Value> {
        let (v, percent) = self.one(deep)?;
        if self.sign(&['^']).is_some() {
            self.works = true;
            return Some((v.powf(self.minus(deep + 1)?.0), false));
        }
        Some((v, percent))
    }

    fn one(&mut self, deep: u8) -> Option<Value> {
        let v = match self.left.pop()? {
            Token::Number(v) => v,
            Token::Root => {
                self.works = true;
                self.power(deep + 1)?.0.sqrt()
            }
            Token::Sign('(') if deep < DEEP => {
                let v = self.adds(deep + 1)?.0;
                // the last ones may be missing while it's typed
                if !self.left.is_empty() && self.sign(&[')']).is_none() {
                    return None;
                }
                v
            }
            _ => return None,
        };
        Some(if self.takes(Token::Percent) { (v / 100.0, true) } else { (v, false) })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Length,
    Weight,
    Volume,
    Warmth,
    Speed,
    Area,
    Time,
    Data,
    Energy,
    Power,
    Pressure,
}

/// How it's written, how much of the first of its kind it is, and what people type
/// in English, German, Spanish and French.
type Unit = (Kind, &'static str, f64, &'static str);

const UNITS: &[Unit] = &[
    (Kind::Length, "m", 1.0, "m meter meters metre metres metern metro metros mètre mètres"),
    (Kind::Length, "mm", 0.001, "mm millimeter millimeters millimetres milímetros millimètres"),
    (
        Kind::Length,
        "cm",
        0.01,
        "cm centimeter centimeters centimetres zentimeter centímetros centimètres",
    ),
    (
        Kind::Length,
        "km",
        1000.0,
        "km kilometer kilometers kilometres kilometern kilómetros kilomètres",
    ),
    (Kind::Length, "in", 0.0254, "in inch inches \" zoll pulgada pulgadas pouce pouces"),
    (Kind::Length, "ft", 0.3048, "ft foot feet ' fuß fuss pie pies pied pieds"),
    (Kind::Length, "yd", 0.9144, "yd yard yards yarda yardas"),
    (Kind::Length, "mi", 1609.344, "mi mile miles meile meilen milla millas mille milles"),
    (Kind::Length, "nmi", 1852.0, "nmi seemeile seemeilen"),
    (Kind::Weight, "kg", 1.0, "kg kilo kilos kilogram kilograms kilogramm kilogramos kilogrammes"),
    (Kind::Weight, "g", 0.001, "g gram grams gramm gramos grammes"),
    (Kind::Weight, "mg", 1e-6, "mg milligram milligrams milligramm miligramos milligrammes"),
    (Kind::Weight, "t", 1000.0, "t ton tons tonne tonnes tonnen tonelada toneladas"),
    (Kind::Weight, "lb", 0.45359237, "lb lbs pound pounds pfund libra libras livre livres"),
    (Kind::Weight, "oz", 0.028349523125, "oz ounce ounces unze unzen onza onzas once onces"),
    (Kind::Weight, "st", 6.35029318, "st stone stones"),
    (Kind::Volume, "l", 1.0, "l liter liters litre litres litern litro litros"),
    (Kind::Volume, "ml", 0.001, "ml milliliter milliliters millilitres mililitros"),
    (Kind::Volume, "cl", 0.01, "cl centiliter zentiliter centilitros centilitres"),
    (Kind::Volume, "m³", 1000.0, "m³ m3 kubikmeter"),
    (
        Kind::Volume,
        "tsp",
        0.00492892159375,
        "tsp teaspoon teaspoons teelöffel tl cucharadita cucharaditas",
    ),
    (
        Kind::Volume,
        "tbsp",
        0.01478676478125,
        "tbsp tablespoon tablespoons esslöffel el cucharada cucharadas",
    ),
    (Kind::Volume, "cups", 0.2365882365, "cup cups tasse tassen taza tazas tasses"),
    (Kind::Volume, "fl oz", 0.0295735295625, "floz"),
    (Kind::Volume, "pt", 0.473176473, "pt pint pints pinta pintas pinte pintes"),
    (Kind::Volume, "gal", 3.785411784, "gal gallon gallons gallone gallonen galón galones"),
    (Kind::Warmth, "°C", 1.0, "c °c celsius"),
    (Kind::Warmth, "°F", 1.0, "f °f fahrenheit"),
    (Kind::Warmth, "K", 1.0, "k kelvin"),
    (Kind::Speed, "km/h", 1.0, "km/h kmh kph"),
    (Kind::Speed, "mph", 1.609344, "mph"),
    (Kind::Speed, "m/s", 3.6, "m/s"),
    (Kind::Speed, "kn", 1.852, "kn knot knots knoten nudo nudos nœud nœuds noeuds"),
    (Kind::Area, "m²", 1.0, "m² m2 qm sqm quadratmeter"),
    (Kind::Area, "cm²", 0.0001, "cm² cm2"),
    (Kind::Area, "km²", 1e6, "km² km2"),
    (Kind::Area, "ha", 10_000.0, "ha hectare hectares hektar hectárea hectáreas"),
    (Kind::Area, "ft²", 0.09290304, "ft² ft2 sqft"),
    (Kind::Area, "acres", 4046.8564224, "acre acres"),
    (
        Kind::Time,
        "s",
        1.0,
        "s sec secs second seconds sekunde sekunden segundo segundos seconde secondes",
    ),
    (Kind::Time, "min", 60.0, "min mins minute minutes minuten minuto minutos"),
    (Kind::Time, "h", 3600.0, "h hour hours stunde stunden std hora horas heure heures"),
    (Kind::Time, "days", 86_400.0, "d day days tag tage tagen día días dia dias jour jours"),
    (Kind::Time, "weeks", 604_800.0, "week weeks woche wochen semana semanas semaine semaines"),
    (Kind::Time, "years", 31_557_600.0, "year years jahr jahre jahren año años an ans"),
    (Kind::Data, "MB", 1.0, "mb megabyte megabytes mo"),
    (Kind::Data, "KB", 0.001, "kb kilobyte kilobytes ko"),
    (Kind::Data, "GB", 1000.0, "gb gigabyte gigabytes go"),
    (Kind::Data, "TB", 1e6, "tb terabyte terabytes to"),
    (Kind::Data, "MiB", 1.048576, "mib"),
    (Kind::Data, "GiB", 1073.741824, "gib"),
    (Kind::Data, "TiB", 1_099_511.627776, "tib"),
    (Kind::Data, "Mbit", 0.125, "mbit megabit megabits"),
    (Kind::Data, "Gbit", 125.0, "gbit gigabit gigabits"),
    (Kind::Energy, "kJ", 1.0, "kj kilojoule kilojoules"),
    (Kind::Energy, "kcal", 4.184, "kcal cal calories kalorien calorías calorias"),
    (Kind::Energy, "kWh", 3600.0, "kwh"),
    (Kind::Power, "kW", 1.0, "kw kilowatt kilowatts"),
    (Kind::Power, "W", 0.001, "w watt watts"),
    (Kind::Power, "hp", 0.745699871582, "hp horsepower"),
    (Kind::Power, "PS", 0.73549875, "ps pferdestärke pferdestärken cv ch"),
    (Kind::Pressure, "bar", 1.0, "bar"),
    (Kind::Pressure, "psi", 0.0689475729, "psi"),
    (Kind::Pressure, "hPa", 0.001, "hpa mbar"),
];

fn unit(word: &str) -> Option<&'static Unit> {
    let word = word.to_lowercase();
    UNITS.iter().find(|u| u.3.split(' ').any(|w| w == word))
}

/// What's between the two units, in English, German, Spanish and French.
pub(crate) const INTO: [&str; 11] =
    ["in", "to", "as", "into", "nach", "en", "a", "à", "vers", "=", "->"];

/// `5 km in miles`, or `6 ft 2 in cm`.
fn convert(text: &str, comma: bool) -> Option<(f64, &'static str)> {
    let text = text.replace("sq ft", "sqft").replace("fl oz", "floz").replace('→', " -> ");
    let words: Vec<_> = text.split_whitespace().collect();
    let (last, before) = words.split_last()?;
    let to = unit(last)?;
    let (into, from) = before.split_last()?;
    if !INTO.contains(&into.to_lowercase().as_str()) {
        return None;
    }
    let from = from.join(" ");
    let (mut rest, mut all, mut kind) = (from.trim(), 0.0, None);
    while !rest.is_empty() {
        let below = rest.starts_with(['-', '−']);
        let (v, more) = digits(rest.trim_start_matches(['-', '−']), comma)?;
        let v = if below { -v } else { v };
        let more = more.trim_start();
        let end = more.find(|c: char| c.is_whitespace() || c.is_ascii_digit() && !is_power(more));
        let (word, after) = more.split_at(end.unwrap_or(more.len()));
        let u = match (word, kind) {
            // 6 ft 2 is with inches
            ("", Some((Kind::Length, "ft"))) => unit("in")?,
            _ => unit(word)?,
        };
        if kind.is_some_and(|(k, _)| k != u.0) || kind.is_some() && u.0 == Kind::Warmth {
            return None;
        }
        kind = Some((u.0, u.1));
        all += if u.0 == Kind::Warmth { celsius(v, u.1) } else { v * u.2 };
        rest = after.trim_start();
    }
    let (kind, one) = kind?;
    if kind != to.0 || one == to.1 {
        return None;
    }
    let v = match (kind, to.1) {
        (Kind::Warmth, "°F") => all * 1.8 + 32.0,
        (Kind::Warmth, "K") => all + 273.15,
        (Kind::Warmth, _) => all,
        _ => all / to.2,
    };
    Some((v, to.1))
}

/// The digit in `m2` belongs to it.
fn is_power(unit: &str) -> bool {
    ["m2", "m3", "cm2", "km2", "ft2"].iter().any(|u| unit.to_lowercase().starts_with(u))
}

fn celsius(v: f64, unit: &str) -> f64 {
    match unit {
        "°F" => (v - 32.0) / 1.8,
        "K" => v - 273.15,
        _ => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> String {
        answer(text, false).map(|a| a.shown).unwrap_or_default()
    }

    #[test]
    fn works_out_sums() {
        for (text, is) in [
            ("12*8", "96"),
            ("12 x 8 =", "96"),
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4", "20"),
            ("(2 + 3", "5"),
            ("2(3 + 4)", "14"),
            ("-3 + 5", "2"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("0.1 + 0.2", "0.3"),
            ("1/3", "0.333333333333"),
            ("10 / 4", "2.5"),
            ("1,250 * 2", "2500"),
            ("80 + 20%", "96"),
            ("80 - 25%", "60"),
            ("20% of 80", "16"),
            ("15% von 60", "9"),
            ("10% + 5%", "0.15"),
            ("80 * 50%", "40"),
            ("sqrt 16 + 1", "5"),
            ("√(9)", "3"),
            ("2 * pi", "6.28318530718"),
            ("7 − 9", "-2"),
            ("5 - 5", "0"),
            ("999999 * 1000", "999999000"),
        ] {
            assert_eq!(of(text), is, "{text}");
        }
    }

    #[test]
    fn leaves_everything_else_alone() {
        for text in [
            "",
            "96",
            "-5",
            "50%",
            "buy 3 apples",
            "call Sam",
            "24-12-2026",
            "2026-12-24",
            "12/24/26",
            "030-1234567",
            "1 / 0",
            "12 *",
            "3 4",
            "2 + (",
            "10^400",
            "5 km",
            "5 km in kg",
            "5 km in km",
            "meet in 5",
            "1.2.3 + 1",
            "pi",
        ] {
            assert_eq!(of(text), "", "{text}");
        }
        assert_eq!(answer(&format!("{}1+1", "(".repeat(190)), false), None);
        assert_eq!(answer(&format!("{}1+1", "-".repeat(150)), false), None);
    }

    #[test]
    fn turns_units_into_others() {
        for (text, is) in [
            ("5 km in miles", "3.1069 mi"),
            ("5km to mi", "3.1069 mi"),
            ("100 F in C", "37.778 °C"),
            ("-40 °C in °F", "-40 °F"),
            ("20 celsius to fahrenheit", "68 °F"),
            ("6 ft 2 in cm", "187.96 cm"),
            ("6 ft 2 in in cm", "187.96 cm"),
            ("6'2\" in cm", "187.96 cm"),
            ("150 lbs in kg", "68.039 kg"),
            ("2 cups in ml", "473.18 ml"),
            ("90 min in h", "1.5 h"),
            ("50 m2 in sq ft", "538.2 ft²"),
            ("1 TB in GB", "1000 GB"),
            ("100 km/h in mph", "62.137 mph"),
            ("30 Meilen in Kilometer", "48.28 km"),
            ("3 pies en metros", "0.9144 m"),
            ("10 pouces en cm", "25.4 cm"),
            ("1 mm in km", "0.000001 km"),
        ] {
            assert_eq!(of(text), is, "{text}");
        }
    }

    #[test]
    fn writes_numbers_like_everyone_there() {
        let of = |text| answer(text, true).map(|a| a.value).unwrap_or_default();
        assert_eq!(of("3,5 * 2"), "7");
        assert_eq!(of("7 / 2"), "3,5");
        assert_eq!(of("1.250 * 2"), "2500");
        assert_eq!(of("3.5 * 2"), "7");
        assert_eq!(of("1.250,5 + 1"), "1251,5");
        assert_eq!(of("2,5 km in m"), "2500");
    }
}
