//! Version ordering for packages: numeric fields compare as numbers and a
//! pre-release suffix (`1.2.0-rc1`) sorts before the release it leads to.

use std::cmp::Ordering;

fn compare_fields(a: &str, b: &str) -> Ordering {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if digits(a) && digits(b) {
        let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
        return a.len().cmp(&b.len()).then_with(|| a.cmp(b));
    }
    match (digits(a), digits(b)) {
        // A number outranks a word, as in semver.
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => a.cmp(b),
    }
}

/// Splits `rc10` into `rc`, `10` so that pre-release numbers order naturally.
fn split_runs(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for part in s.split(['.', '-']) {
        let mut start = 0;
        let bytes = part.as_bytes();
        for i in 1..bytes.len() {
            if bytes[i].is_ascii_digit() != bytes[i - 1].is_ascii_digit() {
                out.push(&part[start..i]);
                start = i;
            }
        }
        out.push(&part[start..]);
    }
    out
}

fn compare_release(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.split('.'), b.split('.'));
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (l, r) => {
                let ord = compare_fields(l.unwrap_or("0"), r.unwrap_or("0"));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let (x, y) = (split_runs(a), split_runs(b));
    for (l, r) in x.iter().zip(y.iter()) {
        let ord = compare_fields(l, r);
        if ord != Ordering::Equal {
            return ord;
        }
    }
    x.len().cmp(&y.len())
}

pub fn compare(a: &str, b: &str) -> Ordering {
    // Build metadata after '+' does not take part in ordering.
    let strip = |s: &str| s.split('+').next().unwrap_or("").to_string();
    let (a, b) = (strip(a), strip(b));
    let (ra, pa) = a.split_once('-').map_or((a.as_str(), ""), |(r, p)| (r, p));
    let (rb, pb) = b.split_once('-').map_or((b.as_str(), ""), |(r, p)| (r, p));
    compare_release(ra, rb).then_with(|| match (pa.is_empty(), pb.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => compare_prerelease(pa, pb),
    })
}

pub fn is_newer(candidate: &str, installed: &str) -> bool {
    compare(candidate, installed) == Ordering::Greater
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_order_numerically_and_prereleases_come_first() {
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(is_newer("2.0", "1.99.99"));
        assert!(is_newer("1.0.0", "1.0.0-rc1"));
        assert!(is_newer("1.0.0-rc10", "1.0.0-rc2"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(!is_newer("1.0.0+build2", "1.0.0+build1"));
        assert!(!is_newer("1.0.0", "1.0.1"));
    }
}
