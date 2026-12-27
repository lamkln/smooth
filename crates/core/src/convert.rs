//! Instant conversions typed into Start: units, temperatures, currencies, bases.
//! Rates are fixed offline approximations so search stays local and instant.

#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    pub title: String,
    pub detail: String,
}

/// `50 usd to thb`, `100 km to mi`, `35c to f`, `0xff`, `255 to hex`, `0b1010`.
pub fn convert(src: &str) -> Option<Conversion> {
    let q = src.trim();
    if q.is_empty() {
        return None;
    }
    base(q).or_else(|| temp(q)).or_else(|| unit_or_money(q))
}

fn base(q: &str) -> Option<Conversion> {
    let low = q.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("0x") {
        let n = u64::from_str_radix(rest.trim(), 16).ok()?;
        return Some(Conversion { title: n.to_string(), detail: format!("0x{rest} → {n}") });
    }
    if let Some(rest) = low.strip_prefix("0b") {
        let n = u64::from_str_radix(rest.trim(), 2).ok()?;
        return Some(Conversion { title: n.to_string(), detail: format!("0b{rest} → {n}") });
    }
    let (num, rest) = split_num(q)?;
    let rest = rest.trim().to_ascii_lowercase();
    let n = num.round().clamp(0.0, u64::MAX as f64) as u64;
    match rest.as_str() {
        "to hex" | "as hex" | "hex" => Some(Conversion { title: format!("0x{n:X}"), detail: format!("{n} → hex") }),
        "to bin" | "as bin" | "bin" | "to binary" | "binary" => Some(Conversion { title: format!("0b{n:b}"), detail: format!("{n} → binary") }),
        "to oct" | "as oct" | "oct" | "octal" => Some(Conversion { title: format!("0o{n:o}"), detail: format!("{n} → octal") }),
        _ => None,
    }
}

fn temp(q: &str) -> Option<Conversion> {
    let low = fold_spaces(q);
    // `35c to f`, `35°c→f`, `100 f to c`
    let (num, rest) = split_num(&low)?;
    let rest = rest.replace('°', "").replace("to", " ").replace('→', " ").replace('=', " ");
    let parts: Vec<&str> = rest.split_whitespace().collect();
    let (from, to) = match parts.as_slice() {
        [a, b] => (*a, *b),
        [a] if a.len() >= 2 => (&a[..a.len() - 1], &a[a.len() - 1..]),
        _ => return None,
    };
    let (from, to) = (norm_temp(from)?, norm_temp(to)?);
    if from == to {
        return None;
    }
    let out = match (from, to) {
        ('c', 'f') => num * 9.0 / 5.0 + 32.0,
        ('f', 'c') => (num - 32.0) * 5.0 / 9.0,
        ('c', 'k') => num + 273.15,
        ('k', 'c') => num - 273.15,
        ('f', 'k') => (num - 32.0) * 5.0 / 9.0 + 273.15,
        ('k', 'f') => (num - 273.15) * 9.0 / 5.0 + 32.0,
        _ => return None,
    };
    let label = |u| match u {
        'c' => "°C",
        'f' => "°F",
        'k' => "K",
        _ => "?",
    };
    Some(Conversion { title: format!("{} {}", show(out), label(to)), detail: format!("{} {} → {}", show(num), label(from), label(to)) })
}

fn norm_temp(s: &str) -> Option<char> {
    match s.trim().to_ascii_lowercase().as_str() {
        "c" | "celsius" | "centigrade" => Some('c'),
        "f" | "fahrenheit" => Some('f'),
        "k" | "kelvin" => Some('k'),
        _ => None,
    }
}

fn unit_or_money(q: &str) -> Option<Conversion> {
    let low = fold_spaces(q).replace(" into ", " to ").replace('→', " to ").replace('=', " to ");
    let (num, rest) = split_num(&low)?;
    let rest = rest.trim();
    let (from, to) = rest.split_once(" to ").or_else(|| rest.split_once(" in "))?;
    let (from, to) = (from.trim().to_ascii_lowercase(), to.trim().to_ascii_lowercase());
    if from.is_empty() || to.is_empty() || from == to {
        return None;
    }
    if let Some((out, label)) = length(num, &from, &to) {
        return Some(Conversion { title: format!("{} {label}", show(out)), detail: format!("{} {from} → {to}", show(num)) });
    }
    if let Some((out, label)) = mass(num, &from, &to) {
        return Some(Conversion { title: format!("{} {label}", show(out)), detail: format!("{} {from} → {to}", show(num)) });
    }
    if let Some((out, label)) = money(num, &from, &to) {
        return Some(Conversion { title: format!("{} {label}", show(out)), detail: format!("{} {from} → {to} (approx.)", show(num)) });
    }
    None
}

fn length(n: f64, from: &str, to: &str) -> Option<(f64, &'static str)> {
    let metres = |u: &str| -> Option<f64> {
        Some(match u {
            "m" | "meter" | "meters" | "metre" | "metres" => 1.0,
            "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => 1000.0,
            "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => 0.01,
            "mm" | "millimeter" | "millimeters" => 0.001,
            "mi" | "mile" | "miles" => 1609.344,
            "yd" | "yard" | "yards" => 0.9144,
            "ft" | "foot" | "feet" => 0.3048,
            "in" | "inch" | "inches" => 0.0254,
            "nmi" | "nm" => 1852.0,
            _ => return None,
        })
    };
    let _ = metres(to)?;
    let label = match to {
        "m" | "meter" | "meters" | "metre" | "metres" => "m",
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => "km",
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => "cm",
        "mm" | "millimeter" | "millimeters" => "mm",
        "mi" | "mile" | "miles" => "mi",
        "yd" | "yard" | "yards" => "yd",
        "ft" | "foot" | "feet" => "ft",
        "in" | "inch" | "inches" => "in",
        _ => "nmi",
    };
    Some((n * metres(from)? / metres(to)?, label))
}

fn mass(n: f64, from: &str, to: &str) -> Option<(f64, &'static str)> {
    let grams = |u: &str| -> Option<f64> {
        Some(match u {
            "g" | "gram" | "grams" => 1.0,
            "kg" | "kilogram" | "kilograms" => 1000.0,
            "mg" | "milligram" | "milligrams" => 0.001,
            "lb" | "lbs" | "pound" | "pounds" => 453.59237,
            "oz" | "ounce" | "ounces" => 28.349523125,
            "t" | "tonne" | "tonnes" => 1_000_000.0,
            _ => return None,
        })
    };
    let _ = grams(to)?;
    let label = match to {
        "g" | "gram" | "grams" => "g",
        "kg" | "kilogram" | "kilograms" => "kg",
        "mg" | "milligram" | "milligrams" => "mg",
        "lb" | "lbs" | "pound" | "pounds" => "lb",
        "oz" | "ounce" | "ounces" => "oz",
        _ => "t",
    };
    Some((n * grams(from)? / grams(to)?, label))
}

/// USD-relative offline rates (approximate). Enough for a quick answer in Start.
fn money(n: f64, from: &str, to: &str) -> Option<(f64, &'static str)> {
    let rate = |c: &str| -> Option<f64> {
        Some(match c {
            "usd" | "us$" | "$" => 1.0,
            "eur" | "€" => 1.08,
            "gbp" | "£" => 1.27,
            "jpy" | "¥" | "yen" => 0.0067,
            "cny" | "rmb" | "yuan" => 0.14,
            "krw" | "won" => 0.00074,
            "thb" | "฿" | "baht" => 0.029,
            "vnd" | "dong" => 0.000039,
            "inr" | "₹" | "rupee" | "rupees" => 0.012,
            "aud" | "a$" => 0.66,
            "cad" | "c$" => 0.74,
            "chf" => 1.12,
            "pln" | "zł" | "zl" => 0.25,
            "czk" => 0.044,
            "try" | "tl" => 0.029,
            "rub" => 0.011,
            "btc" => 95_000.0,
            _ => return None,
        })
    };
    let label = |c: &str| match c {
        "usd" | "us$" | "$" => "USD",
        "eur" | "€" => "EUR",
        "gbp" | "£" => "GBP",
        "jpy" | "¥" | "yen" => "JPY",
        "cny" | "rmb" | "yuan" => "CNY",
        "krw" | "won" => "KRW",
        "thb" | "฿" | "baht" => "THB",
        "vnd" | "dong" => "VND",
        "inr" | "₹" | "rupee" | "rupees" => "INR",
        "aud" | "a$" => "AUD",
        "cad" | "c$" => "CAD",
        "chf" => "CHF",
        "pln" | "zł" | "zl" => "PLN",
        "czk" => "CZK",
        "try" | "tl" => "TRY",
        "rub" => "RUB",
        "btc" => "BTC",
        _ => "?",
    };
    Some((n * rate(from)? / rate(to)?, label(to)))
}

fn split_num(s: &str) -> Option<(f64, &str)> {
    let s = s.trim();
    let end = s.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+')).count();
    if end == 0 {
        return None;
    }
    let (n, rest) = s.split_at(end);
    let n = n.replace(',', "").parse::<f64>().ok()?;
    n.is_finite().then_some((n, rest))
}

fn fold_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}

fn show(v: f64) -> String {
    if v.abs() >= 1e9 || (v != 0.0 && v.abs() < 1e-4) {
        return format!("{v:.4e}");
    }
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `> notepad` / `> calc` — the command to run, without the prefix.
pub fn run_command(q: &str) -> Option<&str> {
    q.trim().strip_prefix('>').map(str::trim).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temperatures_and_lengths() {
        let c = convert("35c to f").unwrap();
        assert!(c.title.starts_with("95"), "{}", c.title);
        let c = convert("100 km to mi").unwrap();
        assert!(c.title.starts_with("62.1"), "{}", c.title);
        let c = convert("2.2 lb to kg").unwrap();
        assert!(c.title.starts_with("0.99"), "{}", c.title);
    }
    #[test]
    fn money_and_bases() {
        let c = convert("50 usd to thb").unwrap();
        assert!(c.title.contains("THB"), "{}", c.title);
        assert_eq!(convert("0xff").unwrap().title, "255");
        assert_eq!(convert("255 to hex").unwrap().title, "0xFF");
        assert_eq!(convert("0b1010").unwrap().title, "10");
    }
    #[test]
    fn run_prefix() {
        assert_eq!(run_command("> notepad"), Some("notepad"));
        assert_eq!(run_command(">  calc"), Some("calc"));
        assert_eq!(run_command("notepad"), None);
        assert_eq!(run_command(">"), None);
    }
    #[test]
    fn ignores_noise() {
        assert_eq!(convert("hello"), None);
        assert_eq!(convert("2+2"), None);
        assert_eq!(convert("42"), None);
    }
}
