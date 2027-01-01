// Small English grammar. Never add adjacent independent quantities together.
pub(crate) fn number(words: &[&str]) -> Option<(u32, usize)> {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let small = |w: &str| SMALL.iter().position(|s| *s == w).map(|i| i as u32);
    let first = *words.first()?;
    if let Ok(n) = first.parse() {
        return Some((n, 1));
    }
    if first == "dozen" {
        return Some((12, 1));
    }
    let (base, mut i) = match words {
        ["hundred", ..] => (100, 1),
        [w, "hundred", ..] if small(w).is_some_and(|n| (1..10).contains(&n)) => {
            (100 * small(w)?, 2)
        }
        _ => (0, 0),
    };
    if base > 0 && words.get(i) == Some(&"and") {
        i += 1;
    }
    if let Some(w) = words.get(i) {
        if let Some(n) = small(w) {
            return Some((base + n, i + 1));
        }
        if let Some(t) = TENS.iter().position(|s| s == w) {
            let ones = words
                .get(i + 1)
                .and_then(|v| small(v))
                .filter(|n| (1..10).contains(n));
            return Some((
                base + 10 * (t as u32 + 2) + ones.unwrap_or(0),
                i + 1 + usize::from(ones.is_some()),
            ));
        }
    }
    (base > 0).then_some((base, i))
}

/// A number in a transcript, with its unit when one follows.
pub(crate) struct Mention {
    pub number: u32,
    pub field: Option<usize>,
    pub uncertain: bool,
}

fn dimension(tail: &[&str]) -> Option<usize> {
    match tail {
        ["per" | "each" | "every" | "an", "hour", ..]
        | ["hourly", ..]
        | [_, "per" | "each" | "every" | "an", "hour", ..]
        | [_, "hourly", ..] => Some(1),
        ["hour" | "hours" | "hrs" | "hr", ..] | ["working" | "available", "hours", ..] => Some(2),
        ["units" | "parts" | "pieces" | "items", ..] => Some(0),
        _ => None,
    }
}

pub(crate) fn mentions(words: &[&str]) -> Vec<Mention> {
    let mut result = Vec::new();
    let mut i = 0;
    let mut uncertain = false;
    while i < words.len() {
        if let Some((n, len)) = number(&words[i..]) {
            let prefix = &words[..i];
            if !matches!(
                prefix,
                [
                    ..,
                    "id" | "ticket" | "line" | "shift" | "revision" | "machine" | "number" | "code"
                ]
            ) {
                result.push(Mention {
                    number: n,
                    field: dimension(&words[i + len..]),
                    uncertain,
                });
            }
            uncertain = false;
            i += len;
        } else {
            uncertain |= matches!(
                words[i],
                "about"
                    | "roughly"
                    | "approximately"
                    | "maybe"
                    | "around"
                    | "might"
                    | "estimated"
                    | "perhaps"
                    | "probably"
                    | "nearly"
                    | "almost"
            );
            i += 1;
        }
    }
    result
}

pub(crate) fn unsupported(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        matches!(
            *w,
            "minutes"
                | "minute"
                | "min"
                | "mins"
                | "seconds"
                | "kilogram"
                | "pound"
                | "day"
                | "week"
                | "month"
                | "meters"
                | "liters"
                | "kg"
                | "kilo"
                | "kilos"
                | "kilograms"
                | "pounds"
                | "half"
                | "quarter"
                | "minus"
                | "negative"
                | "zero"
                | "days"
                | "weeks"
                | "point"
                | "thousand"
                | "million"
        )
    }) || words.windows(2).any(|w| {
        matches!(
            w,
            [
                "per" | "each" | "every",
                "day" | "shift" | "week" | "second"
            ]
        )
    }) || words
        .windows(2)
        .any(|w| w[1] == "second" && number(w).is_some())
        || text.contains(['/', '−', '%'])
        || text
            .as_bytes()
            .windows(2)
            .any(|w| w[0] == b'-' && w[1].is_ascii_digit())
        || text
            .as_bytes()
            .windows(3)
            .any(|w| w[0].is_ascii_digit() && matches!(w[1], b'.' | b',') && w[2].is_ascii_digit())
}
