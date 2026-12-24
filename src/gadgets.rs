//! Bluetooth headphones, mice and the like, and what's left in their batteries.
//! Windows lists each of them several times over, once for everything it can do.

/// One entry in Windows' list.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub percent: Option<u8>,
    pub connected: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gadget {
    /// The same every time it connects.
    pub address: String,
    pub name: String,
    pub percent: u8,
}

const LOW: u8 = 20;

/// The twelve digits every Bluetooth device has, somewhere in its entry's id.
fn address(id: &str) -> Option<String> {
    let runs = id.split(|c: char| !c.is_ascii_hexdigit());
    // the profile's own number also ends in twelve such digits
    let mut found = runs.filter(|r| r.len() == 12 && !r.eq_ignore_ascii_case("00805F9B34FB"));
    found.next_back().map(str::to_uppercase)
}

/// The ones that are connected and say how full they are.
pub fn join(entries: &[Entry]) -> Vec<Gadget> {
    let mut list: Vec<(Gadget, bool, bool)> = Vec::new();
    for e in entries {
        let Some(address) = address(&e.id) else { continue };
        let i = list.iter().position(|(g, ..)| g.address == address).unwrap_or_else(|| {
            let gadget = Gadget { address, name: String::new(), percent: 0 };
            list.push((gadget, false, false));
            list.len() - 1
        });
        let (g, known, connected) = &mut list[i];
        if let Some(p) = e.percent.filter(|p| *p <= 100) {
            (g.percent, *known) = (p, true);
        }
        *connected |= e.connected == Some(true);
        // "Buds Hands-Free AG" and "Buds Avrcp Transport" are both just "Buds"
        if !e.name.is_empty() && (g.name.is_empty() || e.name.len() < g.name.len()) {
            g.name = e.name.clone();
        }
    }
    let ready = list.into_iter().filter(|(g, known, there)| *known && *there && !g.name.is_empty());
    ready.map(|(g, ..)| g).collect()
}

/// One that just connected, or just now got low.
pub fn news<'a>(before: &[Gadget], now: &'a [Gadget]) -> Option<&'a Gadget> {
    now.iter().find(|g| match before.iter().find(|b| b.address == g.address) {
        Some(b) => b.percent > LOW && g.percent <= LOW,
        None => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, percent: Option<u8>, connected: Option<bool>) -> Entry {
        Entry { id: id.into(), name: name.into(), percent, connected }
    }

    #[test]
    fn many_entries_make_one_gadget() {
        let hands_free = r"BTHENUM\{0000111E-0000-1000-8000-00805F9B34FB}_VID&0001054C_PID&0D58\7&1A2B&0&94DB56AABBCC_C00000000";
        let list = [
            entry(hands_free, "WH-1000XM4 Hands-Free AG", Some(80), None),
            entry(
                r"BTHENUM\DEV_94DB56AABBCC\7&1A2B&0&BLUETOOTHDEVICE_94DB56AABBCC",
                "WH-1000XM4",
                None,
                Some(true),
            ),
            // switched off, and one that doesn't say
            entry(r"BTHLE\DEV_D0D1D2D3D4D5\8&2", "MX Master", Some(55), Some(false)),
            entry(r"BTHENUM\DEV_001122334455\7", "Speaker", None, Some(true)),
        ];
        let found = join(&list);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].name.as_str(), found[0].percent), ("WH-1000XM4", 80));
        assert_eq!(found[0].address, "94DB56AABBCC");
    }

    #[test]
    fn speaks_up_only_when_it_matters() {
        let g = |a: &str, percent| Gadget { address: a.into(), name: a.into(), percent };
        assert_eq!(news(&[], &[g("a", 90)]), Some(&g("a", 90)));
        assert_eq!(news(&[g("a", 90)], &[g("a", 80)]), None);
        assert_eq!(news(&[g("a", 30)], &[g("a", 20)]), Some(&g("a", 20)));
        assert_eq!(news(&[g("a", 20)], &[g("a", 10)]), None);
        assert_eq!(news(&[g("a", 20)], &[]), None);
    }
}
