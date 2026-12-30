//! `bar-bin.ini`: every setting, and any text the user wants to say differently.
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// What a double click does: `false` opens the bin, `true` empties it.
    pub double_empties: bool,
    pub confirm: bool,
    pub progress: bool,
    pub sound: bool,
    /// Seconds between two looks at the bin, 1 to 60.
    pub every: u32,
    /// The size in MB that counts as full. 0: what Windows allows the bins to hold.
    pub full_mb: u64,
    pub color: bool,
    /// The user's own icon files, in the order of `level::ALL`. Empty: the built-in icon.
    pub icons: [String; 5],
    /// Texts by key, instead of the built-in translation.
    pub texts: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self { double_empties: false, confirm: true, progress: true, sound: true, every: 5, full_mb: 0, color: false, icons: Default::default(), texts: BTreeMap::new() }
    }
}

pub const ICON_KEYS: [&str; 5] = ["Empty", "25", "50", "75", "Full"];

fn on(v: &str, default: bool) -> bool {
    match v.to_ascii_lowercase().as_str() {
        "1" | "yes" | "true" | "on" => true,
        "0" | "no" | "false" | "off" => false,
        _ => default,
    }
}

/// Unknown keys are skipped and a value that makes no sense keeps the default, so a typo cannot stop the program.
pub fn parse(text: &str) -> Config {
    let d = Config::default();
    let mut c = d.clone();
    let mut section = String::new();
    for line in text.trim_start_matches('\u{FEFF}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with([';', '#']) {
            continue;
        }
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = s.trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else { continue };
        match (section.as_str(), k.to_ascii_lowercase().as_str()) {
            ("configure", "doubleclick") => c.double_empties = v.eq_ignore_ascii_case("empty"),
            ("configure", "confirm") => c.confirm = on(v, d.confirm),
            ("configure", "progress") => c.progress = on(v, d.progress),
            ("configure", "sound") => c.sound = on(v, d.sound),
            ("configure", "updateseconds") => c.every = v.parse().map_or(d.every, |n: u32| n.clamp(1, 60)),
            ("configure", "fullsizemb") => c.full_mb = v.parse().unwrap_or(d.full_mb),
            ("icons", "look") => c.color = v.eq_ignore_ascii_case("color"),
            ("icons", key) => {
                if let Some(i) = ICON_KEYS.iter().position(|n| n.eq_ignore_ascii_case(key)) {
                    c.icons[i] = v.trim_matches('"').to_string();
                }
            }
            ("text", _) if !v.is_empty() => { c.texts.insert(k.to_string(), v.to_string()); }
            _ => {}
        }
    }
    c
}

/// The whole file. `defaults`: every text key with its built-in text, written as comments that show what can be changed.
pub fn write(c: &Config, defaults: &[(&str, &str)]) -> String {
    let n = |b: bool| b as u8;
    let mut s = String::from("; Bar Bin settings. A saved change takes effect within a few seconds.\n");
    s += &format!(
        "\n[Configure]\n; DoubleClick: open or empty. UpdateSeconds: 1 to 60. FullSizeMB: 0 = the size Windows allows.\nDoubleClick={}\nConfirm={}\nProgress={}\nSound={}\nUpdateSeconds={}\nFullSizeMB={}\n",
        if c.double_empties { "empty" } else { "open" }, n(c.confirm), n(c.progress), n(c.sound), c.every, c.full_mb
    );
    s += &format!("\n[Icons]\n; Look: auto or color. The others take the path of an .ico file; empty = built-in.\nLook={}\n", if c.color { "color" } else { "auto" });
    for (k, v) in ICON_KEYS.iter().zip(&c.icons) {
        s += &format!("{k}={v}\n");
    }
    s += "\n[Text]\n; Remove the ; in front of a line to change or translate that text.\n";
    for (k, v) in defaults {
        match c.texts.get(*k) {
            Some(own) => s += &format!("{k}={own}\n"),
            None => s += &format!(";{k}={v}\n"),
        }
    }
    s
}

/// Which file of a theme folder belongs to which level, going by the names: "empty", "25", "50", "75", "full" (or "100").
pub fn theme_files(names: &[String]) -> [Option<usize>; 5] {
    let stems: Vec<(usize, String)> = names.iter().enumerate()
        .filter_map(|(i, n)| n.to_lowercase().strip_suffix(".ico").map(|s| (i, s.to_string()))).collect();
    let find = |words: &[&str]| words.iter().find_map(|w| {
        // the name itself first ("full.ico"), then the one that ends in it ("glass-full.ico"), then anywhere
        stems.iter().find(|(_, s)| s == w).or_else(|| stems.iter().find(|(_, s)| s.ends_with(w))).or_else(|| stems.iter().find(|(_, s)| s.contains(w))).map(|(i, _)| *i)
    });
    [find(&["empty"]), find(&["25"]), find(&["50"]), find(&["75"]), find(&["full", "100"])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_reads_back_the_same() {
        let mut c = Config { double_empties: true, confirm: false, progress: false, sound: false, every: 60, full_mb: 2048, color: true, ..Default::default() };
        c.icons[4] = r"C:\my icons\full.ico".into();
        c.texts.insert("Open".into(), "Aufmachen".into());
        assert_eq!(parse(&write(&c, &[("Open", "Open"), ("Exit", "Exit")])), c);
        assert_eq!(parse(&write(&Config::default(), &[("Open", "Open")])), Config::default());
    }

    #[test]
    fn mistakes_keep_the_defaults() {
        let c = parse("\u{FEFF}[Configure]\nUpdateSeconds=soon\nConfirm=maybe\nFullSizeMB=-1\nnonsense\n[Icons]\n30=x.ico\n");
        assert_eq!(c, Config::default());
        assert_eq!(parse("[configure]\nupdateseconds = 0").every, 1);
        assert_eq!(parse("[configure]\nupdateseconds = 900").every, 60);
    }

    #[test]
    fn a_theme_is_found_by_its_file_names() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(theme_files(&names(&["25.ico", "50.ico", "75.ico", "empty.ico", "full.ico"])), [Some(3), Some(0), Some(1), Some(2), Some(4)]);
        assert_eq!(theme_files(&names(&["Glass-Full.ICO", "Glass-25.ico", "readme.txt"])), [None, Some(1), None, None, Some(0)]);
        assert_eq!(theme_files(&names(&["notes.txt"])), [None; 5]);
    }
}
