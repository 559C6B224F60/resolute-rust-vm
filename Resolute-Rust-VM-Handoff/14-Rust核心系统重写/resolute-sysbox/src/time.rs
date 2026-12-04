// SPDX-License-Identifier: MIT
use alloc::string::String;
use core::fmt::Write;
use resolute_os_rt::{sys_clock_gettime, sys_nanosleep, write_all, write_str};

const NANOS: u128 = 1_000_000_000;
const DAY: i64 = 86_400;
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = [
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
];

fn duration(arg: &[u8]) -> Option<u128> {
    let (amount, scale) = match arg.split_last()? {
        (b's', amount) => (amount, 1),
        (b'm', amount) => (amount, 60),
        (b'h', amount) => (amount, 3600),
        (b'd', amount) => (amount, 86_400),
        _ => (arg, 1),
    };
    let amount = core::str::from_utf8(amount).ok()?;
    let (whole, fraction) = amount.split_once('.').unwrap_or((amount, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let secs = if whole.is_empty() { 0 } else { whole.parse::<u64>().ok()? };
    let mut fraction_ns = 0u128;
    let mut place = NANOS / 10;
    for digit in fraction.bytes() {
        if !digit.is_ascii_digit() {
            return None;
        }
        fraction_ns += u128::from(digit - b'0') * place;
        place /= 10;
    }
    Some((u128::from(secs) * NANOS + fraction_ns) * scale)
}

pub fn sleep(args: &[&[u8]]) -> usize {
    let args = args.strip_prefix(&[b"--".as_slice()]).unwrap_or(args);
    let nanos = args.iter().try_fold(0u128, |total, arg| total.checked_add(duration(arg)?));
    let Some(nanos) = nanos.filter(|nanos| !args.is_empty() && nanos / NANOS <= i64::MAX as u128) else {
        write_str(2, b"usage: sleep NUMBER[smhd]...\n");
        return 2;
    };
    if nanos != 0 && sys_nanosleep((nanos / NANOS) as u64, (nanos % NANOS) as u64) != 0 {
        write_str(2, b"sleep: unable to wait for requested duration\n");
        return 1;
    }
    0
}

struct Calendar {
    year: i64,
    month: usize,
    day: i64,
    ordinal: i64,
    weekday: usize,
    hour: i64,
    minute: i64,
    second: i64,
}

impl Calendar {
    fn from_epoch(seconds: i64) -> Self {
        // Convert the epoch day through the Gregorian 400-year cycle, starting in March.
        let days = seconds.div_euclid(DAY);
        let shifted = days + 719_468;
        let cycle = shifted.div_euclid(146_097);
        let day_in_cycle = shifted.rem_euclid(146_097);
        let year_in_cycle =
            (day_in_cycle - day_in_cycle / 1460 + day_in_cycle / 36_524 - day_in_cycle / 146_096) / 365;
        let march_day = day_in_cycle - (365 * year_in_cycle + year_in_cycle / 4 - year_in_cycle / 100);
        let march_month = (5 * march_day + 2) / 153;
        let day = march_day - (153 * march_month + 2) / 5 + 1;
        let month = (march_month + 2) % 12;
        let year = year_in_cycle + cycle * 400 + i64::from(month < 2);
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let ordinal = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][month as usize]
            + day + i64::from(leap && month >= 2);
        let time = seconds.rem_euclid(DAY);
        Self {
            year, month: month as usize + 1, day, ordinal, weekday: (days + 4).rem_euclid(7) as usize,
            hour: time / 3600, minute: time / 60 % 60, second: time % 60,
        }
    }
}

fn render(seconds: i64, nanos: i64, format: &str) -> Option<String> {
    let Calendar { year, month, day, ordinal, weekday, hour, minute, second } = Calendar::from_epoch(seconds);
    let month_name = MONTHS[month - 1];
    let weekday_name = WEEKDAYS[weekday];
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '%' => out.push('%'),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'a' => out.push_str(&weekday_name[..3]),
            'A' => out.push_str(weekday_name),
            'b' | 'h' => out.push_str(&month_name[..3]),
            'B' => out.push_str(month_name),
            'p' => out.push_str(if hour < 12 { "AM" } else { "PM" }),
            'Y' => write!(out, "{year:04}").ok()?,
            'y' => write!(out, "{:02}", year.rem_euclid(100)).ok()?,
            'm' => write!(out, "{month:02}").ok()?,
            'd' => write!(out, "{day:02}").ok()?,
            'e' => write!(out, "{day:2}").ok()?,
            'j' => write!(out, "{ordinal:03}").ok()?,
            'u' => write!(out, "{}", (weekday + 6) % 7 + 1).ok()?,
            'w' => write!(out, "{weekday}").ok()?,
            'H' => write!(out, "{hour:02}").ok()?,
            'I' => write!(out, "{:02}", (hour + 11) % 12 + 1).ok()?,
            'M' => write!(out, "{minute:02}").ok()?,
            'S' => write!(out, "{second:02}").ok()?,
            'N' => write!(out, "{nanos:09}").ok()?,
            's' => write!(out, "{seconds}").ok()?,
            'F' => write!(out, "{year:04}-{month:02}-{day:02}").ok()?,
            'T' => write!(out, "{hour:02}:{minute:02}:{second:02}").ok()?,
            'R' => write!(out, "{hour:02}:{minute:02}").ok()?,
            'z' => out.push_str("+0000"),
            'Z' => out.push_str("UTC"),
            _ => return None,
        }
    }
    out.push('\n');
    Some(out)
}

fn date_options<'a>(args: &[&'a [u8]]) -> Option<(Option<i64>, &'a str)> {
    let mut epoch = None;
    let mut format = None;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            b"-u" | b"--utc" | b"--universal" | b"--" => continue,
            b"-d" | b"--date" => {
                let seconds = args.next()?.strip_prefix(b"@")?;
                epoch = Some(core::str::from_utf8(seconds).ok()?.parse().ok()?);
            }
            b"-I" | b"--iso-8601" if format.is_none() => format = Some("%F"),
            b"-Is" | b"--iso-8601=seconds" if format.is_none() => format = Some("%FT%T+00:00"),
            _ if arg.starts_with(b"+") && format.is_none() => {
                format = Some(core::str::from_utf8(&arg[1..]).ok()?);
            }
            _ => return None,
        }
    }
    Some((epoch, format.unwrap_or("%a %b %e %T %Z %Y")))
}

pub fn date(args: &[&[u8]]) -> usize {
    let Some((epoch, format)) = date_options(args) else {
        write_str(2, b"usage: date [-u] [-d @SECONDS] [+FORMAT]\n");
        return 2;
    };
    let mut nanos = 0;
    let seconds = if let Some(epoch) = epoch {
        epoch
    } else {
        let mut seconds = 0;
        if sys_clock_gettime(0, &mut seconds, &mut nanos) != 0 {
            write_str(2, b"date: unable to read the system clock\n");
            return 1;
        }
        seconds
    };
    let Some(out) = render(seconds, nanos, format) else {
        write_str(2, b"date: unsupported format directive\n");
        return 2;
    };
    usize::from(write_all(1, out.as_bytes()) < 0)
}
