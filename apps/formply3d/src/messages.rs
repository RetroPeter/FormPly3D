//! The kernel's messages as the user reads them: without the command's name in front, the
//! geometry library's failures in plain words, and in German the ones users meet most (so far:
//! threads, leaving a sketch). Anything not recognised is passed on as it is.

/// The text between `start` and `end` in `s`.
fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)? + i;
    Some(&s[i..j])
}

fn mm(v: &str) -> String {
    v.replace('.', ",")
}

/// A sketch constraint's kind (its `type`) as the user calls it.
pub fn constraint_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "coincident" => t!("Deckungsgleich", "Coincident"),
        "point_on_curve" | "point_along" => t!("Punkt auf Kurve", "Point on curve"),
        "horizontal" | "horizontal_points" => t!("Waagerecht", "Horizontal"),
        "vertical" | "vertical_points" => t!("Senkrecht", "Vertical"),
        "parallel" => t!("Parallel", "Parallel"),
        "perpendicular" => t!("Rechtwinklig", "Perpendicular"),
        "collinear" => t!("Kollinear", "Collinear"),
        "tangent" | "smooth" => t!("Tangential", "Tangent"),
        "equal" => t!("Gleich", "Equal"),
        "concentric" => t!("Konzentrisch", "Concentric"),
        "midpoint" => t!("Mittelpunkt", "Midpoint"),
        "symmetric" => t!("Symmetrisch", "Symmetric"),
        "fix" => t!("Fixiert", "Fixed"),
        "distance" | "distance_x" | "distance_y" | "point_line_distance" | "line_circle_distance" | "point_circle_distance" | "circle_circle_distance" | "offset_distance" => t!("Abstand", "Distance"),
        "length" | "arc_length" | "slot_overall_length" => t!("Länge", "Length"),
        "radius" => t!("Radius", "Radius"),
        "diameter" | "linear_diameter" => t!("Durchmesser", "Diameter"),
        "angle" | "line_angle" | "arc_sweep" => t!("Winkel", "Angle"),
        _ => return None,
    })
}

/// What a kernel message without a German wording becomes (its details stay in the log).
const UNKNOWN: &str = "das geht so nicht";

/// Why a step of the history could not be computed with its values, as its row and the status
/// line say it: the kernel's reason where it is a known one.
pub fn step_failed(why: &str) -> String {
    let reason = for_user(why);
    if reason == UNKNOWN { t!("Lässt sich mit diesen Werten nicht berechnen", "Cannot be computed with these values").into() } else { reason }
}

/// A kernel message for the user, in the window's language where it is one of the known ones.
pub fn for_user(msg: &str) -> String {
    for_user_with(msg, &|_| None)
}

/// [`for_user`], with the sketch's constraints named by `name` (their ids, "k14", mean
/// nothing to the user).
pub fn for_user_with(msg: &str, name: &dyn Fn(&str) -> Option<String>) -> String {
    // "invalid parameters for `sketch.cancel`: …": the command's name means nothing to the user
    let msg = msg.trim();
    let msg = msg.strip_prefix("invalid parameters for ").and_then(|rest| rest.split_once(": ")).map_or(msg, |(_, m)| m);
    // "that would over-constrain the sketch (conflicts with k14, k3)"
    if msg.contains("over-constrain") {
        let ids = between(msg, "conflicts with ", ")").or_else(|| between(msg, "determined by ", ")")).unwrap_or("");
        let mut names: Vec<String> = ids.split(", ").filter_map(name).collect();
        names.dedup();
        let three_d = msg.contains("3D sketch");
        let head = if three_d { t!("Das würde die 3D-Skizze überbestimmen", "That would over-constrain the 3D sketch") } else { t!("Das würde die Skizze überbestimmen", "That would over-constrain the sketch") };
        return if names.is_empty() {
            format!("{head}{}", t!(": es widerspricht den anderen Bedingungen", ": it conflicts with the other constraints"))
        } else {
            format!("{head}{} {}", t!(": es widerspricht", ": it conflicts with"), names.join(", "))
        };
    }
    // a shell the geometry library cannot build at this thickness (walls meeting in a corner)
    if msg.contains("SMLib shell") {
        return t!("So lässt sich das Gehäuse nicht bauen: eine kleinere Wandstärke probieren", "The shell cannot be built like this: try a thinner wall").into();
    }
    // the geometry library failing deep inside: no name or status code of its own to show
    if msg.contains("SMLib") {
        return if crate::i18n::english() { "the geometry could not be worked out this way".into() } else { "so lässt sich die Form nicht berechnen".into() };
    }
    // a sketch opened again by Undo can no longer be discarded: the history no longer leads back
    if msg.contains("undo history no longer leads back") {
        return t!(
            "Verwerfen geht hier nicht mehr, weil die Skizze mit Rückgängig wieder geöffnet wurde: mit Fertig behalten oder mit Rückgängig zurückgehen",
            "Discarding no longer works here, as the sketch was opened again by Undo: keep it with Done or go back with Undo"
        )
        .into();
    }
    // the kernel speaks English already
    if crate::i18n::english() {
        return msg.trim().to_string();
    }
    german(msg.trim()).unwrap_or_else(|| {
        // never the kernel's English: the details stay in the log
        log::info!("Meldung ohne Übersetzung: {msg}");
        UNKNOWN.into()
    })
}

/// The kernel's messages users meet, in German.
fn german(m: &str) -> Option<String> {
    // "an M4 thread does not fit a 12.00 mm hole; this hole takes M12"
    if let (Some(d), Some(rest)) = (between(m, "an ", " thread does not fit a "), m.split_once(" thread does not fit a ").map(|x| x.1)) {
        let (size, rest) = rest.split_once(" mm ").unwrap_or((rest, ""));
        let hole = rest.starts_with("hole");
        let mut s = if hole { format!("{d} passt nicht in diese {}-mm-Bohrung", mm(size)) } else { format!("{d} passt nicht auf diese {}-mm-Welle", mm(size)) };
        if let Some((_, takes)) = rest.split_once(" takes ") {
            s.push_str(&format!(", hier passt {}", takes.trim()));
        }
        return Some(s);
    }
    // "this 12.0 mm hole is too wide for a modelled M16 thread: …; drill 14 mm for M16, or thread this hole M12"
    for (kind, what, de_kind, de_what) in [
        ("hole", "too wide", "Bohrung", "zu weit"),
        ("hole", "too narrow", "Bohrung", "zu eng"),
        ("shaft", "too thin", "Welle", "zu dünn"),
        ("shaft", "too thick", "Welle", "zu dick"),
    ] {
        let key = format!(" mm {kind} is {what} for a modelled ");
        if let (Some(size), Some(thread)) = (between(m, "this ", &key), between(m, &key, " thread")) {
            let mut s = format!("Die {}-mm-{de_kind} ist für {thread} {de_what}", mm(size));
            if let Some(d) = between(m, "drill ", " mm for") {
                s.push_str(&format!(": für {thread} {} mm bohren", mm(d)));
            } else if let Some(d) = between(m, "make the shaft ", " mm for") {
                s.push_str(&format!(": für {thread} die Welle {} mm machen", mm(d)));
            }
            if let Some((_, alt)) = m.split_once(&format!(", or thread this {kind} ")) {
                s.push_str(&format!(", oder hier {}", alt.trim()));
            }
            return Some(s);
        }
    }
    if let (Some(form), Some(d)) = (between(m, "no ", " thread fits a "), between(m, " thread fits a ", " mm")) {
        return Some(format!("Für {} mm gibt es kein passendes {form}-Gewinde", mm(d)));
    }
    // "the fillet is larger than the faces beside its edges allow; the largest radius that fits is 1.6 mm"
    if let Some((_, r)) = m.split_once("the largest radius that fits is ") {
        return Some(format!("Rundung zu groß für diese Kanten, höchstens {}", mm(r.trim())));
    }
    // a value typed that is no number or formula: "expression: unexpected input in `30 mm40`"
    if let Some((_, what)) = m.split_once("expression: ") {
        if let Some(name) = between(what, "unknown parameter `", "`") {
            return Some(format!("Den Parameter „{name}“ gibt es nicht"));
        }
        if let Some(unit) = between(what, "unknown unit `", "`") {
            return Some(format!("Die Einheit „{unit}“ gibt es nicht (mm, cm, m, in, ft, deg oder rad)"));
        }
        return Some("Das ist kein gültiger Wert: eine Zahl eintippen, z. B. 12,5 oder 12,5 mm".into());
    }
    // a step dragged in the history to where it (or one after it) could not be computed:
    // "moving Round to position 0 breaks Round (…)", "moving Box there breaks Round (…); …"
    if m.starts_with("moving ") && m.contains(" breaks ") {
        return Some("Dorthin lässt sich der Schritt nicht verschieben: Ein Schritt ließe sich dann nicht mehr berechnen".into());
    }
    // Drehen, Extrudieren … on a sketch of open lines only
    if m.contains("has no closed profiles") {
        return Some("Die Skizze hat keine geschlossene Fläche. Zeichne eine geschlossene Form (z. B. ein Rechteck).".into());
    }
    // a sketch constraint that cannot hold together with one already there
    if m.contains("conflicts with the sketch") {
        return Some("Das widerspricht einer Bedingung, die schon in der Skizze steht".into());
    }
    // "no body 'Body1'": the body is gone (deleted, or another design is open)
    if let Some(b) = between(m, "no body '", "'") {
        return Some(format!("Den Körper {} gibt es nicht mehr", b.replace("Body", "Körper ")));
    }
    if m.contains("say which end the thread starts from") {
        return Some("Beide Enden sind offen: unter „Anfang“ eine Seite wählen".into());
    }
    if m.contains("the end the thread starts from is not a free end") {
        return Some("Am gewählten Anfang geht das Material weiter: unter „Anfang“ die andere Seite wählen".into());
    }
    if m.contains("is as near one end of the face as the other") {
        return Some("Bitte näher an einem Ende antippen oder unter „Anfang“ eine Seite wählen".into());
    }
    if let Some(name) = between(m, "unknown tapped thread `", "`") {
        return Some(format!("Unbekannte Gewindebezeichnung „{name}“ (z. B. M8, M8x1, G 1/2, 1/4-20 UNC)"));
    }
    for (en, de) in [
        ("thread too short", "Das Gewinde ist zu kurz"),
        ("thread length must be positive", "Die Länge muss größer als 0 sein"),
        ("thread dimensions are out of range", "Diese Gewindemaße gehen nicht"),
        ("a tapped hole needs a designation", "Für diese Bohrung bitte eine Größe wählen"),
        ("the hole is too small for this thread's runout", "Die Bohrung ist für den Gewindeauslauf zu klein"),
        ("the hole is too small for this taper thread", "Die Bohrung ist für dieses kegelige Gewinde zu klein"),
        ("there is no sketch to use", "Es gibt noch keine Skizze: zuerst eine zeichnen"),
        ("cannot be patterned or mirrored yet", "Dieser Schritt lässt sich nicht spiegeln oder vervielfältigen: stattdessen den Körper antippen"),
        ("no sketch is being edited", "Keine Skizze offen"),
        ("axis does not lie in the sketch plane", "Die Achse liegt nicht in der Ebene der Skizze: eine Achse wählen, die in ihr liegt"),
        ("is not a cylinder, cone or torus", "Eine Achse geht nur durch eine runde Fläche wie Zylinder, Kegel oder Ring"),
        ("must be positive", "Der Wert muss größer als 0 sein"),
        ("design container", "Die Datei lässt sich nicht lesen"),
        ("No such file", "Die Datei gibt es nicht"),
        ("Permission denied", "Kein Zugriff auf die Datei"),
    ] {
        if m.contains(en) {
            return Some(de.into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::for_user as de;

    #[test]
    fn thread_messages_in_german() {
        assert_eq!(de("an M4 thread does not fit a 12.00 mm hole; this hole takes M12"), "M4 passt nicht in diese 12,00-mm-Bohrung, hier passt M12");
        assert_eq!(
            de("this 12 mm hole is too wide for a modelled M16 thread: it would cut 0.30 mm of the thread's 1.08 mm depth; drill 14 mm for M16, or thread this hole M12"),
            "Die 12-mm-Bohrung ist für M16 zu weit: für M16 14 mm bohren, oder hier M12"
        );
        assert_eq!(de("both ends of the face are free: say which end the thread starts from (`from`, a point near that end)"), "Beide Enden sind offen: unter „Anfang“ eine Seite wählen");
        assert_eq!(de("something else"), "das geht so nicht");
        assert_eq!(super::step_failed("something else"), "Lässt sich mit diesen Werten nicht berechnen");
        let too_large = "the fillet is larger than the faces beside its edges allow; the largest radius that fits is 1.6 mm";
        assert_eq!(super::step_failed(too_large), "Rundung zu groß für diese Kanten, höchstens 1,6 mm");
        assert_eq!(de("moving Round to position 0 breaks Round (no edges)"), "Dorthin lässt sich der Schritt nicht verschieben: Ein Schritt ließe sich dann nicht mehr berechnen");
        assert_eq!(de("expression: unexpected input in `30 mm40`"), "Das ist kein gültiger Wert: eine Zahl eintippen, z. B. 12,5 oder 12,5 mm");
        assert_eq!(de("expression: unknown parameter `breite`"), "Den Parameter „breite“ gibt es nicht");
        assert_eq!(de("expression: unknown unit `mmm` (mm, cm, m, in, ft, deg, rad or none)"), "Die Einheit „mmm“ gibt es nicht (mm, cm, m, in, ft, deg oder rad)");
        assert_eq!(de("there is no sketch to use (create one first)"), "Es gibt noch keine Skizze: zuerst eine zeichnen");
        assert_eq!(de("SMLib shell: operation: the offset is refused: the body built is not a manifold solid"), "So lässt sich das Gehäuse nicht bauen: eine kleinere Wandstärke probieren");
        assert_eq!(de("the revolve axis does not lie in the sketch plane"), "Die Achse liegt nicht in der Ebene der Skizze: eine Achse wählen, die in ihr liegt");
        assert_eq!(de("invalid parameters for `solid.shell`: thickness must be positive"), "Der Wert muss größer als 0 sein");
    }

    #[test]
    fn over_constraining_names_the_constraints_not_their_ids() {
        let name = |id: &str| (id == "k14").then(|| "Abstand".to_string());
        let said = super::for_user_with("invalid parameters for `sketch.constraint.distance`: that would over-constrain the sketch (conflicts with k14, k3)", &name);
        assert_eq!(said, "Das würde die Skizze überbestimmen: es widerspricht Abstand");
        assert_eq!(de("that would over-constrain the sketch (it conflicts with what the other constraints already determine)"), "Das würde die Skizze überbestimmen: es widerspricht den anderen Bedingungen");
    }

    #[test]
    fn no_english_kernel_message_reaches_a_german_window() {
        for msg in ["that would over-constrain the 3D sketch (conflicts with k2)", "design container: unsupported container version", "offset failed: self-intersection", "Some(Other) unexpected"] {
            let said = de(msg);
            assert!(!said.contains("container") && !said.contains("failed") && !said.contains("conflicts") && !said.contains("k2"), "{msg} → {said}");
        }
    }
}
