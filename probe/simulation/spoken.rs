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
