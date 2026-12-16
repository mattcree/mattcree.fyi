//! Small pieces of English (or whatever `words` says) the generator assembles,
//! and the formats it accepts for dates.

use crate::config::{Owned, Words};

/// Curly quotes, dashes and ellipses for plain text such as titles. Markdown
/// bodies get the same from the Markdown parser.
#[must_use]
pub fn smart(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let opens = prev.is_none_or(|p| p.is_whitespace() || "([{\u{2014}\u{2013}-".contains(p));
        match c {
            '\'' => out.push(if opens { '\u{2018}' } else { '\u{2019}' }),
            '"' => out.push(if opens { '\u{201c}' } else { '\u{201d}' }),
            '-' if chars.peek() == Some(&'-') => {
                chars.next();
                if chars.peek() == Some(&'-') {
                    chars.next();
                    out.push('\u{2014}');
                } else {
                    out.push('\u{2013}');
                }
            }
            _ => out.push(c),
        }
        prev = Some(c);
    }
    out.replace("...", "\u{2026}")
}

/// "a", "a and b", "a, b and c".
#[must_use]
pub fn list(items: &[String], words: &Words) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), words.and),
    }
}

/// `2025` → 2025; `2025-01` or `2025-01-14` → January 2025.
#[must_use]
pub fn month_year(iso: &str, words: &Words) -> String {
    let mut parts = iso.split('-');
    let year = parts.next().unwrap_or(iso);
    match parts.next().and_then(|m| m.parse::<usize>().ok()).and_then(|m| words.months.get(m.wrapping_sub(1))) {
        Some(month) => format!("{month} {year}"),
        None => year.to_owned(),
    }
}

/// An entry's `owned` dates as a sentence, e.g. "I had a Gibson SG from 2011
/// to 2021.", in whichever of `forms` suits the interval. `title` is used as
/// given (already escaped, if it's going into HTML).
#[must_use]
pub fn owned(iso: &str, title: &str, forms: &Owned, words: &Words) -> String {
    let (form, from, to) = match iso.split_once('/') {
        None => (&forms.within, iso, ""),
        Some((from, "..")) => (&forms.since, from, ""),
        Some(("..", to)) => (&forms.until, "", to),
        Some((from, to)) => (&forms.during, from, to),
    };
    form.replace("{a}", article(title))
        .replace("{title}", title)
        .replace("{from}", &month_year(from, words))
        .replace("{to}", &month_year(to, words))
}

/// "an" before a vowel sound, otherwise "a". A first word in capitals is said
/// letter by letter ("an HTC", "a USB", "an F"), unless it's one of a few said
/// as words ("a HÅG", "a LEGO"); otherwise it goes by its first letter ("an
/// IKEA Strandmon", "an Ibanez", "a Fender").
fn article(title: &str) -> &'static str {
    const SAID_AS_WORDS: [&str; 4] = ["HÅG", "LEGO", "NASA", "NATO"];
    let word: String = title.chars().take_while(|c| c.is_alphabetic()).collect();
    let letters = !word.is_empty() && word.chars().all(char::is_uppercase) && !SAID_AS_WORDS.contains(&word.as_str());
    let vowels: &[char] = if letters {
        &['a', 'e', 'f', 'h', 'i', 'l', 'm', 'n', 'o', 'r', 's', 'x']
    } else {
        &['a', 'e', 'i', 'o', 'u']
    };
    match title.chars().next() {
        Some(c) if vowels.contains(&c.to_ascii_lowercase()) => "an",
        _ => "a",
    }
}

/// `YYYY-MM-DD`.
#[must_use]
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && digits(&s[..4]) && month(&s[5..7]) && day(&s[8..])
}

/// `YYYY` or `YYYY-MM`, alone or as an interval `A/B`, or open-ended `A/..`
/// (still owned) or `../B` (start unknown).
#[must_use]
pub fn is_interval(s: &str) -> bool {
    let point = |p: &str| match p.split_once('-') {
        None => p.len() == 4 && digits(p),
        Some((y, m)) => y.len() == 4 && digits(y) && month(m),
    };
    match s.split_once('/') {
        None => point(s),
        Some((a, "..") | ("..", a)) => point(a),
        Some((a, b)) => point(a) && point(b) && a <= b,
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn month(s: &str) -> bool {
    s.len() == 2 && s.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
}

fn day(s: &str) -> bool {
    s.len() == 2 && s.parse::<u8>().is_ok_and(|d| (1..=31).contains(&d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_sentences() {
        let (f, w) = (Owned::default(), Words::default());
        assert_eq!(owned("2011/2021", "Gibson SG", &f, &w), "I had a Gibson SG from 2011 to 2021.");
        assert_eq!(owned("2024", "IKEA Strandmon", &f, &w), "I had an IKEA Strandmon in 2024.");
        assert_eq!(owned("2026-08/..", "Steelcase Cobi", &f, &w), "I’ve had a Steelcase Cobi since August 2026.");
        assert_eq!(owned("../2026-10", "BodyBilt", &f, &w), "I had a BodyBilt until October 2026.");
    }

    #[test]
    fn articles() {
        for (title, a) in [
            ("HTC One X", "an"),
            ("HP Photosmart E327", "an"),
            ("NEC MultiSync", "an"),
            ("RGR ezBuff", "an"),
            ("F-150", "an"),
            ("USB stick", "a"),
            ("AKG K240", "an"),
            ("IKEA Strandmon", "an"),
            ("Ibanez RG", "an"),
            ("Fender Telecaster", "a"),
            ("Herman Miller Aeron", "a"),
            ("HÅG Capisco", "a"),
            ("HiFiMan Sundara", "a"),
            ("Sony Ericsson W800i", "a"),
            ("2006 Ford", "a"),
        ] {
            assert_eq!(article(title), a, "{title}");
        }
    }

    #[test]
    fn smart_quotes_and_dashes() {
        assert_eq!(
            smart("It's \"fine\" -- really --- ok..."),
            "It\u{2019}s \u{201c}fine\u{201d} \u{2013} really \u{2014} ok\u{2026}"
        );
        assert_eq!(smart("'90s"), "\u{2018}90s");
    }

    #[test]
    fn lists() {
        let w = Words::default();
        let s = |v: &[&str]| list(&v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>(), &w);
        assert_eq!(s(&[]), "");
        assert_eq!(s(&["a"]), "a");
        assert_eq!(s(&["a", "b"]), "a and b");
        assert_eq!(s(&["a", "b", "c"]), "a, b and c");
    }

    #[test]
    fn intervals() {
        assert!(is_interval("../2021") && !is_interval("../.."));
        assert!(is_interval("2019/2023") && is_interval("2019-03/..") && is_interval("2019"));
        assert!(!is_interval("2023/2019") && !is_interval("2019-13") && !is_interval("19"));
        assert!(is_date("2025-01-14") && !is_date("2025-1-14") && !is_date("2025-13-01"));
    }
}
