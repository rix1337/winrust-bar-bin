//! What is in the bin, as the panel shows it: the files when there are few, else their types. Nothing in here touches Windows.

/// This many rows fit in the panel.
pub const ROWS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub bytes: u64,
    pub when: u64, // deleted at, in Windows' own unit
    pub folder: bool,
}

/// What a row's picture and type name go by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind { Folder, Ext(String), Other }

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    One { kind: Kind, name: String, bytes: u64 },
    Many { kind: Kind, count: u64, bytes: u64 },
}

impl Row {
    pub fn kind(&self) -> &Kind {
        match self { Row::One { kind, .. } | Row::Many { kind, .. } => kind }
    }
}

/// One of the bin's `$I...` files: the path something was deleted from, its size, and when that was.
pub fn parse(b: &[u8]) -> Option<(String, u64, u64)> {
    let number = |at: usize| b.get(at..at + 8).and_then(|v| v.try_into().ok()).map(u64::from_le_bytes);
    let path = match number(0)? {
        1 => b.get(24..)?,  // up to Windows 8.1: 260 characters, filled up with zeros
        2 => b.get(28..)?, // from Windows 10 on: after its length
        _ => return None,
    };
    let path: Vec<u16> = path.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
    (!path.is_empty()).then_some((String::from_utf16_lossy(&path), number(8)?, number(16)?))
}

/// The last part of a path from Windows, or all of it for a whole drive.
pub fn name(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().filter(|n| !n.is_empty()).unwrap_or(path)
}

fn kind(i: &Item) -> Kind {
    if i.folder { return Kind::Folder; }
    Kind::Ext(i.name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default())
}

/// The files, the newest first, when they fit. Else what kinds there are, the biggest first, and the last row for the rest.
pub fn rows(mut items: Vec<Item>) -> Vec<Row> {
    if items.len() <= ROWS {
        items.sort_by_key(|i| std::cmp::Reverse(i.when));
        return items.into_iter().map(|i| Row::One { kind: kind(&i), bytes: i.bytes, name: i.name }).collect();
    }
    let mut kinds: std::collections::HashMap<String, (Kind, u64, u64)> = Default::default();
    for i in &items {
        let k = kind(i);
        let id = if let Kind::Ext(e) = &k { format!(".{e}") } else { String::new() };
        let e = kinds.entry(id).or_insert((k, 0, 0));
        e.1 += 1;
        e.2 = e.2.saturating_add(i.bytes);
    }
    let mut all: Vec<_> = kinds.into_iter().collect();
    all.sort_by(|(a, x), (b, y)| (y.2, y.1, a).cmp(&(x.2, x.1, b)));
    let mut all: Vec<_> = all.into_iter().map(|(_, (kind, count, bytes))| Row::Many { kind, count, bytes }).collect();
    if all.len() > ROWS {
        let rest = all.split_off(ROWS - 1);
        let sum = |f: fn(&Row) -> u64| rest.iter().map(f).fold(0u64, u64::saturating_add);
        all.push(Row::Many {
            kind: Kind::Other,
            count: sum(|r| if let Row::Many { count, .. } = r { *count } else { 1 }),
            bytes: sum(|r| match r { Row::Many { bytes, .. } | Row::One { bytes, .. } => *bytes }),
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: u64, when: u64) -> Item { Item { name: name.into(), bytes, when, folder: false } }

    fn info(version: u64, path: &str) -> Vec<u8> {
        let p: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut b: Vec<u8> = [version, 1234, 99].iter().flat_map(|n| n.to_le_bytes()).collect();
        if version == 2 { b.extend((p.len() as u32).to_le_bytes()); }
        b.extend(p.iter().flat_map(|c| c.to_le_bytes()));
        if version == 1 { b.resize(544, 0); }
        b
    }

    #[test]
    fn windows_own_notes_are_read() {
        for v in [1, 2] {
            assert_eq!(parse(&info(v, r"C:\Users\Ada\Größe.txt")), Some((r"C:\Users\Ada\Größe.txt".into(), 1234, 99)), "version {v}");
        }
        assert_eq!(parse(&info(3, "x")), None);
        assert_eq!(parse(&info(2, "")), None);
        for n in 0..28 { assert_eq!(parse(&info(2, "x")[..n]), None, "{n} bytes"); }
        assert_eq!((name(r"C:\a\b.txt"), name(r"C:\a\"), name(r"D:\")), ("b.txt", "a", "D:"));
    }

    #[test]
    fn few_files_are_listed_the_newest_first() {
        let r = rows(vec![file("old.TXT", 1, 1), Item { folder: true, ..file("a.b", 5, 3) }, file("README", 2, 2)]);
        assert_eq!(r, [
            Row::One { kind: Kind::Folder, name: "a.b".into(), bytes: 5 },
            Row::One { kind: Kind::Ext("".into()), name: "README".into(), bytes: 2 },
            Row::One { kind: Kind::Ext("txt".into()), name: "old.TXT".into(), bytes: 1 },
        ]);
        assert_eq!(rows(vec![]), []);
    }

    #[test]
    fn many_files_are_counted_by_type() {
        let mut all: Vec<Item> = (0..5).map(|i| file(&format!("{i}.JPG"), 100, i)).collect();
        all.extend([file("a.jpg", 100, 9), file("b.txt", 1, 9)]);
        assert_eq!(rows(all), [Row::Many { kind: Kind::Ext("jpg".into()), count: 6, bytes: 600 }, Row::Many { kind: Kind::Ext("txt".into()), count: 1, bytes: 1 }]);
    }

    #[test]
    fn too_many_types_share_the_last_row() {
        let r = rows((1..=9).map(|i| file(&format!("x.e{i}"), i, 0)).collect());
        assert_eq!(r.len(), ROWS);
        assert_eq!(r[0], Row::Many { kind: Kind::Ext("e9".into()), count: 1, bytes: 9 });
        assert_eq!(r[ROWS - 1], Row::Many { kind: Kind::Other, count: 4, bytes: 1 + 2 + 3 + 4 });
    }
}
