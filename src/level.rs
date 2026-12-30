//! How full the bin is: the five states the icon can show.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Empty, Quarter, Half, ThreeQuarters, Full }

#[cfg_attr(not(test), allow(dead_code))] // the tests and examples/icons.rs go through all of them
pub const ALL: [Level; 5] = [Level::Empty, Level::Quarter, Level::Half, Level::ThreeQuarters, Level::Full];

/// Percent of `capacity` in use. A bin with anything in it is never 0 %, and an unknown capacity counts as a full bin.
pub fn percent(items: u64, bytes: u64, capacity: u64) -> u32 {
    if items == 0 {
        return 0;
    }
    if capacity == 0 {
        return 100;
    }
    ((bytes as u128 * 100 / capacity as u128).min(100) as u32).max(1)
}

/// The nearest of the five states. Only a bin without items is `Empty`.
pub fn level(percent: u32) -> Level {
    match percent {
        0 => Level::Empty,
        1..=37 => Level::Quarter,
        38..=62 => Level::Half,
        63..=87 => Level::ThreeQuarters,
        _ => Level::Full,
    }
}

/// What Windows gives a drive's bin until the user changes it: 10 % of the first 40 GB and 5 % of the rest.
pub fn default_capacity(drive_bytes: u64) -> u64 {
    const FIRST: u64 = 40 << 30;
    drive_bytes.min(FIRST) / 10 + drive_bytes.saturating_sub(FIRST) / 20
}

/// "1.4 GB", with the decimal separator of the language left as a point.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut u) = (bytes as f64, 0);
    while v >= 999.5 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 || v >= 9.95 { format!("{v:.0} {}", UNITS[u]) } else { format!("{v:.1} {}", UNITS[u]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bin_without_items_is_empty() {
        assert_eq!(level(percent(0, 0, 100)), Level::Empty);
        assert_eq!(level(percent(1, 0, 1 << 40)), Level::Quarter); // an empty file is an item too
        assert_eq!(level(percent(3, 10, 0)), Level::Full);
    }

    #[test]
    fn the_nearest_state_is_shown() {
        for (p, l) in [(1, Level::Quarter), (37, Level::Quarter), (38, Level::Half), (62, Level::Half), (63, Level::ThreeQuarters), (87, Level::ThreeQuarters), (88, Level::Full), (100, Level::Full)] {
            assert_eq!(level(p), l, "{p}");
        }
        assert_eq!(percent(1, u64::MAX, 1), 100);
    }

    #[test]
    fn windows_default_bin_size() {
        assert_eq!(default_capacity(40 << 30), 4 << 30);
        assert_eq!(default_capacity(100 << 30), (4 << 30) + (3 << 30));
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(1023), "1.0 KB");
        assert_eq!(size(1536), "1.5 KB");
        assert_eq!(size(340 << 20), "340 MB");
        assert_eq!(size(1 << 40), "1.0 TB");
    }
}
