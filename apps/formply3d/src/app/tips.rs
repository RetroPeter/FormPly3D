//! Tipps: every tool explained in short, with a small looping drawing of what it does, and a
//! button to try it; and the guided first steps (Erste Schritte) for a new user.

use crate::i18n::Text;
use super::art::{Iso, fill, stroke};
use super::*;
use egui::{Painter, Pos2, Rect, vec2};

/// What a tool button and "Ausprobieren" start.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Start {
    Sketch,
    Extrude,
    Revolve,
    Pull,
    Move,
    Fillet,
    Chamfer,
    Thread,
    Shell,
    Body(body_tools::BodyTool),
    /// Kombinieren with its kind preset: 0 join, 1 cut, 2 intersect.
    Combine(usize),
    Mirror,
    Pattern,
    Measure,
    Primitives,
    Picture,
    Import,
    Draw(Tool),
}

/// Where a tool sits: a group of the left rail (its flyout), or the right rail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Group {
    Sketch,
    Insert,
    Construct,
    Transform,
    /// Tools that make a body (from sketches or onto a body).
    Create,
    /// Tools that change bodies already there.
    Modify,
    Right,
}

impl Group {
    /// The groups of the left rail, in order, with their icon and name.
    pub(super) const RAIL: [(Group, Icon, Text); 6] = [
        (Group::Sketch, Icon::Sketch, Text::new("Skizze", "Sketch")),
        (Group::Insert, Icon::Import, Text::new("Einfügen", "Insert")),
        (Group::Construct, Icon::Plane, Text::new("Konstruieren", "Construct")),
        (Group::Transform, Icon::Move, Text::new("Transformation", "Transform")),
        (Group::Create, Icon::Extrude, Text::new("Erstellen", "Create")),
        (Group::Modify, Icon::Fillet, Text::new("Ändern", "Modify")),
    ];
}

/// One tool: its group, icon, name, what it does, how, and its drawing (`t` runs from 0 to 1
/// and starts again).
pub(super) struct Tip {
    pub group: Group,
    pub icon: Icon,
    pub name: Text,
    pub what: Text,
    how: Text,
    draw: fn(&Painter, Rect, f32),
    pub start: Start,
}

use body_tools::BodyTool as B;
use Group as G;

/// The body tools, by group: the rail's flyouts list them in this order.
pub(super) const BODY_TIPS: [Tip; 28] = [
    Tip { group: G::Sketch, icon: Icon::Sketch, name: Text::new("Skizze", "Sketch"), what: Text::new("Eine flache Zeichnung auf einer Ebene oder Fläche: der Anfang fast jedes Körpers.", "A flat drawing on a plane or a face: where almost every body begins."), how: Text::new("Links Skizze antippen, Ebene wählen (oder „Auf einer Fläche“), zeichnen, Fertig.", "Tap Sketch on the left, choose a plane (or “On a face”), draw, Done."), draw: anim::sketch, start: Start::Sketch },
    Tip { group: G::Insert, icon: Icon::Picture, name: Text::new("Bild", "Image"), what: Text::new("Legt ein Foto oder eine Zeichnung in die Ansicht, zum Abzeichnen.", "Lays a photo or a drawing into the view, to draw over."), how: Text::new("Bild wählen, mit zwei Punkten und einem Maß auf die richtige Größe bringen.", "Choose a picture, bring it to size with two points and a length."), draw: anim::picture, start: Start::Picture },
    Tip { group: G::Insert, icon: Icon::Import, name: Text::new("Importieren", "Import"), what: Text::new("Holt ein Modell aus einer Datei ins Design: STEP, STL, 3MF, OBJ, IGES.", "Brings a model from a file into the design: STEP, STL, 3MF, OBJ, IGES."), how: Text::new("Datei wählen oder einfach ins Fenster ziehen.", "Choose a file or just drop it into the window."), draw: anim::import, start: Start::Import },
    Tip { group: G::Insert, icon: Icon::Primitive, name: Text::new("Grundkörper", "Primitives"), what: Text::new("Fertige Grundkörper: Quader, Zylinder, Kugel, Kegel, Ring.", "Ready-made basic bodies: box, cylinder, sphere, cone, torus."), how: Text::new("Grundkörper antippen, Form wählen, Größe eintippen.", "Tap Primitives, choose a shape, type the size."), draw: anim::primitive, start: Start::Primitives },
    Tip { group: G::Construct, icon: Icon::Plane, name: Text::new("Ebene", "Plane"), what: Text::new("Eine zusätzliche Ebene zum Skizzieren, versetzt oder gedreht.", "An extra plane to sketch on, offset or turned."), how: Text::new("Grundebene wählen oder flache Fläche antippen, Abstand oder Winkel eintippen.", "Choose a base plane or tap a flat face, type distance or angle."), draw: anim::plane, start: Start::Body(B::Plane) },
    Tip { group: G::Construct, icon: Icon::Axis, name: Text::new("Achse", "Axis"), what: Text::new("Eine Achse zum Drehen und für Kreismuster: entlang einer Kante oder durch die Mitte einer runden Fläche.", "An axis to revolve and pattern about: along an edge or through the middle of a round face."), how: Text::new("Gerade oder runde Kante oder runde Fläche antippen, Fertig. Bei Rotation und Muster steht sie dann zur Wahl.", "Tap a straight or round edge or a round face, Done. Revolve and Pattern then offer it."), draw: anim::axis, start: Start::Body(B::Axis) },
    Tip { group: G::Construct, icon: Icon::Point, name: Text::new("Punkt", "Point"), what: Text::new("Ein fester Punkt an einer Ecke, der Mitte einer Kante oder dem Mittelpunkt einer runden Form.", "A fixed point at a corner, the middle of an edge or the centre of a round shape."), how: Text::new("Ecke, Kante oder runde Fläche antippen, Fertig. In Skizzen auf seiner Ebene rastet er ein.", "Tap a corner, an edge or a round face, Done. Sketches on its plane snap to it."), draw: anim::point, start: Start::Body(B::Point) },
    Tip { group: G::Transform, icon: Icon::Move, name: Text::new("Bewegen/Drehen", "Move/Rotate"), what: Text::new("Verschiebt und dreht ganze Körper, auf Wunsch als Kopie.", "Moves and turns whole bodies, as a copy if you like."), how: Text::new("Körper antippen, an den Pfeilen schieben, an den Ringen drehen.", "Tap a body, drag the arrows to move, the rings to turn."), draw: anim::move_body, start: Start::Move },
    Tip { group: G::Transform, icon: Icon::Align, name: Text::new("Ausrichten", "Align"), what: Text::new("Legt einen Körper an einen anderen an: Fläche auf Fläche, Ecke auf Ecke oder Mitte auf Mitte.", "Puts a body against another: face on face, corner on corner or middle on middle."), how: Text::new("Erst am Körper antippen, was sich bewegt, dann am anderen, wohin.", "Tap what moves on one body first, then where on the other."), draw: anim::move_body, start: Start::Body(B::Align) },
    Tip { group: G::Transform, icon: Icon::Scale, name: Text::new("Skalieren", "Scale"), what: Text::new("Macht einen Körper größer oder kleiner, gleichmäßig oder je Achse.", "Makes a body bigger or smaller, evenly or per axis."), how: Text::new("Körper antippen, Faktor in Prozent eintippen, Fertig.", "Tap a body, type the factor in percent, Done."), draw: anim::scale, start: Start::Body(B::Scale) },
    Tip { group: G::Transform, icon: Icon::Mirror, name: Text::new("Spiegeln", "Mirror"), what: Text::new("Spiegelt Körper an einer Ebene: symmetrische Teile nur halb zeichnen.", "Mirrors bodies at a plane: draw symmetric parts only by half."), how: Text::new("Körper antippen (oder ein Element im Verlauf öffnen), Ebene wählen, Fertig.", "Tap bodies (or open a feature in the history), choose the plane, Done."), draw: anim::mirror, start: Start::Mirror },
    Tip { group: G::Transform, icon: Icon::Pattern, name: Text::new("Muster", "Pattern"), what: Text::new("Wiederholt Körper in einer Reihe oder im Kreis: Rippen, Speichen, Füße.", "Repeats bodies in a row or a circle: ribs, spokes, feet."), how: Text::new("Körper antippen (oder ein Element im Verlauf öffnen), Reihe oder Kreis, Anzahl und Abstand eintippen.", "Tap bodies (or open a feature in the history), row or circle, type count and spacing."), draw: anim::pattern, start: Start::Pattern },
    Tip { group: G::Create, icon: Icon::Extrude, name: Text::new("Extrudieren", "Extrude"), what: Text::new("Macht aus einer Skizze einen Körper, indem sie in die Höhe gezogen wird.", "Turns a sketch into a body by pulling it up."), how: Text::new("Nach dem Skizzieren Extrudieren antippen, Höhe eintippen, Fertig.", "After sketching tap Extrude, type the height, Done."), draw: anim::extrude, start: Start::Extrude },
    Tip { group: G::Create, icon: Icon::Revolve, name: Text::new("Rotation", "Revolve"), what: Text::new("Dreht eine Skizze um eine Achse: so entstehen Rundteile wie Vasen, Knöpfe, Räder.", "Spins a sketch about an axis: round parts like vases, knobs, wheels."), how: Text::new("Halbes Profil skizzieren, Rotation antippen, Achse und Winkel wählen.", "Sketch half the profile, tap Revolve, choose axis and angle."), draw: anim::revolve, start: Start::Revolve },
    Tip { group: G::Create, icon: Icon::Loft, name: Text::new("Loft", "Loft"), what: Text::new("Fließender Körper zwischen zwei oder mehr Skizzen, etwa von eckig nach rund.", "A smooth body between two or more sketches, say from square to round."), how: Text::new("Skizzen auf verschiedenen Höhen zeichnen, Loft antippen, der Reihe nach anhaken.", "Draw sketches at different heights, tap Loft, tick them in order."), draw: anim::loft, start: Start::Body(B::Loft) },
    Tip { group: G::Create, icon: Icon::Sweep, name: Text::new("Sweep", "Sweep"), what: Text::new("Führt ein Profil entlang eines Pfads: Rohre, Griffe, Schläuche.", "Runs a profile along a path: pipes, handles, hoses."), how: Text::new("Profil und Pfad je als Skizze zeichnen, Sweep antippen, beide wählen.", "Draw the profile and the path as sketches, tap Sweep, choose both."), draw: anim::sweep, start: Start::Body(B::Sweep) },
    Tip { group: G::Create, icon: Icon::Emboss, name: Text::new("Prägen", "Emboss"), what: Text::new("Schreibt Text erhaben oder vertieft auf eine Fläche, auch um eine runde Wand.", "Writes text raised or sunk onto a face, round walls too."), how: Text::new("Prägen antippen, Fläche antippen, Text schreiben, Fertig.", "Tap Emboss, tap a face, write the text, Done."), draw: anim::emboss, start: Start::Body(B::Emboss) },
    Tip { group: G::Create, icon: Icon::Thread, name: Text::new("Gewinde", "Thread"), what: Text::new("Schneidet ein echtes, druckbares Gewinde in eine Welle oder Bohrung.", "Cuts a real, printable thread into a shaft or a hole."), how: Text::new("Runde Fläche antippen, Größe wählen (Automatisch passt meist), Fertig.", "Tap a round face, choose the size (Automatic usually fits), Done."), draw: anim::thread, start: Start::Thread },
    Tip { group: G::Modify, icon: Icon::Pull, name: Text::new("Fläche ziehen", "Pull face"), what: Text::new("Zieht eine Fläche heraus oder drückt sie hinein. Ist sie das Ende einer Extrusion, ändert sich deren Höhe.", "Pulls a face out or pushes it in. When it ends an extrusion, that extrusion's height changes."), how: Text::new("Fläche antippen und den Pfeil ziehen, oder den Abstand eintippen (minus = hinein).", "Tap a face and drag the arrow, or type the distance (minus = in)."), draw: anim::pull, start: Start::Pull },
    Tip { group: G::Modify, icon: Icon::OffsetFace, name: Text::new("Fläche versetzen", "Offset face"), what: Text::new("Verschiebt Flächen, auch runde: eine Bohrung weiter, eine Welle dicker.", "Moves faces, round ones too: a hole wider, a shaft thicker."), how: Text::new("Flächen antippen, Abstand eintippen (minus = hinein), Fertig.", "Tap faces, type the distance (minus = inwards), Done."), draw: anim::offset_face, start: Start::Body(B::OffsetFace) },
    Tip { group: G::Modify, icon: Icon::Fillet, name: Text::new("Abrundung", "Fillet"), what: Text::new("Rundet Kanten ab: angenehmer anzufassen und stabiler.", "Rounds edges off: nicer to hold and stronger."), how: Text::new("Kanten antippen, Radius eintippen, die Vorschau prüfen, Fertig.", "Tap edges, type the radius, check the preview, Done."), draw: anim::fillet, start: Start::Fillet },
    Tip { group: G::Modify, icon: Icon::Chamfer, name: Text::new("Abschrägung", "Chamfer"), what: Text::new("Schrägt Kanten gerade ab, zum Beispiel als Einführhilfe.", "Bevels edges straight, for example to help something slide in."), how: Text::new("Kanten antippen, Abstand eintippen, Fertig.", "Tap edges, type the distance, Done."), draw: anim::chamfer, start: Start::Chamfer },
    Tip { group: G::Modify, icon: Icon::Shell, name: Text::new("Gehäuse", "Shell"), what: Text::new("Macht einen Körper hohl, mit gleich dicken Wänden: aus einem Klotz wird eine Box.", "Makes a body hollow with even walls: a block becomes a box."), how: Text::new("Die Flächen antippen, die offen sein sollen, Wandstärke eintippen, Fertig.", "Tap the faces to leave open, type the wall thickness, Done."), draw: anim::shell, start: Start::Shell },
    Tip { group: G::Modify, icon: Icon::Combine, name: Text::new("Vereinigung", "Union"), what: Text::new("Verbindet Körper zu einem.", "Joins bodies into one."), how: Text::new("Erst den Körper antippen, der bleibt, dann die anderen, Fertig.", "Tap the body that stays first, then the others, Done."), draw: anim::combine, start: Start::Combine(0) },
    Tip { group: G::Modify, icon: Icon::Combine, name: Text::new("Subtrahieren", "Subtract"), what: Text::new("Schneidet einen Körper aus einem anderen aus.", "Cuts one body out of another."), how: Text::new("Erst den Körper antippen, der bleibt, dann die Werkzeugkörper, Fertig.", "Tap the body that stays first, then the tool bodies, Done."), draw: anim::combine, start: Start::Combine(1) },
    Tip { group: G::Modify, icon: Icon::Combine, name: Text::new("Schnittmenge", "Intersect"), what: Text::new("Behält nur, was die Körper gemeinsam haben.", "Keeps only what the bodies share."), how: Text::new("Die Körper nacheinander antippen, Fertig.", "Tap the bodies one after the other, Done."), draw: anim::combine, start: Start::Combine(2) },
    Tip { group: G::Modify, icon: Icon::Split, name: Text::new("Körper teilen", "Split body"), what: Text::new("Schneidet einen Körper in zwei, etwa um ihn in Teilen zu drucken.", "Cuts a body in two, for example to print it in parts."), how: Text::new("Körper antippen, Schnittebene und Höhe wählen, Fertig.", "Tap a body, choose the cutting plane and where, Done."), draw: anim::split, start: Start::Body(B::Split) },
    Tip { group: G::Right, icon: Icon::Measure, name: Text::new("Messen", "Measure"), what: Text::new("Zeigt Länge, Durchmesser, Fläche, Abstand und Winkel.", "Shows length, diameter, area, distance and angle."), how: Text::new("Kante, Fläche oder Punkt antippen, für Abstand und Winkel ein zweites.", "Tap an edge, face or point, a second one for distance and angle."), draw: anim::measure, start: Start::Measure },
];

/// The body tools of `group`, with their place in the Tipps.
pub(super) fn tools_in(group: Group) -> impl Iterator<Item = (usize, &'static Tip)> {
    BODY_TIPS.iter().enumerate().filter(move |(_, t)| t.group == group)
}

const SKETCH_TIPS: [Tip; 17] = [
    Tip { group: G::Sketch, icon: Icon::Line, name: Text::new("Linie", "Line"), what: Text::new("Gerade Linien, aneinander gehängt.", "Straight lines, one after the other."), how: Text::new("Punkte antippen; Startpunkt schließt, Enter beendet.", "Tap points; the start point closes, Enter ends."), draw: anim::line, start: Start::Draw(Tool::Line) },
    Tip { group: G::Sketch, icon: Icon::Rectangle, name: Text::new("Rechteck", "Rectangle"), what: Text::new("Ein Rechteck aus zwei Ecken.", "A rectangle from two corners."), how: Text::new("Aufziehen oder zwei Ecken antippen; Maße unten eintippen.", "Drag or tap two corners; type the sizes below."), draw: anim::rectangle, start: Start::Draw(Tool::Rectangle) },
    Tip { group: G::Sketch, icon: Icon::Circle, name: Text::new("Kreis", "Circle"), what: Text::new("Ein Kreis vom Mittelpunkt aus.", "A circle from its centre."), how: Text::new("Mittelpunkt setzen, aufziehen oder Durchmesser eintippen.", "Set the centre, drag or type the diameter."), draw: anim::circle, start: Start::Draw(Tool::Circle) },
    Tip { group: G::Sketch, icon: Icon::Arc, name: Text::new("Bogen", "Arc"), what: Text::new("Ein Kreisbogen durch drei Punkte.", "An arc through three points."), how: Text::new("Anfang, Ende, dann die Wölbung antippen.", "Tap the start, the end, then the bulge."), draw: anim::arc, start: Start::Draw(Tool::Arc) },
    Tip { group: G::Sketch, icon: Icon::Slot, name: Text::new("Langloch", "Slot"), what: Text::new("Ein Langloch mit runden Enden.", "A slot with round ends."), how: Text::new("Beide Mittelpunkte setzen, Breite unten.", "Set both centres, width below."), draw: anim::slot, start: Start::Draw(Tool::Slot) },
    Tip { group: G::Sketch, icon: Icon::Polygon, name: Text::new("Polygon", "Polygon"), what: Text::new("Ein regelmäßiges Vieleck, etwa ein Sechskant.", "A regular polygon, a hexagon for instance."), how: Text::new("Mitte setzen, eine Ecke setzen, Eckenzahl unten.", "Set the centre, a corner, number of corners below."), draw: anim::polygon, start: Start::Draw(Tool::Polygon) },
    Tip { group: G::Sketch, icon: Icon::Spline, name: Text::new("Spline", "Spline"), what: Text::new("Eine weiche, frei geschwungene Kurve.", "A smooth free-flowing curve."), how: Text::new("Punkte antippen; letzten nochmal antippen beendet.", "Tap points; tap the last one again to end."), draw: anim::spline, start: Start::Draw(Tool::Spline) },
    Tip { group: G::Sketch, icon: Icon::Text, name: Text::new("Text", "Text"), what: Text::new("Schrift in der Skizze, zum Prägen oder Ausschneiden.", "Lettering in the sketch, to emboss or cut."), how: Text::new("Wörter unten eintippen, dann den Anfang der Zeile antippen.", "Type the words below, then tap where the line starts."), draw: anim::text, start: Start::Draw(Tool::Text) },
    Tip { group: G::Sketch, icon: Icon::Trim, name: Text::new("Beschneiden", "Trim"), what: Text::new("Entfernt ein Linienstück bis zum nächsten Schnittpunkt.", "Removes a piece of line up to the next crossing."), how: Text::new("Das Stück antippen, das weg soll.", "Tap the piece to remove."), draw: anim::trim, start: Start::Draw(Tool::Trim) },
    Tip { group: G::Sketch, icon: Icon::Offset, name: Text::new("Kante versetzen", "Offset edge"), what: Text::new("Zieht Linien oder Kreise mit Abstand nach, etwa für eine Wand.", "Traces lines or circles at a distance, for a wall say."), how: Text::new("Linie, Bogen oder Kreis antippen, Abstand unten.", "Tap a line, arc or circle, distance below."), draw: anim::offset, start: Start::Draw(Tool::Offset) },
    Tip { group: G::Sketch, icon: Icon::Corner, name: Text::new("Ecke abrunden", "Round corner"), what: Text::new("Rundet Ecken der Skizze ab.", "Rounds corners of the sketch."), how: Text::new("Ecken antippen, Radius unten.", "Tap corners, radius below."), draw: anim::corner, start: Start::Draw(Tool::Corner) },
    Tip { group: G::Sketch, icon: Icon::Project, name: Text::new("Projizieren", "Project"), what: Text::new("Holt Kanten eines Körpers in die Skizze, um daran weiterzuzeichnen.", "Brings a body's edges into the sketch to draw on from them."), how: Text::new("Kante oder Fläche eines Körpers antippen.", "Tap an edge or face of a body."), draw: anim::project, start: Start::Draw(Tool::Project) },
    Tip { group: G::Sketch, icon: Icon::Dimension, name: Text::new("Bemaßen", "Dimension"), what: Text::new("Legt ein Maß fest: Länge, Durchmesser, Radius.", "Sets a size: length, diameter, radius."), how: Text::new("Linie oder Kreis antippen, Maß eintippen. Schneller: das Maß direkt antippen.", "Tap a line or circle, type the size. Quicker: tap the size itself."), draw: anim::dimension, start: Start::Draw(Tool::Dimension) },
    Tip { group: G::Sketch, icon: Icon::HorizVert, name: Text::new("Horizontal/Vertikal", "Horizontal/vertical"), what: Text::new("Stellt eine Linie genau waagerecht oder senkrecht.", "Makes a line exactly horizontal or vertical."), how: Text::new("Linie antippen.", "Tap a line."), draw: anim::align, start: Start::Draw(Tool::HorizVert) },
    Tip { group: G::Sketch, icon: Icon::Parallel, name: Text::new("Parallel", "Parallel"), what: Text::new("Macht zwei Linien parallel.", "Makes two lines parallel."), how: Text::new("Erst die Linie antippen, die bleibt, dann die andere.", "Tap the line that stays, then the other."), draw: anim::parallel, start: Start::Draw(Tool::Parallel) },
    Tip { group: G::Sketch, icon: Icon::Perpendicular, name: Text::new("Senkrecht", "Perpendicular"), what: Text::new("Stellt zwei Linien im rechten Winkel zueinander.", "Sets two lines at a right angle."), how: Text::new("Beide Linien nacheinander antippen.", "Tap both lines one after the other."), draw: anim::perpendicular, start: Start::Draw(Tool::Perpendicular) },
    Tip { group: G::Sketch, icon: Icon::Equal, name: Text::new("Gleich", "Equal"), what: Text::new("Macht zwei Linien gleich lang oder zwei Kreise gleich groß.", "Makes two lines as long or two circles as big."), how: Text::new("Beide nacheinander antippen.", "Tap both one after the other."), draw: anim::equal, start: Start::Draw(Tool::Equal) },
];

/// The tip at `i`: the body tools first, then the sketch tools.
fn tip(i: usize) -> &'static Tip {
    BODY_TIPS.get(i).unwrap_or_else(|| &SKETCH_TIPS[(i - BODY_TIPS.len()).min(SKETCH_TIPS.len() - 1)])
}

/// The steps of Erste Schritte: what to do, and when it is done.
const TOUR: [Text; 4] = [
    Text::new("Tippe links auf Skizze und wähle Oben (XY).", "Tap Sketch on the left and choose Top (XY)."),
    Text::new("Zieh im Raster ein Rechteck auf.", "Drag out a rectangle on the grid."),
    Text::new("Tippe links oben auf Fertig.", "Tap Done at the top left."),
    Text::new("Tippe links auf Erstellen › Extrudieren und dann auf Fertig: dein erster Körper.", "Tap Create › Extrude on the left, then Done: your first body."),
];

impl FormPlyApp {
    /// The Tipps window.
    pub(super) fn tips_window(&mut self, ctx: &egui::Context) {
        if !self.is_open(Panel::Tips) {
            return;
        }
        let mut open = true;
        let mut start = None;
        let mut tour = false;
        // the list opens at its top, wherever it was scrolled the last time it was open
        let shown = egui::Id::unique("tips-shown");
        let frame = ctx.cumulative_frame_nr();
        let fresh = ctx.data_mut(|d| {
            let last = d.get_temp::<u64>(shown);
            d.insert_temp(shown, frame);
            last.is_none_or(|l| l + 1 != frame)
        });
        // on a tablet as high as three quarters of the screen
        let tall = if crate::platform::MOBILE { (ctx.content_rect().height() * 0.75).max(450.0) } else { 450.0 };
        style::window_over(ctx, "tips", &mut open, egui::Window::new(t!("Tipps", "Tips")).collapsible(false).resizable(false).auto_sized().anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]), |ui| {
            // as high as the list shows (the line between list and text would fill the screen)
            ui.set_max_height(tall);
            ui.horizontal_top(|ui| {
                let mut list = egui::ScrollArea::vertical().max_height(tall - 20.0);
                if fresh {
                    list = list.vertical_scroll_offset(0.0);
                }
                list.show(ui, |ui| ui.vertical(|ui| {
                    ui.set_width(170.0);
                    if ui.selectable_label(false, egui::RichText::new(t!("Erste Schritte", "First steps")).strong().color(style::pal().accent)).clicked() {
                        tour = true;
                    }
                    ui.add_space(6.0);
                    // the body tools by the rail's groups, then the tools of a sketch
                    let groups = Group::RAIL.iter().map(|(g, _, name)| (name.get(), tools_in(*g).map(|(i, _)| i).collect::<Vec<_>>()));
                    let right: (&str, Vec<usize>) = (t!("Rechts", "Right"), tools_in(Group::Right).map(|(i, _)| i).collect());
                    let sketch: (&str, Vec<usize>) = (t!("In der Skizze", "In a sketch"), (BODY_TIPS.len()..BODY_TIPS.len() + SKETCH_TIPS.len()).collect());
                    for (title, list) in groups.chain([right, sketch]) {
                        style::dim(ui, title);
                        for i in list {
                            let t = tip(i);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                                crate::icons::paint(ui.painter(), r, t.icon, if self.tip == i { style::pal().accent } else { style::pal().text_dim });
                                if ui.selectable_label(self.tip == i, t.name.get()).clicked() {
                                    self.tip = i;
                                }
                            });
                        }
                        ui.add_space(6.0);
                    }
                }));
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    let t = tip(self.tip);
                    ui.label(egui::RichText::new(t.name.get()).size(18.0).strong());
                    ui.add_space(4.0);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(330.0, 210.0), egui::Sense::hover());
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, 12.0, style::pal().art_ground);
                    let time = ui.input(|i| i.time);
                    (t.draw)(&p, rect.shrink(16.0), ease((time / 3.0).fract() as f32));
                    ui.ctx().request_repaint();
                    ui.add_space(8.0);
                    ui.label(t.what.get());
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(t.how.get()).color(style::pal().text_dim));
                    ui.add_space(10.0);
                    if style::main_button(ui, t!("Ausprobieren", "Try it"), true) {
                        start = Some(t.start);
                    }
                });
            });
        });
        if !open {
            self.close_panel(Panel::Tips);
        }
        if tour {
            self.close_panel(Panel::Tips);
            self.tour = Some(0);
        }
        if let Some(s) = start {
            self.close_panel(Panel::Tips);
            self.start_tip(s);
        }
    }

    /// Whether `s` is the tool in use (its button is lit).
    pub(super) fn started(&self, s: Start) -> bool {
        let body = self.body_state().map(|b| &b.setup);
        match s {
            Start::Sketch => self.sketching(),
            Start::Extrude => matches!(self.mode, Mode::Op(Op::Extrude)),
            Start::Revolve => matches!(self.mode, Mode::Op(Op::Revolve)),
            Start::Pull => matches!(self.mode, Mode::PickFace(FaceMode::Pull) | Mode::Op(Op::Pull(_))),
            Start::Move => matches!(self.mode, Mode::Move(_)),
            Start::Fillet => matches!(self.mode, Mode::Op(Op::Fillet(_))),
            Start::Chamfer => matches!(self.mode, Mode::Op(Op::Chamfer(_))),
            Start::Thread => matches!(self.mode, Mode::Thread(_)),
            Start::Shell => matches!(self.mode, Mode::Op(Op::Shell(_))),
            Start::Body(b) => body.is_some_and(|s| s.tool() == b),
            Start::Combine(op) => matches!(body, Some(body_tools::Setup::Combine { op: o, .. }) if *o == op),
            Start::Mirror => matches!(self.mode, Mode::Op(Op::Mirror(_))),
            Start::Pattern => matches!(self.mode, Mode::Op(Op::Pattern(_))),
            Start::Measure => matches!(self.mode, Mode::Op(Op::Measure { .. })),
            Start::Primitives => self.primitives.is_some(),
            Start::Picture => self.reference.is_some(),
            Start::Import => false,
            Start::Draw(tool) => self.sketching() && self.tool == tool,
        }
    }

    pub(super) fn start_tip(&mut self, s: Start) {
        let body_tool = !matches!(s, Start::Draw(_) | Start::Sketch);
        if body_tool && self.sketching() {
            self.status = (t!("Erst die Skizze mit Fertig abschließen", "Finish the sketch with Done first").into(), true);
            return;
        }
        match s {
            Start::Sketch => self.start_sketch("XY"),
            Start::Extrude => self.set_mode(Mode::Op(Op::Extrude)),
            Start::Revolve => self.set_mode(Mode::Op(Op::Revolve)),
            Start::Pull => self.set_mode(Mode::PickFace(FaceMode::Pull)),
            Start::Move => self.toggle_move_tool(),
            Start::Fillet => self.set_mode(Mode::Op(Op::Fillet(Vec::new()))),
            Start::Chamfer => self.set_mode(Mode::Op(Op::Chamfer(Vec::new()))),
            Start::Thread => self.toggle_thread_tool(),
            Start::Shell => self.set_mode(Mode::Op(Op::Shell(Vec::new()))),
            Start::Body(b) => self.toggle_body_tool(b),
            Start::Combine(op) => self.start_combine(op),
            Start::Primitives => {
                self.end_mode();
                self.primitives = if self.primitives.is_some() { None } else { Some(fmt_mm(20.0)) };
            }
            Start::Picture => self.reference_button(),
            Start::Import => self.import(),
            Start::Mirror => {
                let bodies = self.bodies_to_start_with();
                self.set_mode(Mode::Op(Op::Mirror(bodies)));
            }
            Start::Pattern => {
                let bodies = self.bodies_to_start_with();
                if let Some((n, _)) = bodies.first() {
                    self.pattern_spacing_for(&n.clone());
                }
                self.set_mode(Mode::Op(Op::Pattern(bodies)));
            }
            Start::Measure => self.set_mode(Mode::Op(Op::Measure { picks: Vec::new(), result: Vec::new() })),
            Start::Draw(tool) => {
                if !self.sketching() {
                    self.start_sketch("XY");
                }
                self.set_tool(tool);
            }
        }
    }

    /// Erste Schritte: a bubble at the top that says what to do next, and moves on by itself
    /// when it is done.
    pub(super) fn tour(&mut self, ctx: &egui::Context) {
        if self.tour.is_none() && !self.prefs.tour_done && self.session.design().features.is_empty() && !self.start_page {
            self.tour = Some(0);
        }
        let Some(step) = self.tour else { return };
        let curves = crate::sketch_pick::curves(&self.session).len();
        let has_body = self.session.world_state().is_ok_and(|s| !s.bodies.is_empty());
        let done = match step {
            0 => self.sketching(),
            1 => self.sketching() && curves > 0,
            2 => !self.sketching() && !self.session.design().features.is_empty(),
            3 => has_body,
            _ => false,
        };
        if done {
            self.tour = Some(step + 1);
        }
        let step = self.tour.unwrap_or(0);
        let mut close = false;
        egui::Area::new(egui::Id::unique("tour")).anchor(egui::Align2::CENTER_TOP, [0.0, 70.0]).show(ctx, |ui| {
            style::pill().inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(text) = TOUR.get(step) {
                        ui.label(egui::RichText::new(tf!("Schritt {} von {}", "Step {} of {}", step + 1, TOUR.len())).color(style::pal().accent).strong());
                        ui.label(text.get());
                        close = ui.button(t!("Überspringen", "Skip")).clicked();
                    } else {
                        ui.label(egui::RichText::new(t!("Geschafft!", "Done!")).color(style::pal().accent).strong());
                        ui.label(t!("Vorlagen findest du unter Projekte, Tipps mit dem ? unten rechts.", "Templates are under Projects, tips behind the ? at the bottom right."));
                        close = style::main_button(ui, "OK", true);
                    }
                });
            });
        });
        if close {
            self.tour = None;
            self.prefs.tour_done = true;
            self.prefs.save();
        }
    }
}

/// Slow in, slow out, and a short pause at the end of each round.
fn ease(t: f32) -> f32 {
    let t = (t / 0.8).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The drawings: each fills `r`, `t` running from 0 to 1.
mod anim {
    use super::*;
    use std::f32::consts::{PI, TAU};

    fn thin() -> egui::Stroke {
        egui::Stroke::new(1.0, style::pal().accent.gamma_multiply(0.45))
    }

    fn pt(r: Rect, x: f32, y: f32) -> Pos2 {
        // x, y from -1 to 1 across the smaller side, y up
        let s = r.width().min(r.height()) / 2.0;
        r.center() + vec2(x * s, -y * s)
    }

    fn poly(p: &Painter, pts: Vec<Pos2>, closed: bool) {
        if closed {
            p.add(egui::Shape::closed_line(pts, stroke()));
        } else {
            p.add(egui::Shape::line(pts, stroke()));
        }
    }

    fn circle_pts(r: Rect, c: [f32; 2], rad: f32, a0: f32, a1: f32) -> Vec<Pos2> {
        (0..=40).map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / 40.0;
            pt(r, c[0] + rad * a.cos(), c[1] + rad * a.sin())
        }).collect()
    }

    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    fn iso(r: Rect) -> Iso {
        Iso::new(r, r.height() / 120.0, 22.0)
    }

    fn arrow(p: &Painter, a: Pos2, b: Pos2) {
        crate::direct::arrow(p, a, b, false);
    }

    pub fn sketch(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let plane = vec![i.p(-50.0, -40.0, 0.0), i.p(50.0, -40.0, 0.0), i.p(50.0, 40.0, 0.0), i.p(-50.0, 40.0, 0.0)];
        p.add(egui::Shape::convex_polygon(plane, fill().gamma_multiply(0.5), thin()));
        let (x, y) = (lerp(-20.0, 30.0, t), lerp(-15.0, 22.0, t));
        poly(p, vec![i.p(-20.0, -15.0, 0.0), i.p(x, -15.0, 0.0), i.p(x, y, 0.0), i.p(-20.0, y, 0.0)], true);
        p.circle_filled(i.p(x, y, 0.0), 3.5, style::pal().accent);
    }

    pub fn extrude(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        i.cuboid(p, [-25.0, -20.0, 0.0], [25.0, 20.0, 1.0 + 35.0 * t], fill());
        arrow(p, i.p(0.0, 0.0, 1.0 + 35.0 * t), i.p(0.0, 0.0, 12.0 + 35.0 * t));
    }

    pub fn revolve(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        p.line_segment([i.p(0.0, 0.0, -5.0), i.p(0.0, 0.0, 55.0)], egui::Stroke::new(1.0, style::pal().text_dim));
        let a1 = TAU * t;
        for z in [0.0, 45.0] {
            let ring: Vec<Pos2> = (0..=40).map(|k| {
                let a = a1 * k as f32 / 40.0;
                i.p(30.0 * a.cos(), 30.0 * a.sin(), z)
            }).collect();
            p.add(egui::Shape::line(ring, stroke()));
        }
        // the profile, turned to where the sweep has got
        let (c, s) = (a1.cos(), a1.sin());
        let prof = [(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (18.0, 18.0), (18.0, 45.0), (0.0, 45.0)];
        let pts: Vec<Pos2> = prof.iter().map(|(rr, z)| i.p(rr * c, rr * s, *z)).collect();
        p.add(egui::Shape::closed_line(pts, egui::Stroke::new(2.0, style::pal().accent)));
    }

    pub fn pull(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let h = 15.0 + 20.0 * (t * PI).sin();
        i.cuboid(p, [-25.0, -20.0, 0.0], [25.0, 20.0, h], fill());
        let top = vec![i.p(-25.0, -20.0, h), i.p(25.0, -20.0, h), i.p(25.0, 20.0, h), i.p(-25.0, 20.0, h)];
        p.add(egui::Shape::convex_polygon(top, style::pal().accent.gamma_multiply(0.35), stroke()));
        arrow(p, i.p(0.0, 0.0, h), i.p(0.0, 0.0, h + 14.0));
    }

    pub fn move_body(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let x = lerp(-35.0, 15.0, t);
        p.add(egui::Shape::dashed_line(&[i.p(-35.0, -12.0, 0.0), i.p(-15.0, -12.0, 0.0), i.p(-15.0, 12.0, 0.0), i.p(-35.0, 12.0, 0.0), i.p(-35.0, -12.0, 0.0)], thin(), 4.0, 3.0));
        i.cuboid(p, [x, -12.0, 0.0], [x + 20.0, 12.0, 20.0], fill());
        let c = i.p(x + 10.0, 0.0, 20.0);
        arrow(p, c, c + vec2(34.0, 17.0));
        p.circle_filled(c, 3.5, egui::Color32::WHITE);
    }

    /// A slab seen from above with one corner cut by `corner` (rounded or bevelled).
    fn corner_slab(p: &Painter, r: Rect, t: f32, round: bool) {
        let k = 0.6 * t;
        let mut pts = vec![pt(r, -0.8, -0.6), pt(r, 0.6 - k, -0.6)];
        if round {
            pts.extend(circle_pts(r, [0.6 - k, -0.6 + k], k, -PI / 2.0, 0.0));
        } else {
            pts.push(pt(r, 0.6, -0.6 + k));
        }
        pts.extend([pt(r, 0.6, 0.6), pt(r, -0.8, 0.6)]);
        p.add(egui::Shape::closed_line(pts, stroke()));
        p.add(egui::Shape::dashed_line(&[pt(r, 0.0, -0.6), pt(r, 0.6, -0.6), pt(r, 0.6, 0.0)], thin(), 4.0, 3.0));
    }

    pub fn fillet(p: &Painter, r: Rect, t: f32) {
        corner_slab(p, r, t, true);
    }

    pub fn chamfer(p: &Painter, r: Rect, t: f32) {
        corner_slab(p, r, t, false);
    }

    /// A shaft on which the thread grows from the bottom up: the crests wind round the front
    /// of it, and its outline turns into teeth.
    pub fn thread(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        // the shaft stands from z = -32 to 42, about the middle of the picture
        let (rad, bottom, top, pitch, depth) = (20.0, -32.0, 42.0, 6.5, 3.2);
        i.cylinder(p, [0.0, 0.0], rad, [bottom, top], fill());
        let z0 = bottom + 5.0;
        let z1 = z0 + (top - 8.0 - z0) * t;
        if z1 < z0 + 1.0 {
            return;
        }
        let line = egui::Stroke::new(1.7, style::pal().accent);
        // the crests on the near side: one helix, starting at the right-hand outline
        let at = |a: f32, rr: f32, z: f32| i.p(rr * a.cos(), rr * a.sin(), z);
        let steps = ((z1 - z0) / pitch * 64.0) as usize + 2;
        let mut near: Vec<Pos2> = Vec::new();
        for k in 0..=steps {
            let z = z0 + (z1 - z0) * k as f32 / steps as f32;
            let a = (z - z0) / pitch * TAU - PI / 4.0;
            if a.cos() + a.sin() > -0.02 {
                near.push(at(a, rad + depth * 0.5, z));
            } else if near.len() > 1 {
                p.add(egui::Shape::line(std::mem::take(&mut near), line));
            } else {
                near.clear();
            }
        }
        if near.len() > 1 {
            p.add(egui::Shape::line(near, line));
        }
        // the teeth on both outlines: a crest wherever the helix passes it
        for (a, crest_first) in [(-PI / 4.0, true), (3.0 * PI / 4.0, false)] {
            let mut teeth = Vec::new();
            let mut z = z0;
            let mut crest = crest_first;
            while z <= z1 + 0.01 {
                teeth.push(at(a, if crest { rad + depth } else { rad }, z));
                z += pitch / 2.0;
                crest = !crest;
            }
            if teeth.len() > 1 {
                p.add(egui::Shape::line(teeth, line));
            }
        }
    }

    pub fn shell(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        i.cuboid(p, [-30.0, -22.0, 0.0], [30.0, 22.0, 30.0], fill());
        let w = 30.0 - 26.0 * t;
        let inner = vec![i.p(-w, -w * 0.73, 30.0), i.p(w, -w * 0.73, 30.0), i.p(w, w * 0.73, 30.0), i.p(-w, w * 0.73, 30.0)];
        p.add(egui::Shape::convex_polygon(inner, fill().gamma_multiply(0.55), stroke()));
    }

    pub fn offset_face(p: &Painter, r: Rect, t: f32) {
        let outer = circle_pts(r, [0.0, 0.0], 0.8, 0.0, TAU);
        p.add(egui::Shape::closed_line(outer, stroke()));
        let rad = lerp(0.25, 0.5, (t * PI).sin());
        p.add(egui::Shape::closed_line(circle_pts(r, [0.0, 0.0], rad, 0.0, TAU), egui::Stroke::new(2.0, style::pal().accent)));
        p.add(egui::Shape::dashed_line(&circle_pts(r, [0.0, 0.0], 0.25, 0.0, TAU), thin(), 4.0, 3.0));
    }

    pub fn loft(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let sq = [(-22.0, -22.0), (22.0, -22.0), (22.0, 22.0), (-22.0, 22.0)];
        p.add(egui::Shape::closed_line(sq.iter().map(|(x, y)| i.p(*x, *y, 0.0)).collect(), stroke()));
        let top: Vec<Pos2> = (0..=40).map(|k| {
            let a = k as f32 / 40.0 * TAU;
            i.p(14.0 * a.cos(), 14.0 * a.sin(), 50.0)
        }).collect();
        p.add(egui::Shape::closed_line(top, stroke()));
        let n = (4.0 * t).ceil() as usize;
        for (k, (x, y)) in sq.iter().enumerate().take(n) {
            let a = PI / 4.0 + k as f32 * PI / 2.0 + PI;
            p.line_segment([i.p(*x, *y, 0.0), i.p(14.0 * a.cos(), 14.0 * a.sin(), 50.0)], stroke());
        }
    }

    pub fn sweep(p: &Painter, r: Rect, t: f32) {
        let path = |u: f32| pt(r, lerp(-0.8, 0.8, u), 0.4 * (u * PI * 1.5).sin() - 0.1);
        let all: Vec<Pos2> = (0..=40).map(|k| path(k as f32 / 40.0)).collect();
        p.add(egui::Shape::dashed_line(&all, thin(), 4.0, 3.0));
        let done: Vec<Pos2> = (0..=40).map(|k| path(t * k as f32 / 40.0)).collect();
        p.add(egui::Shape::line(done, egui::Stroke::new(16.0, fill())));
        let head = path(t);
        p.circle(head, 8.0, fill(), stroke());
    }

    pub fn emboss(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        i.cuboid(p, [-45.0, -25.0, 0.0], [45.0, 25.0, 5.0], fill());
        let at = i.p(-18.0, 8.0, 5.0);
        for k in 0..3 {
            let off = vec2(0.0, -(k as f32) * 2.0 * t);
            p.text(at + off, egui::Align2::LEFT_CENTER, "Abc", egui::FontId::proportional(22.0), style::pal().accent.gamma_multiply(if k == 2 { 1.0 } else { 0.3 }));
        }
    }

    pub fn combine(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let x = lerp(-45.0, -18.0, t);
        i.cuboid(p, [0.0, -15.0, 0.0], [30.0, 15.0, 25.0], fill());
        i.cuboid(p, [x, -10.0, 0.0], [x + 25.0, 10.0, 15.0], fill());
    }

    pub fn scale(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let s = lerp(0.5, 1.0, t);
        i.cuboid(p, [-20.0 * s, -15.0 * s, 0.0], [20.0 * s, 15.0 * s, 30.0 * s], fill());
    }

    pub fn split(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let gap = 14.0 * ((t - 0.4).max(0.0) / 0.6);
        i.cuboid(p, [-25.0, -18.0, 0.0], [25.0, 18.0, 16.0], fill());
        i.cuboid(p, [-25.0, -18.0, 16.0 + gap], [25.0, 18.0, 32.0 + gap], fill());
        let z = 16.0 + gap / 2.0;
        let plane = vec![i.p(-35.0, -28.0, z), i.p(35.0, -28.0, z), i.p(35.0, 28.0, z), i.p(-35.0, 28.0, z)];
        p.add(egui::Shape::convex_polygon(plane, style::pal().accent.gamma_multiply(0.12 * (1.0 - t)), thin()));
    }

    pub fn mirror(p: &Painter, r: Rect, t: f32) {
        p.add(egui::Shape::dashed_line(&[pt(r, 0.0, -0.9), pt(r, 0.0, 0.9)], thin(), 6.0, 4.0));
        let shape = [(-0.15, -0.6), (-0.8, -0.6), (-0.8, 0.1), (-0.45, 0.6), (-0.15, 0.6)];
        poly(p, shape.iter().map(|(x, y)| pt(r, *x, *y)).collect(), false);
        let k = t;
        poly(p, shape.iter().map(|(x, y)| pt(r, -x * k + x * (1.0 - k) * 0.0 + 0.0, *y)).collect(), false);
    }

    pub fn pattern(p: &Painter, r: Rect, t: f32) {
        p.add(egui::Shape::closed_line(vec![pt(r, -0.9, -0.35), pt(r, 0.9, -0.35), pt(r, 0.9, 0.35), pt(r, -0.9, 0.35)], stroke()));
        let n = 1 + (4.0 * t).round() as i32;
        for k in 0..n {
            p.add(egui::Shape::closed_line(circle_pts(r, [-0.65 + k as f32 * 0.32, 0.0], 0.12, 0.0, TAU), stroke()));
        }
    }

    pub fn plane(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let base = vec![i.p(-40.0, -30.0, 0.0), i.p(40.0, -30.0, 0.0), i.p(40.0, 30.0, 0.0), i.p(-40.0, 30.0, 0.0)];
        p.add(egui::Shape::convex_polygon(base, fill().gamma_multiply(0.4), thin()));
        let z = 40.0 * t;
        let up = vec![i.p(-40.0, -30.0, z), i.p(40.0, -30.0, z), i.p(40.0, 30.0, z), i.p(-40.0, 30.0, z)];
        p.add(egui::Shape::convex_polygon(up, style::pal().accent.gamma_multiply(0.18), stroke()));
    }

    /// A block, its edge drawn out into a dash-dot axis.
    pub fn axis(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        i.cuboid(p, [-25.0, -18.0, 0.0], [25.0, 18.0, 24.0], fill());
        let reach = 20.0 + 25.0 * t;
        let line = [i.p(-25.0 - reach, 18.0, 24.0), i.p(25.0 + reach, 18.0, 24.0)];
        p.add(egui::Shape::dashed_line(&line, stroke(), 9.0, 4.0));
    }

    /// A block, a point coming up at its corner.
    pub fn point(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        i.cuboid(p, [-25.0, -18.0, 0.0], [25.0, 18.0, 24.0], fill());
        let at = i.p(25.0, -18.0, 24.0);
        let arm = 4.0 + 8.0 * t;
        for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            p.line_segment([at - d * arm, at + d * arm], stroke());
        }
        p.circle_filled(at, 3.0, style::pal().accent);
    }

    pub fn measure(p: &Painter, r: Rect, t: f32) {
        let a = pt(r, -0.7, -0.2);
        let b = pt(r, lerp(-0.3, 0.7, t), -0.2);
        p.line_segment([a + vec2(0.0, 12.0), a + vec2(0.0, -12.0)], stroke());
        p.line_segment([b + vec2(0.0, 12.0), b + vec2(0.0, -12.0)], stroke());
        p.line_segment([a, b], stroke());
        let mm = 20.0 + 60.0 * t;
        crate::direct::label(p, a + (b - a) * 0.5 + vec2(0.0, -20.0), &format!("{mm:.0} mm"), true);
    }

    /// A picture laid on the ground, a line drawn over its outline.
    pub fn picture(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let frame = vec![i.p(-45.0, -32.0, 0.0), i.p(45.0, -32.0, 0.0), i.p(45.0, 32.0, 0.0), i.p(-45.0, 32.0, 0.0)];
        p.add(egui::Shape::convex_polygon(frame, fill().gamma_multiply(0.6), thin()));
        let hill = [(-38.0, -20.0), (-12.0, 10.0), (4.0, -4.0), (22.0, 18.0), (38.0, -20.0)];
        p.add(egui::Shape::line(hill.iter().map(|(x, y)| i.p(*x, *y, 0.0)).collect(), thin()));
        let n = 1 + (t * (hill.len() - 1) as f32).round() as usize;
        poly(p, hill[..n].iter().map(|(x, y)| i.p(*x, *y, 0.0)).collect(), false);
    }

    /// A model dropping in from above.
    pub fn import(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let ground = vec![i.p(-40.0, -30.0, 0.0), i.p(40.0, -30.0, 0.0), i.p(40.0, 30.0, 0.0), i.p(-40.0, 30.0, 0.0)];
        p.add(egui::Shape::convex_polygon(ground, fill().gamma_multiply(0.4), thin()));
        let z = 45.0 * (1.0 - t);
        i.cuboid(p, [-15.0, -15.0, z], [15.0, 15.0, z + 22.0], fill());
        arrow(p, i.p(0.0, 0.0, z + 52.0), i.p(0.0, 0.0, z + 30.0));
    }

    /// A box and a cylinder growing out of the ground.
    pub fn primitive(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let h = 2.0 + 28.0 * t;
        i.cuboid(p, [-40.0, -12.0, 0.0], [-10.0, 12.0, h], fill());
        i.cylinder(p, [22.0, 0.0], 14.0, [0.0, h], fill());
    }

    pub fn line(p: &Painter, r: Rect, t: f32) {
        let pts = [(-0.8, -0.5), (-0.1, 0.5), (0.4, -0.2), (0.8, 0.4)];
        let seg = t * 3.0;
        let mut v = vec![pt(r, pts[0].0, pts[0].1)];
        for k in 0..3 {
            let u = (seg - k as f32).clamp(0.0, 1.0);
            if u <= 0.0 {
                break;
            }
            let (a, b) = (pts[k], pts[k + 1]);
            v.push(pt(r, lerp(a.0, b.0, u), lerp(a.1, b.1, u)));
        }
        for q in &v {
            p.circle_filled(*q, 3.0, style::pal().accent);
        }
        poly(p, v, false);
    }

    pub fn rectangle(p: &Painter, r: Rect, t: f32) {
        let (x, y) = (lerp(-0.6, 0.7, t), lerp(-0.4, 0.5, t));
        poly(p, vec![pt(r, -0.6, -0.4), pt(r, x, -0.4), pt(r, x, y), pt(r, -0.6, y)], true);
        p.circle_filled(pt(r, x, y), 3.5, style::pal().accent);
    }

    pub fn circle(p: &Painter, r: Rect, t: f32) {
        let rad = lerp(0.05, 0.7, t);
        poly(p, circle_pts(r, [0.0, 0.0], rad, 0.0, TAU), true);
        crate::direct::center_dot(p, pt(r, 0.0, 0.0), false);
        p.line_segment([pt(r, 0.0, 0.0), pt(r, rad, 0.0)], thin());
    }

    pub fn arc(p: &Painter, r: Rect, t: f32) {
        let bulge = lerp(0.0, 0.6, t);
        let pts: Vec<Pos2> = (0..=30).map(|k| {
            let u = k as f32 / 30.0;
            pt(r, lerp(-0.7, 0.7, u), bulge * (u * PI).sin() - 0.2)
        }).collect();
        poly(p, pts, false);
        p.circle_filled(pt(r, 0.0, bulge - 0.2), 3.5, style::pal().accent);
    }

    pub fn slot(p: &Painter, r: Rect, t: f32) {
        let len = lerp(0.0, 0.9, t);
        let (a, b, w) = (-0.45, -0.45 + len, 0.22);
        let mut v = circle_pts(r, [b, 0.0], w, -PI / 2.0, PI / 2.0);
        v.extend(circle_pts(r, [a, 0.0], w, PI / 2.0, PI * 1.5));
        poly(p, v, true);
    }

    pub fn polygon(p: &Painter, r: Rect, t: f32) {
        let turn = t * PI / 3.0;
        let v: Vec<Pos2> = (0..6).map(|k| {
            let a = turn + k as f32 * TAU / 6.0;
            pt(r, 0.7 * a.cos(), 0.7 * a.sin())
        }).collect();
        poly(p, v, true);
        crate::direct::center_dot(p, pt(r, 0.0, 0.0), false);
    }

    pub fn spline(p: &Painter, r: Rect, t: f32) {
        let f = |u: f32| pt(r, lerp(-0.8, 0.8, u), 0.45 * (u * TAU).sin() * (1.0 - 0.3 * u));
        let v: Vec<Pos2> = (0..=50).map(|k| f(t * k as f32 / 50.0)).collect();
        poly(p, v, false);
        for k in 0..5 {
            let u = k as f32 / 4.0;
            if u <= t {
                p.circle_filled(f(u), 3.0, style::pal().accent);
            }
        }
    }

    pub fn text(p: &Painter, r: Rect, t: f32) {
        let word = "FormPly";
        let n = (word.len() as f32 * t).ceil() as usize;
        p.text(pt(r, -0.7, 0.0), egui::Align2::LEFT_CENTER, &word[..n.min(word.len())], egui::FontId::proportional(34.0), style::pal().accent);
    }

    pub fn trim(p: &Painter, r: Rect, t: f32) {
        p.line_segment([pt(r, -0.8, 0.0), pt(r, 0.8, 0.0)], stroke());
        p.line_segment([pt(r, -0.2, -0.7), pt(r, -0.2, 0.7)], stroke());
        p.line_segment([pt(r, -0.2, 0.0), pt(r, 0.8, 0.0)], egui::Stroke::new(2.5, style::pal().art_ground));
        p.line_segment([pt(r, -0.2, 0.0), pt(r, 0.8, 0.0)], egui::Stroke::new(1.3, style::pal().accent.gamma_multiply(1.0 - t)));
    }

    pub fn offset(p: &Painter, r: Rect, t: f32) {
        let sq = |d: f32| vec![pt(r, -0.5 - d, -0.4 - d), pt(r, 0.5 + d, -0.4 - d), pt(r, 0.5 + d, 0.4 + d), pt(r, -0.5 - d, 0.4 + d)];
        poly(p, sq(0.0), true);
        p.add(egui::Shape::closed_line(sq(0.25 * t), egui::Stroke::new(1.6, style::pal().accent.gamma_multiply(0.7))));
    }

    pub fn corner(p: &Painter, r: Rect, t: f32) {
        let k = 0.35 * t;
        let mut v = vec![pt(r, -0.7, -0.5), pt(r, 0.7 - k, -0.5)];
        v.extend(circle_pts(r, [0.7 - k, -0.5 + k], k, -PI / 2.0, 0.0));
        v.extend([pt(r, 0.7, 0.5), pt(r, -0.7, 0.5)]);
        poly(p, v, true);
    }

    pub fn project(p: &Painter, r: Rect, t: f32) {
        let i = iso(r);
        let plane = vec![i.p(-45.0, -35.0, 0.0), i.p(45.0, -35.0, 0.0), i.p(45.0, 35.0, 0.0), i.p(-45.0, 35.0, 0.0)];
        p.add(egui::Shape::convex_polygon(plane, fill().gamma_multiply(0.4), thin()));
        i.cuboid(p, [-15.0, -12.0, 25.0], [15.0, 12.0, 40.0], fill());
        let z = lerp(25.0, 0.0, t);
        let shadow = vec![i.p(-15.0, -12.0, z), i.p(15.0, -12.0, z), i.p(15.0, 12.0, z), i.p(-15.0, 12.0, z)];
        p.add(egui::Shape::closed_line(shadow, egui::Stroke::new(1.6, style::pal().accent)));
    }

    pub fn dimension(p: &Painter, r: Rect, t: f32) {
        let x = lerp(0.2, 0.7, t);
        p.line_segment([pt(r, -0.7, -0.2), pt(r, x, -0.2)], stroke());
        crate::direct::label(p, pt(r, (x - 0.7) / 2.0, 0.1), &format!("{:.0} mm", lerp(30.0, 50.0, t)), true);
    }

    fn turning_line(p: &Painter, r: Rect, from: f32, to: f32, t: f32, at: [f32; 2]) {
        let a = lerp(from, to, t);
        let (c, s) = (a.cos() * 0.6, a.sin() * 0.6);
        p.line_segment([pt(r, at[0] - c, at[1] - s), pt(r, at[0] + c, at[1] + s)], egui::Stroke::new(1.8, style::pal().accent));
    }

    pub fn align(p: &Painter, r: Rect, t: f32) {
        turning_line(p, r, 0.45, 0.0, t, [0.0, 0.0]);
    }

    pub fn parallel(p: &Painter, r: Rect, t: f32) {
        p.line_segment([pt(r, -0.6, 0.35), pt(r, 0.6, 0.55)], stroke());
        turning_line(p, r, -0.4, 0.165, t, [0.0, -0.3]);
    }

    pub fn perpendicular(p: &Painter, r: Rect, t: f32) {
        p.line_segment([pt(r, -0.7, -0.4), pt(r, 0.7, -0.4)], stroke());
        turning_line(p, r, 1.1, PI / 2.0, t, [0.0, 0.15]);
    }

    pub fn equal(p: &Painter, r: Rect, t: f32) {
        p.line_segment([pt(r, -0.7, 0.35), pt(r, 0.5, 0.35)], stroke());
        p.line_segment([pt(r, -0.7, -0.35), pt(r, lerp(-0.1, 0.5, t), -0.35)], egui::Stroke::new(1.8, style::pal().accent));
        for y in [0.35, -0.35] {
            p.text(pt(r, 0.7, y), egui::Align2::LEFT_CENTER, "=", egui::FontId::proportional(16.0), style::pal().accent);
        }
    }
}
