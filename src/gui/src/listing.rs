//! Lists files like `eza -bl --no-user --time-style=long-iso`: permissions, size, time and
//! name. There are no users, everything belongs to root.

use crate::canvas::Color;
use crate::files::{Entry, Kind};
use crate::text::{Line, PLAIN};

const BLUE: Color = 0x5c9dff;
const CYAN: Color = 0x56b6c2;
pub const GREEN: Color = 0x87c97f;
pub const YELLOW: Color = 0xe5c07b;
pub const RED: Color = 0xe06c75;
pub const GREY: Color = 0x5c6577;

/// One line for each entry, sorted by name. Hidden ones are left out.
pub fn list(mut entries: Vec<Entry>) -> Vec<Line> {
    entries.retain(|entry| !entry.name.starts_with('.'));
    entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
    lines(&entries)
}

pub fn lines(entries: &[Entry]) -> Vec<Line> {
    let widest = |text: fn(&Entry) -> String| {
        entries.iter().map(|entry| text(entry).chars().count()).max().unwrap_or(0)
    };
    let sizes = widest(size);

    let line = |entry: &Entry| {
        let mut line = permissions(entry);
        let size = size(entry);
        let color = if size == "-" { GREY } else { GREEN };
        line.push((format!(" {size:>sizes$}"), color));
        line.push((format!(" {} ", time(entry.modified)), BLUE));
        let color = match entry.kind {
            Kind::Folder => BLUE,
            Kind::Link => CYAN,
            Kind::CharDevice | Kind::BlockDevice | Kind::Pipe => YELLOW,
            Kind::Socket => RED,
            Kind::File if entry.mode & 0o111 != 0 => GREEN,
            Kind::File => PLAIN,
        };
        line.push((entry.name.clone(), color));
        if let Some(target) = &entry.target {
            line.push((" -> ".into(), GREY));
            line.push((target.clone(), CYAN));
        }
        line
    };
    entries.iter().map(line).collect()
}

/// Such as "drwxr-xr-x", one color per letter.
fn permissions(entry: &Entry) -> Line {
    let (kind, color) = match entry.kind {
        Kind::File => ('.', PLAIN),
        Kind::Folder => ('d', BLUE),
        Kind::Link => ('l', CYAN),
        Kind::CharDevice => ('c', YELLOW),
        Kind::BlockDevice => ('b', YELLOW),
        Kind::Pipe => ('|', YELLOW),
        Kind::Socket => ('s', RED),
    };
    let mut line = vec![(kind.to_string(), color)];
    let mode = entry.mode;
    // Shifts for user, group and others; each has a special bit that shows up as its x.
    for (shift, special_bit, special) in [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
        let executable = mode >> shift & 1 != 0;
        let last = match (mode & special_bit != 0, executable) {
            (false, _) => 'x',
            (true, true) => special,
            (true, false) => special.to_ascii_uppercase(),
        };
        let letters = [
            (mode >> shift & 4 != 0, 'r', YELLOW),
            (mode >> shift & 2 != 0, 'w', RED),
            (executable || last != 'x', last, GREEN),
        ];
        line.extend(letters.map(|(on, letter, color)| match on {
            true => (letter.to_string(), color),
            false => ("-".into(), GREY),
        }));
    }
    line
}

/// Such as "517" or "1,3Ki". Only files have one; devices show their numbers instead.
pub fn size(entry: &Entry) -> String {
    match entry.kind {
        Kind::File => {}
        Kind::CharDevice | Kind::BlockDevice => {
            return format!("{},{}", entry.device.0, entry.device.1);
        }
        _ => return "-".into(),
    }
    short(entry.size)
}

/// A number of bytes, such as "517" or "1,3Ki".
pub fn short(bytes: u64) -> String {
    if bytes < 1024 {
        return bytes.to_string();
    }
    let mut size = bytes as f64;
    let mut unit = "";
    for larger in ["Ki", "Mi", "Gi", "Ti", "Pi", "Ei"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = larger;
    }
    let decimals = if size < 10.0 { 1 } else { 0 };
    format!("{size:.decimals$}{unit}").replace('.', ",")
}

/// Such as "2026-12-25 01:04", in UTC.
pub fn time(seconds: i64) -> String {
    let (days, seconds) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    // Count from March of the year 0, so that leap days are at the end of a year. After
    // 400 years, which are 146097 days, the calendar repeats.
    let days = days + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::entry;

    fn text(line: &Line) -> String {
        line.iter().map(|(text, _)| text.as_str()).collect()
    }

    #[test]
    fn looks_like_eza() {
        let entries = vec![
            entry("packages", Kind::File, 0o644, 2253),
            Entry { target: Some("usr/bin".into()), ..entry("bin", Kind::Link, 0o777, 7) },
            entry("cc.sh", Kind::File, 0o755, 517),
            entry(".git", Kind::Folder, 0o755, 4096),
            entry("Build", Kind::Folder, 0o755, 4096),
        ];
        let lines: Vec<String> = list(entries).iter().map(text).collect();
        assert_eq!(
            lines,
            [
                "lrwxrwxrwx     - 2026-12-25 01:04 bin -> usr/bin",
                "drwxr-xr-x     - 2026-12-25 01:04 Build",
                ".rwxr-xr-x   517 2026-12-25 01:04 cc.sh",
                ".rw-r--r-- 2,2Ki 2026-12-25 01:04 packages",
            ]
        );
    }

    #[test]
    fn special_permissions_and_devices() {
        let first = |entry: Entry| text(&lines(&[entry])[0])[..16].to_string();
        assert_eq!(first(entry("tmp", Kind::Folder, 0o1777, 0)), "drwxrwxrwt - 202");
        assert_eq!(first(entry("su", Kind::File, 0o4644, 5)), ".rwSr--r-- 5 202");
        let null = Entry { device: (1, 3), ..entry("null", Kind::CharDevice, 0o666, 0) };
        assert_eq!(first(null), "crw-rw-rw- 1,3 2");
    }

    #[test]
    fn sizes_are_short() {
        let size = |size| super::size(&entry("", Kind::File, 0, size));
        assert_eq!([size(0), size(1023), size(1024)], ["0", "1023", "1,0Ki"]);
        assert_eq!([size(20_000), size(5_538_816)], ["20Ki", "5,3Mi"]);
    }

    #[test]
    fn times_are_right_around_leap_days_and_before_1970() {
        assert_eq!(time(0), "1970-01-01 00:00");
        assert_eq!(time(-60), "1969-12-31 23:59");
        assert_eq!(time(951_782_400), "2000-02-29 00:00");
        assert_eq!(time(1_709_251_199), "2024-02-29 23:59");
        assert_eq!(time(1_709_251_200), "2024-03-01 00:00");
        assert_eq!(time(1_735_689_599), "2024-12-31 23:59");
    }
}
