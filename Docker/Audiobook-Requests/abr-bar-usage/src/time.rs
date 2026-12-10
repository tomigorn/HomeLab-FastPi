use jiff::civil::{Date, DateTime, ISOWeekDate, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

pub const DAY: SignedDuration = SignedDuration::from_hours(24);

pub fn zurich() -> TimeZone {
    TimeZone::get("Europe/Zurich").expect("bundled time zone database")
}

pub fn iso(t: Timestamp) -> String {
    t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn local_date(now: Timestamp) -> Date {
    now.to_zoned(zurich()).date()
}

pub fn local_midnight(day: Date) -> Timestamp {
    day.to_zoned(zurich())
        .expect("midnight in range")
        .timestamp()
}

fn at(b: &[char], i: usize) -> char {
    b.get(i).copied().unwrap_or('\0')
}

fn digits(b: &[char], p: &mut usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for _ in 0..n {
        let c = at(b, *p);
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + i64::from(c as u8 - b'0');
        *p += 1;
    }
    Some(v)
}

fn ymd(y: i64, m: i64, d: i64) -> Option<Date> {
    if y < 1 {
        return None;
    }
    Date::new(
        i16::try_from(y).ok()?,
        i8::try_from(m).ok()?,
        i8::try_from(d).ok()?,
    )
    .ok()
}

// CPython parse_isoformat_date: reads past `len` like the C code (0 past the end).
fn iso_date(b: &[char], len: usize) -> Option<Date> {
    let mut p = 0;
    let y = digits(b, &mut p, 4)?;
    let sep = at(b, p) == '-';
    if sep {
        p += 1;
    }
    if at(b, p) == 'W' {
        p += 1;
        let week = digits(b, &mut p, 2)?;
        let day = if p < len {
            if sep {
                if at(b, p) != '-' {
                    return None;
                }
                p += 1;
            }
            digits(b, &mut p, 1)?
        } else {
            1
        };
        if y < 1 || !(1..=7).contains(&day) {
            return None;
        }
        let wd = Weekday::from_monday_one_offset(i8::try_from(day).ok()?).ok()?;
        return ISOWeekDate::new(i16::try_from(y).ok()?, i8::try_from(week).ok()?, wd)
            .ok()
            .map(|w| w.date())
            .filter(|d| d.year() >= 1);
    }
    let m = digits(b, &mut p, 2)?;
    if sep {
        if at(b, p) != '-' {
            return None;
        }
        p += 1;
    }
    let d = digits(b, &mut p, 2)?;
    ymd(y, m, d)
}

/// `date.fromisoformat` (Python 3.13).
pub fn parse_date(s: &str) -> Option<Date> {
    if ![7, 8, 10].contains(&s.len()) {
        return None;
    }
    let b: Vec<char> = s.chars().collect();
    iso_date(&b, s.len())
}

fn separator(b: &[char]) -> usize {
    let len = b.len();
    if len == 7 {
        return 7;
    }
    if b[4] == '-' {
        if b[5] == 'W' {
            if len > 8 && b[8] == '-' {
                if len > 10 && b[10].is_ascii_digit() {
                    8
                } else {
                    10
                }
            } else {
                8
            }
        } else {
            10
        }
    } else if b[4] == 'W' {
        let mut idx = 7;
        while idx < len && b[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx < 9 {
            idx
        } else if idx % 2 == 0 {
            7
        } else {
            8
        }
    } else {
        8
    }
}

struct Hms {
    h: i64,
    m: i64,
    s: i64,
    us: i64,
    trailing: bool,
}

// CPython parse_hh_mm_ss_ff; `trailing` = a character follows (the C code's return 1).
fn hh_mm_ss_ff(b: &[char], start: usize, end: usize) -> Option<Hms> {
    let mut p = start;
    let mut vals = [0i64; 3];
    let mut has_sep = true;
    let mut i = 0;
    while i < 3 {
        vals[i] = digits(b, &mut p, 2)?;
        let c = at(b, p);
        p += 1;
        if i == 0 {
            has_sep = c == ':';
        }
        if p >= end {
            return Some(Hms {
                h: vals[0],
                m: vals[1],
                s: vals[2],
                us: 0,
                trailing: c != '\0',
            });
        }
        if has_sep && c == ':' {
            i += 1;
            continue;
        } else if c == '.' || c == ',' {
            break;
        } else if !has_sep {
            p -= 1;
        } else {
            return None;
        }
        i += 1;
    }
    let to_parse = (end - p).min(6);
    let mut us = digits(b, &mut p, to_parse)?;
    if to_parse < 6 {
        us *= 10i64.pow(6 - to_parse as u32);
    }
    while at(b, p).is_ascii_digit() {
        p += 1;
    }
    Some(Hms {
        h: vals[0],
        m: vals[1],
        s: vals[2],
        us,
        trailing: at(b, p) != '\0',
    })
}

/// `datetime.fromisoformat(s.replace("Z", "+00:00")).astimezone(UTC)` (Python 3.13), microsecond precision; no offset = local time.
pub fn parse_time(s: &str) -> Option<Timestamp> {
    let b: Vec<char> = s.replace('Z', "+00:00").chars().collect();
    let b = b.as_slice();
    if b.len() < 7 {
        return None;
    }
    let len = b.len();
    let sep = separator(b);
    let date = iso_date(b, sep)?;
    let (mut t, mut offset) = (
        Hms {
            h: 0,
            m: 0,
            s: 0,
            us: 0,
            trailing: false,
        },
        None,
    );
    if len > sep {
        let start = sep + 1;
        let mut tz = start;
        loop {
            let c = at(b, tz);
            if c == 'Z' || c == '+' || c == '-' {
                break;
            }
            tz += 1;
            if tz >= len {
                break;
            }
        }
        t = hh_mm_ss_ff(b, start, tz)?;
        if tz == len {
            if t.trailing {
                return None;
            }
        } else if at(b, tz) == 'Z' {
            if at(b, tz + 1) != '\0' {
                return None;
            }
            offset = Some(0);
        } else {
            let sign = if at(b, tz) == '-' { -1 } else { 1 };
            let o = hh_mm_ss_ff(b, tz + 1, len)?;
            if o.trailing {
                return None;
            }
            let secs = o.h * 3600 + o.m * 60 + o.s;
            offset = Some(if secs == 0 {
                0
            } else {
                sign * (secs * 1_000_000 + o.us)
            });
        }
    }
    if t.h > 23 || t.m > 59 || t.s > 59 {
        return None;
    }
    let dt = DateTime::from_parts(
        date,
        jiff::civil::Time::new(t.h as i8, t.m as i8, t.s as i8, (t.us * 1000) as i32).ok()?,
    );
    match offset {
        None => dt.to_zoned(TimeZone::system()).ok().map(|z| z.timestamp()),
        Some(us) => {
            if us.abs() >= 86_400_000_000 {
                return None;
            }
            let local = dt.to_zoned(TimeZone::UTC).ok()?.timestamp();
            local.checked_sub(SignedDuration::from_micros(us)).ok()
        }
    }
}
