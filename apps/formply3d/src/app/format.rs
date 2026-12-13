//! How the window writes and reads values: lengths in the chosen unit, angles, times, and the
//! kernel's automatic feature names in the window's language.

use super::*;

/// "3 Minuten" since a unix time.
pub(super) fn ago(t: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(t);
    let s = now.saturating_sub(t);
    match s {
        0..=89 => t!("einer Minute", "a minute").into(),
        90..=3599 => tf!("{} Minuten", "{} minutes", s / 60),
        3600..=86_399 => tf!("{} Stunden", "{} hours", s / 3600),
        _ => tf!("{} Tagen", "{} days", s / 86_400),
    }
}

/// A history step as the list shows it: a body removal names its bodies ("Körper 3 gelöscht"),
/// every other step its name ([`feature_name`]).
pub(super) fn step_label(f: &cad_engine::doc::Feature) -> String {
    let auto = f.name.strip_prefix("Remove").is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
    match &f.kind {
        cad_engine::doc::FeatureKind::Remove { bodies } if auto && !bodies.is_empty() => {
            let names = bodies.iter().map(|b| feature_name(b.as_ref())).collect::<Vec<_>>().join(", ");
            tf!("{names} gelöscht", "{names} removed")
        }
        _ => feature_name(&f.name),
    }
}

/// A feature's automatic name in the window's language ("Extrude3" → "Extrusion 3" or
/// "Extrude 3"); names the user gave stay.
pub(super) fn feature_name(name: &str) -> String {
    const NAMES: [(&str, Text); 31] = [
        ("Remove", Text::new("Löschen", "Remove")),
        ("Thread", Text::new("Gewinde", "Thread")),
        ("Combine", Text::new("Kombination", "Combine")),
        ("Scale", Text::new("Skalierung", "Scale")),
        ("Split", Text::new("Teilung", "Split")),
        ("OffsetFace", Text::new("Flächenversatz", "Offset Face")),
        ("Emboss", Text::new("Prägung", "Emboss")),
        ("Loft", Text::new("Loft", "Loft")),
        ("Plane", Text::new("Ebene", "Plane")),
        ("Axis", Text::new("Achse", "Axis")),
        ("Point", Text::new("Punkt", "Point")),
        ("Bore", Text::new("Bohrung", "Bore")),
        ("Body", Text::new("Körper", "Body")),
        ("Extrude", Text::new("Extrusion", "Extrude")),
        ("Fillet", Text::new("Abrundung", "Fillet")),
        ("Chamfer", Text::new("Abschrägung", "Chamfer")),
        ("Shell", Text::new("Gehäuse", "Shell")),
        ("Revolve", Text::new("Rotation", "Revolve")),
        ("Mirror", Text::new("Spiegelung", "Mirror")),
        ("CircularPattern", Text::new("Kreismuster", "Circular Pattern")),
        ("RectangularPattern", Text::new("Rechteckmuster", "Rectangular Pattern")),
        ("Sketch", Text::new("Skizze", "Sketch")),
        ("Hole", Text::new("Bohrung", "Hole")),
        ("Box", Text::new("Quader", "Box")),
        ("Cylinder", Text::new("Zylinder", "Cylinder")),
        ("Sphere", Text::new("Kugel", "Sphere")),
        ("Cone", Text::new("Kegel", "Cone")),
        ("Torus", Text::new("Torus", "Torus")),
        ("Move", Text::new("Verschiebung", "Move")),
        ("Rotate", Text::new("Drehung", "Rotate")),
        ("Sweep", Text::new("Pfadkörper", "Sweep")),
    ];
    // a copy's name: "Body1 (2)" → "Körper 1 (2)"
    if let Some((base, rest)) = name.rsplit_once(" (")
        && rest.ends_with(')')
        && rest[..rest.len() - 1].chars().all(|c| c.is_ascii_digit())
    {
        return format!("{} ({rest}", feature_name(base));
    }
    // a name given without a number, as the templates do ("Hole")
    if let Some((_, text)) = NAMES.iter().find(|(kernel, _)| *kernel == name) {
        return text.get().to_string();
    }
    for (kernel, text) in NAMES {
        if let Some(n) = name.strip_prefix(kernel)
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
        {
            return format!("{text} {n}");
        }
    }
    // sketches named by earlier versions, in the language of the time ("Skizze 2")
    if let Some(n) = ["Skizze ", "Sketch "].iter().find_map(|p| name.strip_prefix(p)) // not shown
        && !n.is_empty()
        && n.chars().all(|c| c.is_ascii_digit())
    {
        return tf!("Skizze {n}", "Sketch {n}");
    }
    name.to_string()
}

/// A length in mm shown in the chosen units ("12,5 mm", "0,492 in"), without needless decimals.
pub(super) fn fmt_mm(v: f64) -> String {
    let u = crate::prefs::units();
    let x = v / crate::prefs::mm_per(u);
    let digits = if matches!(u, "mm") { 1000.0 } else { 10000.0 };
    let s = format!("{} {u}", (x * digits).round() / digits + 0.0);
    if crate::i18n::english() { s } else { s.replace('.', ",") }
}

/// A sketch's shape by name and size, as the history lists it ("Rechteck 40 × 20 mm").
pub(super) fn shape_label(kind: crate::direct::ShapeKind) -> String {
    use crate::direct::ShapeKind;
    match kind {
        ShapeKind::Line { length } => tf!("Linie {}", "Line {}", fmt_mm(length)),
        ShapeKind::Circle { diameter } => tf!("Kreis Ø {}", "Circle Ø {}", fmt_mm(diameter)),
        ShapeKind::Arc { radius } => tf!("Bogen R {}", "Arc R {}", fmt_mm(radius)),
        ShapeKind::Rectangle { width, height } => {
            let (w, h) = (fmt_mm(width), fmt_mm(height));
            let unit = format!(" {}", crate::prefs::units());
            tf!("Rechteck {} × {}", "Rectangle {} × {}", w.strip_suffix(unit.as_str()).unwrap_or(&w), h)
        }
        ShapeKind::Chain { curves } => tf!("Linienzug ({curves} Teile)", "Polyline ({curves} parts)"),
    }
}

/// An angle as the kernel reads it: a bare number gets "deg".
pub(super) fn with_deg(s: &str) -> String {
    let t = s.trim().replace(',', ".").replace('°', "");
    if t.parse::<f64>().is_ok() { format!("{t} deg") } else { t }
}

/// A typed value as the kernel reads it: a bare number gets the chosen unit; expressions pass unchanged.
pub(super) fn with_unit(s: &str) -> String {
    let t = s.trim().replace(',', ".");
    if t.parse::<f64>().is_ok() { format!("{t} {}", crate::prefs::units()) } else { t }
}

/// A typed value as the kernel reads it, for a feature input whose kernel unit is `unit`: a
/// length ("mm", "in" …) gets the chosen display unit, an angle ("deg") keeps that unit, and a
/// count (unit "") stays a bare number. Expressions pass unchanged.
pub(super) fn with_param_unit(s: &str, unit: &str) -> String {
    match unit {
        "deg" => with_deg(s),
        "mm" | "cm" | "m" | "in" | "ft" => with_unit(s),
        _ => {
            let t = s.trim().replace(',', ".");
            if unit.is_empty() || t.parse::<f64>().is_err() { t } else { format!("{t} {unit}") }
        }
    }
}

/// An angle's expression as the history shows it: "360 deg" → "360°". Anything but a plain
/// number of degrees stays as the kernel has it.
pub(super) fn shown_deg(expr: &str) -> String {
    match expr.strip_suffix("deg").map(str::trim_end) {
        Some(n) if n.parse::<f64>().is_ok() => format!("{n}°"),
        _ => expr.to_string(),
    }
}

/// "40", "40 mm", "1,5 in" → millimetres (a bare number is in the chosen unit).
pub(super) fn parse_mm(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    // "mm" and "cm" come before "m" in UNITS, so "40 mm" is not read as "40 m" + "m"
    for (u, _) in crate::prefs::UNITS {
        if let Some(v) = t.strip_suffix(u).and_then(|n| n.trim().parse::<f64>().ok()) {
            return v.is_finite().then(|| v * crate::prefs::mm_per(u));
        }
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v * crate::prefs::mm_per(crate::prefs::units()))
}

/// "1 Kante gewählt", "3 Kanten gewählt": a count with the right word after it.
pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sketch_names_in_the_window_language() {
        assert_eq!(feature_name("Sketch3"), "Skizze 3");
        assert_eq!(feature_name("Skizze 2"), "Skizze 2");
        assert_eq!(feature_name("Body1 (2)"), "Körper 1 (2)");
        assert_eq!(feature_name("Mein Teil"), "Mein Teil");
        assert_eq!(feature_name("Hole"), "Bohrung");
    }

    #[test]
    fn angles_and_counts_of_a_step() {
        assert_eq!(shown_deg("360 deg"), "360°");
        assert_eq!(shown_deg("22.5 deg"), "22.5°");
        assert_eq!(shown_deg("turns * 90 deg"), "turns * 90 deg");
        assert_eq!(with_param_unit("90°", "deg"), "90 deg");
        assert_eq!(with_param_unit("22,5", "deg"), "22.5 deg");
        assert_eq!(with_param_unit("360 deg", "deg"), "360 deg");
        assert_eq!(with_param_unit("6", ""), "6");
        assert_eq!(with_param_unit("holes * 2", ""), "holes * 2");
    }

    #[test]
    fn lengths_in_every_unit() {
        crate::prefs::set_units("mm");
        assert_eq!(parse_mm("40"), Some(40.0));
        assert_eq!(parse_mm("40 mm"), Some(40.0));
        assert_eq!(parse_mm("4cm"), Some(40.0));
        assert_eq!(parse_mm("0,04 m"), Some(40.0));
        assert_eq!(parse_mm("1 in"), Some(25.4));
        assert_eq!(parse_mm("1 ft"), Some(304.8));
        assert_eq!(parse_mm("abc"), None);
        assert_eq!(fmt_mm(12.5), "12,5 mm");
        assert_eq!(with_unit("12,5"), "12.5 mm");
        crate::prefs::set_units("in");
        assert_eq!(parse_mm("2"), Some(50.8));
        assert_eq!(fmt_mm(25.4), "1 in");
        assert_eq!(with_unit("2"), "2 in");
        assert_eq!(with_unit("thickness * 2"), "thickness * 2");
        assert_eq!(feature_name("Extrude12"), "Extrusion 12");
        assert_eq!(feature_name("Fillet1"), "Abrundung 1");
        assert_eq!(feature_name("Extruder"), "Extruder");
        assert_eq!(feature_name("Mein Teil"), "Mein Teil");
        crate::prefs::set_units("unbekannt");
        assert_eq!(crate::prefs::units(), "mm");
    }
}
