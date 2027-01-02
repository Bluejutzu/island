//! The weather, and where it's asked for. The towns are in a list the island has
//! with it, so nobody hears what someone looks for or where exactly they are.

use std::cell::RefCell;

use serde_json::Value;

/// How old a forecast can get, and how long until the next try if there was no answer,
/// in seconds.
const FRESH: f64 = 15.0 * 60.0;
const AGAIN: f64 = 3.0 * 60.0;

/// When a forecast was asked for, and when the last one came.
#[derive(Clone, Copy, Debug)]
pub struct Tries {
    asked: f64,
    came: Option<f64>,
}

impl Tries {
    pub fn new(now: f64) -> Self {
        Self { asked: now, came: None }
    }

    pub fn ask(&mut self, now: f64) {
        self.asked = now;
    }

    pub fn came(&mut self, now: f64) {
        self.came = Some(now);
    }

    /// When it has to be asked for again.
    pub fn next(&self) -> f64 {
        self.asked + if self.came.is_some_and(|c| c >= self.asked) { FRESH } else { AGAIN }
    }

    /// An old forecast is better than none, for a while.
    pub fn holds(&self, now: f64) -> bool {
        self.came.is_some_and(|c| now - c < 4.0 * FRESH)
    }
}

/// Somewhere on Earth, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct At {
    pub lat: f32,
    pub lon: f32,
}

impl At {
    pub fn new(lat: f32, lon: f32) -> Option<Self> {
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
            .then_some(Self { lat, lon })
    }

    /// Two numbers, with a comma or a space between them.
    pub fn parse(words: &str) -> Option<Self> {
        let mut parts = words.split([',', ' ']).filter(|p| !p.is_empty());
        let (lat, lon) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        parts.next().is_none().then(|| Self::new(lat, lon))?
    }

    /// In steps of a tenth or a hundredth of a degree, about 10 km or 1 km.
    fn rounded(self, steps: f32) -> Self {
        let round = |v: f32| (v * steps).round() / steps;
        Self { lat: round(self.lat), lon: round(self.lon) }
    }

    /// Kilometres between two of them.
    pub fn away(self, other: Self) -> f32 {
        let half = |a: f32, b: f32| ((a - b).to_radians() / 2.0).sin().powi(2);
        let cos = |a: f32| a.to_radians().cos();
        let h =
            half(self.lat, other.lat) + cos(self.lat) * cos(other.lat) * half(self.lon, other.lon);
        2.0 * 6371.0 * h.sqrt().min(1.0).asin()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Town {
    pub name: &'static str,
    /// The country, or the state in America.
    pub land: &'static str,
    pub at: At,
    pub people: f32,
    /// What Windows calls its time zone.
    pub zone: &'static str,
    /// What else it's called, with a line between them.
    others: &'static str,
}

/// See tools/towns.py for what's in there.
static TOWNS: &[u8] = include_bytes!("../../data/towns.bin");

/// All of them, the largest first.
fn towns() -> impl Iterator<Item = Town> {
    let words = |b: &'static [u8]| std::str::from_utf8(b).unwrap_or_default();
    let mut lines = TOWNS.splitn(3, |b| *b == b'\n');
    let mut line = || lines.next().unwrap_or_default();
    let [lands, zones] = [line(), line()].map(|l| words(l).split('\t').collect::<Vec<_>>());
    let mut rest = line();
    std::iter::from_fn(move || {
        let mut take = |n: usize| {
            let (now, later) = rest.split_at_checked(n)?;
            rest = later;
            Some(now)
        };
        let head = take(9)?;
        let two = |i: usize| [head[i], head[i + 1]];
        let degrees = |i| i16::from_le_bytes(two(i)) as f32 / 100.0;
        let name = words(take(head[7] as usize)?);
        let more = take(1)?[0] as usize;
        Some(Town {
            name,
            land: lands.get(u16::from_le_bytes(two(4)) as usize).copied().unwrap_or_default(),
            at: At { lat: degrees(0), lon: degrees(2) },
            people: (head[6] as f32 / 8.0).exp2(),
            zone: zones.get(head[8] as usize).copied().unwrap_or_default(),
            others: words(take(more)?),
        })
    })
}

/// The one someone there would name. Large ones reach further than small ones, so
/// it's the city around them and not the suburb whose middle is a little closer.
pub fn town(at: At) -> Option<Town> {
    let far = |t: &Town| {
        // this much north or south alone is too far
        if (t.at.lat - at.lat).abs() > 0.6 { f32::MAX } else { t.at.away(at) }
    };
    let near = towns().map(|t| (far(&t), t)).filter(|(d, _)| *d < 60.0);
    near.map(|(d, t)| (d / (3.0 + 0.014 * t.people.sqrt()), t))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| t)
}

/// The country or state around somewhere, each looked up only once.
pub fn land(at: At) -> &'static str {
    thread_local! {
        static KNOWN: RefCell<Vec<(At, &'static str)>> = const { RefCell::new(Vec::new()) };
    }
    KNOWN.with_borrow_mut(|all| {
        if let Some((_, land)) = all.iter().find(|(o, _)| *o == at) {
            return *land;
        }
        let land = town(at).map_or("", |t| t.land);
        all.push((at, land));
        land
    })
}

/// In small letters, without their accents.
fn plain(words: &str) -> String {
    let one = |c: char| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ạ'..='ặ' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'č' | 'ĉ' | 'ċ' => "c",
        'ď' | 'đ' | 'ð' | 'ḑ' => "d",
        'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' | 'ẹ'..='ệ' => "e",
        'ğ' | 'ģ' | 'ġ' | 'ĝ' => "g",
        'ħ' | 'ḩ' | 'ḥ' => "h",
        'ì'..='ï' | 'ī' | 'į' | 'ı' | 'ĭ' | 'ỉ' | 'ị' => "i",
        'ķ' => "k",
        'ł' | 'ļ' | 'ľ' => "l",
        'ñ' | 'ń' | 'ň' | 'ņ' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ő' | 'ơ' | 'ọ'..='ợ' => "o",
        'œ' => "oe",
        'ř' => "r",
        'ś' | 'š' | 'ş' | 'ș' | 'ŝ' | 'ṣ' => "s",
        'ß' => "ss",
        'ť' | 'ţ' | 'ț' | 'ṭ' => "t",
        'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'ų' | 'ŭ' | 'ư' | 'ụ'..='ự' => "u",
        'ý' | 'ÿ' | 'ỳ'..='ỹ' => "y",
        'ź' | 'ż' | 'ž' | 'ẕ' => "z",
        _ => "",
    };
    let mut out = String::with_capacity(words.len());
    let small = |c: char| c.to_lowercase();
    for c in words.chars().flat_map(small).filter(|c| c.is_alphanumeric()) {
        if c.is_ascii() || one(c).is_empty() { out.push(c) } else { out.push_str(one(c)) }
    }
    out
}

/// What someone may look for, the largest first, and those a name starts with
/// before those it's only somewhere in.
pub fn search(words: &str, most: usize) -> Vec<Town> {
    // a country or a state can come after a comma
    let (name, land) = words.split_once(',').unwrap_or((words, ""));
    let (name, land) = (plain(name), plain(land));
    if name.is_empty() {
        return Vec::new();
    }
    // those called exactly that, those that start with it, and those with it inside
    let mut found: [Vec<Town>; 3] = Default::default();
    for t in towns().filter(|t| land.is_empty() || plain(t.land).starts_with(&land)) {
        let own = plain(t.name);
        let others = t.others.split('|').filter(|o| !o.is_empty()).map(plain);
        let rank = |n: &str| match () {
            _ if n == name => 0,
            _ if n.starts_with(&name) => 1,
            _ => 3,
        };
        let best = others.map(|o| rank(&o)).fold(rank(&own), usize::min);
        let inside = name.len() > 2 && own.contains(&name);
        let list = found.get_mut(if best == 3 && inside { 2 } else { best });
        if let Some(list) = list.filter(|l| l.len() < most) {
            list.push(t);
        }
    }
    found.concat().into_iter().take(most).collect()
}

/// What people write behind towns in America, and countries in their own language.
const SHORT: &str = "al Alabama|ak Alaska|az Arizona|ar Arkansas|ca California|co Colorado|\
    ct Connecticut|de Delaware|dc District of Columbia|fl Florida|ga Georgia|hi Hawaii|id Idaho|\
    il Illinois|in Indiana|ia Iowa|ks Kansas|ky Kentucky|la Louisiana|me Maine|md Maryland|\
    ma Massachusetts|mi Michigan|mn Minnesota|ms Mississippi|mo Missouri|mt Montana|ne Nebraska|\
    nv Nevada|nh New Hampshire|nj New Jersey|nm New Mexico|ny New York|nc North Carolina|\
    nd North Dakota|oh Ohio|ok Oklahoma|or Oregon|pa Pennsylvania|ri Rhode Island|\
    sc South Carolina|sd South Dakota|tn Tennessee|tx Texas|ut Utah|vt Vermont|va Virginia|\
    wa Washington|wv West Virginia|wi Wisconsin|wy Wyoming|uk United Kingdom|\
    england United Kingdom|scotland United Kingdom|wales United Kingdom|\
    grossbritannien United Kingdom|reinounido United Kingdom|royaumeuni United Kingdom|\
    deutschland Germany|alemania Germany|allemagne Germany|osterreich Austria|autriche Austria|\
    schweiz Switzerland|suisse Switzerland|suiza Switzerland|frankreich France|francia France|\
    espana Spain|espagne Spain|spanien Spain|italien Italy|italie Italy|italia Italy|\
    niederlande The Netherlands|nederland The Netherlands|netherlands The Netherlands|\
    belgien Belgium|belgique Belgium|danemark Denmark|danmark Denmark|polen Poland|\
    polska Poland|tschechien Czechia|griechenland Greece|kroatien Croatia|schweden Sweden|\
    norwegen Norway|turkei Turkey|turkiye Turkey|japon Japan|mexiko Mexico|mexique Mexico";

/// The town an address is in, if there's no doubt which one that is.
pub fn within(address: &str) -> Option<Town> {
    let parts: Vec<&str> = address
        .split([',', ';', '\n', '(', ')'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let mut lands: Vec<String> = Vec::new();
    // a name, and which part of the address it's from
    let mut names: Vec<(String, usize)> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let words: Vec<&str> = part.split_whitespace().collect();
        let digits = |w: &&str| w.chars().any(|c| c.is_ascii_digit());
        for w in [plain(part)].into_iter().chain(words.iter().copied().map(plain)) {
            let land = SHORT.split('|').filter_map(|s| s.split_once(' ')).find(|(s, _)| *s == w);
            lands.push(land.map_or(w, |(_, land)| plain(land)));
        }
        if !words.iter().any(digits) {
            names.push((plain(part), i));
            continue;
        }
        // `4050-120 Porto` or `00184 Roma RM`, but not `Main Street 4`
        let code = |w: &&str| w.chars().filter(char::is_ascii_digit).count() >= 4;
        let Some(at) = words.iter().position(code) else { continue };
        for from in 0..words.len() {
            for to in from + 1..=words.len().min(from + 4) {
                if !(from..to).contains(&at) && (to == at || from == at + 1) {
                    names.push((plain(&words[from..to].concat()), i));
                }
            }
        }
    }
    names.retain(|(n, _)| n.len() > 2);
    if names.is_empty() {
        return None;
    }
    // for each part, those it can be, the largest first
    let mut found: Vec<(usize, usize, bool, Town)> = Vec::new();
    for t in towns() {
        let own = [t.name].into_iter().chain(t.others.split('|')).filter(|o| !o.is_empty());
        let own: Vec<String> = own.map(plain).collect();
        let here = names.iter().filter(|(n, _)| own.contains(n)).max_by_key(|(n, i)| (*i, n.len()));
        if let Some((name, part)) = here {
            found.push((*part, name.len(), lands.contains(&plain(t.land)), t));
        }
    }
    // the country says more than anything, and a town is behind its street
    let best = found.iter().map(|(part, long, land, _)| (*land, *part, *long)).max()?;
    let mut same = found.iter().filter(|(part, long, land, _)| (*land, *part, *long) == best);
    let (.., first) = same.next()?;
    let doubt = !best.0 && same.next().is_some_and(|(.., t)| t.people > first.people / 10.0);
    (!doubt).then_some(*first)
}

/// How exactly the island tells where someone is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Near {
    /// Only which town it is.
    #[default]
    Town,
    /// To a kilometre.
    Exact,
}

impl Near {
    pub const ALL: &[Self] = &[Self::Town, Self::Exact];
    pub const NAMES: &[&str] = &["Approximate", "Precise"];

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|o| o.word() == word)
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Town => "town",
            Self::Exact => "exact",
        }
    }

    /// What's told of somewhere, and what it's called.
    pub fn told(self, at: At) -> (At, String) {
        let town = town(at);
        let name = town.map_or(String::new(), |t| t.name.into());
        let told = match (self, town) {
            (Self::Town, Some(t)) => t.at,
            // nobody lives near, so nothing gives them away
            (Self::Town, None) => at.rounded(10.0),
            (Self::Exact, _) => at.rounded(100.0),
        };
        (told, name)
    }
}

/// In which degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Degrees {
    /// As Windows has it.
    #[default]
    Usual,
    Celsius,
    Fahrenheit,
}

impl Degrees {
    pub const ALL: &[Self] = &[Self::Usual, Self::Celsius, Self::Fahrenheit];
    pub const NAMES: &[&str] = &["As in Windows", "Celsius", "Fahrenheit"];

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|o| o.word() == word)
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Usual => "windows",
            Self::Celsius => "celsius",
            Self::Fahrenheit => "fahrenheit",
        }
    }
}

/// One of the places someone wants the weather of.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Wherever the PC is.
    Here,
    Set {
        at: At,
        name: String,
    },
}

/// More of them would be hard to go through.
pub const PLACES: usize = 8;
/// The longest name one can have.
pub const NAME: usize = 30;

impl Place {
    /// A name that doesn't get in the way of the others in the file.
    pub fn named(name: &str) -> String {
        let fine = |c: &char| !c.is_control() && *c != ';';
        name.trim_start().chars().filter(fine).take(NAME).collect()
    }

    pub fn list(words: &str) -> Vec<Self> {
        let mut all: Vec<Self> = Vec::new();
        for part in words.split(';').map(str::trim) {
            let place = if part.eq_ignore_ascii_case("here") {
                Some(Self::Here)
            } else {
                let mut parts = part.splitn(3, ' ');
                let (lat, lon) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                At::parse(&format!("{lat} {lon}")).map(|at| {
                    let name = Self::named(parts.next().unwrap_or("").trim());
                    Self::Set { at, name }
                })
            };
            if let Some(p) = place
                && all.len() < PLACES
                && !all.contains(&p)
            {
                all.push(p);
            }
        }
        all
    }

    pub fn write(all: &[Self]) -> String {
        let one = |p: &Self| match p {
            Self::Here => "here".into(),
            Self::Set { at, name } => {
                format!("{:.2} {:.2} {}", at.lat, at.lon, name.trim()).trim().into()
            }
        };
        let all: Vec<String> = all.iter().map(one).collect();
        if all.is_empty() { "none".into() } else { all.join("; ") }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sky {
    #[default]
    Clear,
    Fair,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

impl Sky {
    /// From the numbers weather services have for it.
    pub fn of(code: u8) -> Self {
        match code {
            0 | 1 => Self::Clear,
            2 => Self::Fair,
            45 | 48 => Self::Fog,
            51..=67 | 80..=82 => Self::Rain,
            71..=77 | 85 | 86 => Self::Snow,
            95.. => Self::Storm,
            _ => Self::Cloudy,
        }
    }
}

/// What it's like, in a few words.
pub fn says(code: u8, day: bool) -> &'static str {
    match code {
        0 if day => "Sunny",
        0 => "Clear sky",
        1 if day => "Mostly sunny",
        1 => "Mostly clear",
        2 => "Some clouds",
        3 => "Cloudy",
        45 | 48 => "Fog",
        51..=55 => "Drizzle",
        56 | 57 | 66 | 67 => "Freezing rain",
        61 => "Light rain",
        65 => "Heavy rain",
        80 | 81 => "Showers",
        82 => "Heavy showers",
        71 => "Light snow",
        75 => "Heavy snow",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96.. => "Storm with hail",
        58..=69 => "Rain",
        70..=79 => "Snow",
        _ => "Cloudy",
    }
}

/// All of these in degrees Celsius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hour {
    /// From 0 to 23, where that is.
    pub hour: u8,
    pub warm: f32,
    pub code: u8,
    pub day: bool,
    /// How likely it rains or snows, in percent.
    pub wet: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Day {
    /// Year, month and day.
    pub date: [u16; 3],
    pub code: u8,
    pub low: f32,
    pub high: f32,
    pub wet: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forecast {
    pub warm: f32,
    pub feels: f32,
    pub code: u8,
    pub day: bool,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
    /// It's dry, but only for so many minutes.
    pub soon: Option<u32>,
    pub sun: Option<Sun>,
    /// The highest UV index of today.
    pub uv: Option<f32>,
    pub air: Option<Quality>,
}

/// Today there, in minutes since midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sun {
    Rises(u16, u16),
    /// Near the poles it stays up or down for weeks.
    Up,
    Down,
}

impl Sun {
    fn read(rise: &str, set: &str) -> Option<Self> {
        let minutes = |t: &str| -> Option<u16> {
            let (h, m) = t.get(11..16)?.split_once(':')?;
            let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
            (h < 24 && m < 60).then_some(h * 60 + m)
        };
        let (from, to) = (minutes(rise)?, minutes(set)?);
        Some(match (rise == set, from == to) {
            (true, _) => Self::Down,
            // from midnight to midnight
            (_, true) => Self::Up,
            _ => Self::Rises(from, to),
        })
    }

    /// How long it's up, if it rises at all.
    pub fn lasts(self) -> Option<String> {
        let Self::Rises(from, to) = self else { return None };
        // the sun can set after midnight
        let all = (to + 24 * 60 - from) % (24 * 60);
        Some(format!("{} h {} min", all / 60, all % 60))
    }
}

/// In words of the World Health Organization, for a whole number as it's shown.
pub fn burns(uv: f32) -> &'static str {
    match uv.round() as i32 {
        ..3 => "Low",
        3..6 => "Medium",
        6..8 => "High",
        8..11 => "Very high",
        _ => "Extreme",
    }
}

/// How good the air is, as Europe and as America count it. Low is good in both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality {
    pub europe: u16,
    pub america: u16,
}

impl Quality {
    pub fn read(answer: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(answer).ok()?;
        let number = |name: &str| {
            let n = v["current"][name].as_f64().filter(|n| (0.0..1000.0).contains(n));
            n.map(|n| n.round() as u16)
        };
        Some(Self { europe: number("european_aqi")?, america: number("us_aqi")? })
    }

    pub fn says(self, american: bool) -> (u16, &'static str) {
        if american {
            let word = match self.america {
                ..=50 => "Good",
                51..=100 => "Moderate",
                101..=150 => "Unhealthy for some",
                151..=200 => "Unhealthy",
                201..=300 => "Very unhealthy",
                _ => "Hazardous",
            };
            return (self.america, word);
        }
        let word = match self.europe {
            ..=20 => "Good",
            21..=40 => "Fair",
            41..=60 => "Moderate",
            61..=80 => "Poor",
            81..=100 => "Very poor",
            _ => "Extremely poor",
        };
        (self.europe, word)
    }
}

/// Hours and days next to each other on the page.
pub const HOURS: usize = 7;
pub const DAYS: usize = 5;

pub const SITE: &str = "https://open-meteo.com";
pub const LIST: &str = "https://www.geonames.org";
const ASK: &str = "https://api.open-meteo.com/v1/forecast";
const ASK_AIR: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";

pub fn address(at: At) -> String {
    format!(
        "{ASK}?latitude={:.2}&longitude={:.2}\
         &current=temperature_2m,apparent_temperature,weather_code,is_day\
         &hourly=temperature_2m,weather_code,is_day,precipitation_probability&forecast_hours={}\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,\
         sunrise,sunset,uv_index_max\
         &forecast_days={DAYS}&minutely_15=precipitation&forecast_minutely_15=8&timezone=auto",
        at.lat,
        at.lon,
        HOURS + 1
    )
}

/// The same place, at the part of Open-Meteo that knows about the air.
pub fn address_of_air(at: At) -> String {
    let At { lat, lon } = at;
    format!("{ASK_AIR}?latitude={lat:.2}&longitude={lon:.2}&current=european_aqi,us_aqi")
}

/// This much rain in a quarter of an hour can be felt, in millimetres.
const DROPS: f64 = 0.1;

impl Forecast {
    pub fn read(answer: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(answer).ok()?;
        let number = |v: &Value| v.as_f64().map(|n| n as f32).filter(|n| n.abs() < 100.0);
        let small = |v: &Value| v.as_f64().unwrap_or(0.0).clamp(0.0, 100.0) as u8;
        let yes = |v: &Value| v.as_i64() != Some(0);
        let now = &v["current"];
        let hours = &v["hourly"];
        let hour = |i: usize| {
            Some(Hour {
                hour: hours["time"][i].as_str()?.get(11..13)?.parse().ok()?,
                warm: number(&hours["temperature_2m"][i])?,
                code: small(&hours["weather_code"][i]),
                day: yes(&hours["is_day"][i]),
                wet: small(&hours["precipitation_probability"][i]),
            })
        };
        let days = &v["daily"];
        let day = |i: usize| {
            let mut date = days["time"][i].as_str()?.split('-').map(str::parse);
            let mut next = || date.next()?.ok();
            Some(Day {
                date: [next()?, next()?, next()?],
                code: small(&days["weather_code"][i]),
                low: number(&days["temperature_2m_min"][i])?,
                high: number(&days["temperature_2m_max"][i])?,
                wet: small(&days["precipitation_probability_max"][i]),
            })
        };
        let rain = v["minutely_15"]["precipitation"].as_array();
        let wet = |v: &Value| v.as_f64().unwrap_or(0.0) >= DROPS;
        let first = rain.and_then(|r| r.iter().position(wet));
        let code = small(&now["weather_code"]);
        Some(Self {
            warm: number(&now["temperature_2m"])?,
            feels: number(&now["apparent_temperature"]).or(number(&now["temperature_2m"]))?,
            code,
            day: yes(&now["is_day"]),
            // the first one is now
            hours: (1..=HOURS).map_while(hour).collect(),
            days: (0..DAYS).map_while(day).collect(),
            soon: first
                .filter(|i| *i > 0 && !matches!(Sky::of(code), Sky::Rain | Sky::Snow | Sky::Storm))
                .map(|i| i as u32 * 15),
            sun: days["sunrise"][0]
                .as_str()
                .zip(days["sunset"][0].as_str())
                .and_then(|(rise, set)| Sun::read(rise, set)),
            uv: number(&days["uv_index_max"][0]).filter(|uv| *uv >= 0.0),
            air: None,
        })
    }

    /// What's on its way, in a few words.
    pub fn warns(&self) -> Option<String> {
        let soon = self.soon?;
        let next = self.hours.iter().take(2).map(|h| Sky::of(h.code));
        let what = if next.into_iter().any(|s| s == Sky::Snow) { "Snow" } else { "Rain" };
        Some(match soon {
            60 => format!("{what} in about an hour"),
            s if s > 60 => format!("{what} in over an hour"),
            s => format!("{what} in about {s} minutes"),
        })
    }

    /// Something made up, to look at.
    pub fn sample() -> Self {
        let hour = |(i, (warm, code, wet)): (usize, (f32, u8, u8))| {
            let hour = 14 + i as u8;
            Hour { hour, warm, code, day: hour < 19, wet }
        };
        let hours = [
            (21.0, 2, 0),
            (20.0, 3, 10),
            (18.0, 61, 65),
            (17.0, 63, 80),
            (16.0, 2, 20),
            (15.0, 1, 0),
            (14.0, 0, 0),
        ];
        let day = |(i, (code, low, high, wet)): (usize, (u8, f32, f32, u8))| Day {
            date: [2026, 6, 12 + i as u16],
            code,
            low,
            high,
            wet,
        };
        let days = [
            (61, 12.0, 22.0, 80),
            (0, 11.0, 24.0, 0),
            (95, 14.0, 26.0, 70),
            (3, 13.0, 19.0, 15),
            (45, 9.0, 17.0, 5),
        ];
        Self {
            warm: 21.4,
            feels: 20.0,
            code: 1,
            day: true,
            hours: hours.into_iter().enumerate().map(hour).collect(),
            days: days.into_iter().enumerate().map(day).collect(),
            soon: Some(45),
            sun: Some(Sun::Rises(6 * 60 + 2, 21 * 60 + 9)),
            uv: Some(6.6),
            air: Some(Quality { europe: 18, america: 32 }),
        }
    }
}

/// Degrees the way they're wanted, without a minus before a 0.
pub fn degrees(celsius: f32, fahrenheit: bool) -> String {
    let v = if fahrenheit { celsius * 1.8 + 32.0 } else { celsius };
    format!("{}°", v.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lat: f32, lon: f32) -> At {
        At { lat, lon }
    }

    #[test]
    fn an_old_forecast_goes_without_internet() {
        let mut t = Tries::new(0.0);
        assert!(t.next() == AGAIN && !t.holds(1.0));
        t.came(2.0);
        assert!(t.next() == FRESH && t.holds(2.0));
        // no answer from here on, however often it's asked for
        let mut now = t.next();
        while now < 2.0 + 4.0 * FRESH {
            assert!(t.holds(now));
            t.ask(now);
            assert_eq!(t.next(), now + AGAIN);
            now = t.next();
        }
        assert!(!t.holds(now));
        t.ask(now);
        t.came(now + 1.0);
        assert!(t.next() == now + FRESH && t.holds(now + 1.0));
    }

    #[test]
    fn finds_the_town_in_an_address() {
        let of = |a: &str| within(a).map_or(String::new(), |t| format!("{}, {}", t.name, t.land));
        for (address, is) in [
            ("Harbour Hotel, Quay 1, Porto, Portugal", "Porto, Portugal"),
            ("Café Milano, Via Torino 3, 00184 Roma RM, Italia", "Rome, Italy"),
            ("Marienplatz 1, 80331 München", "Munich, Germany"),
            ("Rome", "Rome, Italy"),
            ("12 Main St, Columbus, GA 31901, USA", "Columbus, Georgia"),
            ("5 Broad St, Portland, OR", "Portland, Oregon"),
            ("Valencia, España", "Valencia, Spain"),
            // that could be anywhere
            ("Valencia", ""),
            ("Room 4", ""),
            ("Main Street 4", ""),
            ("", ""),
            ("é, ;(", ""),
        ] {
            assert_eq!(of(address), is, "{address}");
        }
    }

    #[test]
    fn the_list_is_whole() {
        assert!(towns().count() > 60_000);
        assert!(towns().all(|t| !t.name.is_empty() && !t.land.is_empty()));
        assert!(towns().zip(towns().skip(1)).all(|(a, b)| a.people >= b.people));
    }

    #[test]
    fn a_town_stands_for_everyone_in_it() {
        let name = |lat, lon| town(at(lat, lon)).map(|t| t.name);
        // the middle, the Olympic park and the zoo
        for (lat, lon) in [(48.137, 11.575), (48.175, 11.552), (48.097, 11.554)] {
            assert_eq!(name(lat, lon), Some("Munich"));
            let (told, name) = Near::Town.told(at(lat, lon));
            assert_eq!((told, &*name), (at(48.14, 11.58), "Munich"));
        }
        // neighbours of its own
        assert_eq!(name(48.26, 11.434), Some("Dachau"));
        assert_eq!(name(48.306, 11.907), Some("Erding"));
        // and the middle of the Atlantic
        assert_eq!(name(40.0, -40.0), None);
        assert_eq!(Near::Town.told(at(40.123, -40.456)), (at(40.1, -40.5), String::new()));
        assert_eq!(Near::Exact.told(at(48.13743, 11.57549)).0, at(48.14, 11.58));
    }

    #[test]
    fn finds_towns_by_what_people_call_them() {
        let first = |words| search(words, 5).first().map(|t| (t.name, t.land));
        for words in ["munic", "München", "munchen", "Muenchen"] {
            assert_eq!(first(words), Some(("Munich", "Germany")), "{words}");
        }
        assert_eq!(first("cologne"), Some(("Köln", "Germany")));
        assert_eq!(first("porto"), Some(("Porto", "Portugal")));
        assert_eq!(first("são pa"), first("sao pa"));
        assert_eq!(first("springfield, ill"), Some(("Springfield", "Illinois")));
        assert_eq!(first("Paris, Texas"), Some(("Paris", "Texas")));
        assert_eq!(first("東京"), None);
        let zone = |words| search(words, 1).first().map_or("", |t| t.zone);
        assert_eq!(zone("tokyo"), "Tokyo Standard Time");
        assert_eq!(zone("kolkata"), "India Standard Time");
        assert_eq!(zone("new york city"), "Eastern Standard Time");
        assert!(towns().all(|t| !t.zone.is_empty()));
        assert!(search("", 5).is_empty() && search(", germany", 5).is_empty());
        assert_eq!(search("san", 5).len(), 5);
    }

    #[test]
    fn places_come_back_the_same() {
        let set = |lat, lon, name: &str| Place::Set { at: at(lat, lon), name: name.into() };
        let all = [set(48.14, 11.58, "At home"), Place::Here, set(-33.87, 151.21, "")];
        assert_eq!(Place::write(&all), "48.14 11.58 At home; here; -33.87 151.21");
        assert_eq!(Place::list(&Place::write(&all)), all);
        assert_eq!(Place::list(&Place::write(&[])), []);
        assert_eq!(Place::list("here; here; 95 3 North; x y z; "), [Place::Here]);
        assert_eq!(Place::list(&"1 2 a;".repeat(20)).len(), 1);
        let many: String = (0..20).map(|i| format!("1 {i} a;")).collect();
        assert_eq!(Place::list(&many).len(), PLACES);
        assert_eq!(Place::named("  a;b\nc"), "abc");
    }

    #[test]
    fn numbers_are_a_place_too() {
        assert_eq!(At::parse("48.14, 11.58"), Some(at(48.14, 11.58)));
        assert_eq!(At::parse("-33.87 151.21"), Some(at(-33.87, 151.21)));
        for not in ["", "48", "91, 0", "0, 181", "1, 2, 3", "Paris, Texas", "nan nan"] {
            assert_eq!(At::parse(not), None, "{not}");
        }
        assert!((at(48.14, 11.58).away(at(52.52, 13.41)) - 504.0).abs() < 5.0);
    }

    const ANSWER: &str = r#"{"current":{"time":"2026-12-25T13:15","temperature_2m":-0.4,
        "apparent_temperature":-4.2,"weather_code":3,"is_day":1},
        "hourly":{"time":["2026-12-25T13:00","2026-12-25T14:00","2026-12-25T15:00"],
        "temperature_2m":[0.1,0.9,null],"weather_code":[3,71,61],"is_day":[1,1,0],
        "precipitation_probability":[0,55,100]},
        "daily":{"time":["2026-12-25"],"weather_code":[71],"temperature_2m_max":[1.2],
        "temperature_2m_min":[-3.6],"precipitation_probability_max":[90],
        "sunrise":["2026-12-25T08:02"],"sunset":["2026-12-25T16:25"],"uv_index_max":[0.4]},
        "minutely_15":{"time":[],"precipitation":[0.0,0.04,0.3,1.0]}}"#;

    #[test]
    fn reads_a_forecast() {
        let f = Forecast::read(ANSWER.as_bytes()).unwrap();
        assert_eq!((f.warm, f.feels, f.code, f.day), (-0.4, -4.2, 3, true));
        // not the one that's now, nor what isn't known
        assert_eq!(f.hours, [Hour { hour: 14, warm: 0.9, code: 71, day: true, wet: 55 }]);
        let day = Day { date: [2026, 12, 25], code: 71, low: -3.6, high: 1.2, wet: 90 };
        assert_eq!(f.days, [day]);
        assert_eq!((f.sun, f.uv, f.air), (Some(Sun::Rises(482, 985)), Some(0.4), None));
        assert_eq!(f.warns().as_deref(), Some("Snow in about 30 minutes"));
        assert_eq!(Forecast::read(b"{\"error\":true}"), None);
        // whoever is out in the rain knows
        let raining = ANSWER.replace(r#""weather_code":3,"#, r#""weather_code":61,"#);
        assert_eq!(Forecast::read(raining.as_bytes()).unwrap().warns(), None);
    }

    #[test]
    fn the_sun_can_stay_away() {
        let read = |rise, set| Sun::read(rise, set);
        let day = read("2026-12-25T08:02", "2026-12-25T16:25").unwrap();
        assert_eq!(day.lasts().unwrap(), "8 h 23 min");
        // as Open-Meteo says it for Svalbard, in winter and in summer
        let (down, up) = ("2026-12-27T00:00", ["2026-06-20T00:00", "2026-06-21T00:00"]);
        assert_eq!((read(down, down), read(up[0], up[1])), (Some(Sun::Down), Some(Sun::Up)));
        assert_eq!((Sun::Down.lasts(), Sun::Up.lasts()), (None, None));
        // and in between, after midnight
        let late = read("2026-05-20T01:30", "2026-05-21T00:15").unwrap();
        assert_eq!(late.lasts().unwrap(), "22 h 45 min");
        assert_eq!((read("", ""), read("2026-12-25T99:99", "x")), (None, None));
    }

    #[test]
    fn the_air_has_a_number_and_a_word() {
        let of = |text: &str| Quality::read(text.as_bytes());
        let air = of(r#"{"current":{"european_aqi":18,"us_aqi":60}}"#).unwrap();
        assert_eq!((air.says(false), air.says(true)), ((18, "Good"), (60, "Moderate")));
        for bad in ["", "{}", r#"{"current":{"european_aqi":null,"us_aqi":60}}"#] {
            assert_eq!(of(bad), None, "{bad}");
        }
        // what's shown as a 3 is no 2
        assert_eq!((burns(2.4), burns(2.5), burns(11.0)), ("Low", "Medium", "Extreme"));
    }

    #[test]
    fn degrees_are_written_as_wanted() {
        assert_eq!(degrees(-0.4, false), "0°");
        assert_eq!(degrees(21.5, false), "22°");
        assert_eq!(degrees(-40.0, true), "-40°");
        assert_eq!(degrees(20.0, true), "68°");
    }

    #[test]
    fn asks_for_no_more_than_the_town() {
        let a = address(at(48.14, 11.58));
        assert!(a.starts_with("https://api.open-meteo.com/v1/forecast?latitude=48.14&"));
        assert!(a.contains("longitude=11.58&") && !a.contains(' '));
        let a = address_of_air(at(48.14, 11.58));
        assert!(a.starts_with("https://air-quality-api.open-meteo.com/v1/air-quality?"));
        assert!(a.contains("latitude=48.14&longitude=11.58&") && !a.contains(' '));
    }
}
