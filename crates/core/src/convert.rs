//! Offline unit conversions for Start search (`10 km to miles`, `72 f in c`, `5 kg to lb`).

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Length,
    Weight,
    Temp,
    Volume,
    Data,
}

fn unit(raw: &str) -> Option<(Kind, &'static str, f64)> {
    match raw.to_ascii_lowercase().as_str() {
        // Length (base: meters)
        "m" | "meter" | "meters" | "metro" | "metros" => Some((Kind::Length, "m", 1.0)),
        "km" | "kilometer" | "kilometers" | "quilometro" | "quilometros" => Some((Kind::Length, "km", 1000.0)),
        "cm" | "centimeter" | "centimeters" | "centimetro" | "centimetros" => Some((Kind::Length, "cm", 0.01)),
        "mm" | "millimeter" | "millimeters" | "milimetro" | "milimetros" => Some((Kind::Length, "mm", 0.001)),
        "mi" | "mile" | "miles" | "milha" | "milhas" => Some((Kind::Length, "mi", 1609.344)),
        "ft" | "foot" | "feet" | "pe" | "pes" => Some((Kind::Length, "ft", 0.3048)),
        "in" | "inch" | "inches" | "pol" | "polegada" | "polegadas" => Some((Kind::Length, "in", 0.0254)),
        "yd" | "yard" | "yards" | "jarda" | "jardas" => Some((Kind::Length, "yd", 0.9144)),
        // Weight (base: grams)
        "g" | "gram" | "grams" | "grama" | "gramas" => Some((Kind::Weight, "g", 1.0)),
        "kg" | "kilogram" | "kilograms" | "quilo" | "quilos" => Some((Kind::Weight, "kg", 1000.0)),
        "mg" | "milligram" | "milligrams" => Some((Kind::Weight, "mg", 0.001)),
        "lb" | "lbs" | "pound" | "pounds" | "libra" | "libras" => Some((Kind::Weight, "lb", 453.59237)),
        "oz" | "ounce" | "ounces" | "onca" | "oncas" => Some((Kind::Weight, "oz", 28.349523125)),
        // Temperature (handled specially)
        "c" | "°c" | "celsius" => Some((Kind::Temp, "°C", 0.0)),
        "f" | "°f" | "fahrenheit" => Some((Kind::Temp, "°F", 0.0)),
        "k" | "kelvin" => Some((Kind::Temp, "K", 0.0)),
        // Volume (base: liters)
        "l" | "liter" | "liters" | "litro" | "litros" => Some((Kind::Volume, "L", 1.0)),
        "ml" | "milliliter" | "milliliters" => Some((Kind::Volume, "mL", 0.001)),
        "gal" | "gallon" | "gallons" | "galao" | "galoes" => Some((Kind::Volume, "gal", 3.785411784)),
        "cup" | "cups" | "xicara" | "xicaras" => Some((Kind::Volume, "cups", 0.2365882365)),
        // Data (base: bytes, binary 1024)
        "b" | "byte" | "bytes" => Some((Kind::Data, "B", 1.0)),
        "kb" => Some((Kind::Data, "KB", 1024.0)),
        "mb" => Some((Kind::Data, "MB", 1024.0 * 1024.0)),
        "gb" => Some((Kind::Data, "GB", 1024.0 * 1024.0 * 1024.0)),
        "tb" => Some((Kind::Data, "TB", 1024.0 * 1024.0 * 1024.0 * 1024.0)),
        _ => None,
    }
}

fn convert_temp(val: f64, from: &str, to: &str) -> f64 {
    let c = match from {
        "°F" => (val - 32.0) * 5.0 / 9.0,
        "K" => val - 273.15,
        _ => val,
    };
    match to {
        "°F" => c * 9.0 / 5.0 + 32.0,
        "K" => c + 273.15,
        _ => c,
    }
}

fn fmt_num(v: f64) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    if rounded.fract().abs() < 1e-9 {
        format!("{:.0}", rounded)
    } else {
        let s = format!("{:.2}", rounded);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Evaluates simple unit conversion queries like `10 km to miles` or `72 f in c`.
/// Returns `(copyable_value, display_text)`.
pub fn eval(query: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = query.split_whitespace().collect();
    let (val_s, from_s, to_s) = match parts.as_slice() {
        [v, f, sep, t] if matches!(sep.to_ascii_lowercase().as_str(), "to" | "in" | "para" | "em" | "na" | "->" | "=") => (*v, *f, *t),
        [vf, sep, t] if matches!(sep.to_ascii_lowercase().as_str(), "to" | "in" | "para" | "em" | "na" | "->" | "=") => {
            let cut = vf.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',' && c != '-')?;
            let (v, f) = vf.split_at(cut);
            if v.is_empty() || f.is_empty() {
                return None;
            }
            (v, f, *t)
        }
        _ => return None,
    };
    let val: f64 = val_s.replace(',', ".").parse().ok()?;
    let (k1, l1, f1) = unit(from_s)?;
    let (k2, l2, f2) = unit(to_s)?;
    if k1 != k2 || l1 == l2 {
        return None;
    }
    let out = if k1 == Kind::Temp { convert_temp(val, l1, l2) } else { val * f1 / f2 };
    let num = fmt_num(out);
    let display = format!("{num} {l2}");
    Some((num, display))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_common_units() {
        assert_eq!(eval("10 km to miles").unwrap().1, "6.21 mi");
        assert_eq!(eval("72 f in c").unwrap().1, "22.22 °C");
        assert_eq!(eval("0 c para f").unwrap().1, "32 °F");
        assert_eq!(eval("5kg to lb").unwrap().1, "11.02 lb");
        assert_eq!(eval("2 gb to mb").unwrap().1, "2048 MB");
        assert_eq!(eval("10 km to kg"), None);
        assert_eq!(eval("hello world"), None);
    }
}
