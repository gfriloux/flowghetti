//! Placed scene → draw.io XML.
//!
//! The only module that knows draw.io's file format and style syntax.

use super::super::{ResourceCategory, Theme};
use super::layout::{Placement, Point, Rect};
use super::scene::{Family, Icon, Look, Scene};
use crate::model::GroupKind;

/// The AWS brand colours, by service family. Like the icons themselves, they do
/// not follow the theme.
const AWS_COMPUTE: &str = "#ED7100";
const AWS_DATABASE: &str = "#C925D1";
const AWS_NETWORKING: &str = "#8C4FFF";
/// Text colour AWS uses next to its icons, for themes that do not set one.
const AWS_INK: &str = "#232F3E";

pub(super) fn write(
    scene: &Scene,
    placement: &Placement,
    theme: &Theme,
    title: Option<&str>,
) -> String {
    let background = match theme.bg {
        Some(colour) => format!(" background=\"{colour}\""),
        None => String::new(),
    };
    let mut out = format!(
        "<mxfile><diagram name=\"flows\"><mxGraphModel grid=\"0\" page=\"0\"{background}><root>\
         <mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>\n"
    );

    // The title sits above the diagram, spanning its width.
    if let Some(title) = title {
        let font = match theme.node_font {
            Some(colour) => format!("fontColor={colour};"),
            None => String::new(),
        };
        let style =
            format!("text;html=0;align=center;verticalAlign=middle;fontSize=16;fontStyle=1;{font}");
        let at = Rect {
            x: 0.0,
            y: -44.0,
            w: placement.width,
            h: 32.0,
        };
        out.push_str(&vertex("title", title, None, &style, "1", at));
    }

    for (z, zone) in scene.zones.iter().enumerate() {
        let style = zone_style(zone.kind, theme);
        out.push_str(&vertex(
            &format!("z{z}"),
            &zone.label,
            None,
            &style,
            "1",
            placement.zones[z],
        ));
    }

    for (n, cell) in scene.cells.iter().enumerate() {
        let parent = match cell.zone {
            Some(z) => format!("z{z}"),
            None => "1".to_string(),
        };
        out.push_str(&vertex(
            &format!("n{n}"),
            &cell.label,
            cell.tooltip.as_deref(),
            &cell_style(&cell.look, theme),
            &parent,
            placement.cells[n],
        ));
    }

    for (e, arrow) in scene.arrows.iter().enumerate() {
        let route = &placement.arrows[e];
        let (Some(&start), Some(&end)) = (route.points.first(), route.points.last()) else {
            continue;
        };
        let (exit_x, exit_y) = anchor(start, absolute(scene, placement, arrow.from));
        let (entry_x, entry_y) = anchor(end, absolute(scene, placement, arrow.to));
        let colour = theme.edge_color(&arrow.category);
        let width = if arrow.emphasis.thick || arrow.emphasis.bold {
            "2.2"
        } else {
            "1.4"
        };
        let dashed = if arrow.emphasis.dashed {
            "dashed=1;"
        } else {
            ""
        };
        let style = format!(
            "rounded=1;arcSize=6;html=0;endArrow=block;endFill=1;strokeColor={colour};\
             strokeWidth={width};{dashed}exitX={};exitY={};exitDx=0;exitDy=0;\
             entryX={};entryY={};entryDx=0;entryDy=0;",
            ratio(exit_x),
            ratio(exit_y),
            ratio(entry_x),
            ratio(entry_y),
        );
        let bends: String = route.points[1..route.points.len() - 1]
            .iter()
            .map(|p| format!("<mxPoint x=\"{}\" y=\"{}\"/>", num(p.x), num(p.y)))
            .collect();
        out.push_str(&format!(
            "<mxCell id=\"e{e}\" style=\"{style}\" edge=\"1\" parent=\"1\" source=\"n{}\" \
             target=\"n{}\"><mxGeometry relative=\"1\" as=\"geometry\">\
             <Array as=\"points\">{bends}</Array></mxGeometry></mxCell>\n",
            arrow.from, arrow.to,
        ));

        // The label is a child of its arrow, so it follows when the arrow is
        // moved by hand. draw.io anchors such a child at the middle of the
        // path; the offset brings it to the spot the layout reserved for it.
        let middle = midpoint(&route.points);
        let dx = route.label.x + route.label.w / 2.0 - middle.x;
        let dy = route.label.y + route.label.h / 2.0 - middle.y;
        let weight = if arrow.emphasis.bold {
            "fontStyle=1;"
        } else {
            ""
        };
        out.push_str(&format!(
            "<mxCell id=\"e{e}l\" value=\"{}\" style=\"edgeLabel;html=0;align=center;\
             verticalAlign=middle;resizable=0;points=[];fontSize=10;fontColor={colour};\
             labelBackgroundColor=none;{weight}\" vertex=\"1\" connectable=\"0\" parent=\"e{e}\">\
             <mxGeometry relative=\"1\" as=\"geometry\"><mxPoint x=\"{}\" y=\"{}\" as=\"offset\"/>\
             </mxGeometry></mxCell>\n",
            escape(&arrow.labels.join("\n")),
            num(dx),
            num(dy),
        ));
    }

    out.push_str("</root></mxGraphModel></diagram></mxfile>\n");
    out
}

/// One vertex cell. A tooltip needs draw.io's `UserObject` wrapper, which then
/// carries the id and the label in place of the cell.
fn vertex(
    id: &str,
    label: &str,
    tooltip: Option<&str>,
    style: &str,
    parent: &str,
    at: Rect,
) -> String {
    let geometry = format!(
        "<mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>",
        num(at.x),
        num(at.y),
        num(at.w),
        num(at.h),
    );
    let label = escape(label);
    match tooltip {
        Some(tooltip) => format!(
            "<UserObject id=\"{id}\" label=\"{label}\" tooltip=\"{}\">\
             <mxCell style=\"{style}\" vertex=\"1\" parent=\"{parent}\">{geometry}</mxCell>\
             </UserObject>\n",
            escape(tooltip),
        ),
        None => format!(
            "<mxCell id=\"{id}\" value=\"{label}\" style=\"{style}\" vertex=\"1\" \
             parent=\"{parent}\">{geometry}</mxCell>\n"
        ),
    }
}

fn zone_style(kind: GroupKind, theme: &Theme) -> String {
    // The VPC keeps the official AWS group frame whatever the theme.
    if kind == GroupKind::Vpc {
        return format!(
            "shape=mxgraph.aws4.group;grIcon=mxgraph.aws4.group_vpc2;grStroke=1;\
             strokeColor={AWS_NETWORKING};fillColor=none;fontColor={AWS_NETWORKING};\
             verticalAlign=top;align=left;spacingLeft=30;dashed=0;html=0;container=1;\
             collapsible=0;"
        );
    }
    let paint = theme.group_style(&kind);
    format!(
        "rounded=1;arcSize=2;verticalAlign=top;align=left;spacingLeft=10;fontStyle=1;html=0;\
         container=1;collapsible=0;fillColor={};strokeColor={};fontColor={};",
        paint.fill, paint.border, paint.font,
    )
}

fn cell_style(look: &Look, theme: &Theme) -> String {
    let font = |fallback: Option<&str>| match theme.node_font.or(fallback) {
        Some(colour) => format!("fontColor={colour};"),
        None => String::new(),
    };
    // A themed box: `fill` may be an `a:b` vertical gradient.
    let boxed = |shape: &str, fill: &str, border: &str, dashed: bool| {
        let fill = match fill.split_once(':') {
            Some((top, bottom)) => format!("fillColor={top};gradientColor={bottom};"),
            None => format!("fillColor={fill};"),
        };
        let dashed = if dashed { "dashed=1;" } else { "" };
        format!(
            "{shape}html=0;{fill}strokeColor={border};strokeWidth=1.6;{dashed}{}",
            font(None)
        )
    };
    match look {
        Look::Icon(Icon { name, family, tile }) => {
            let colour = match family {
                Family::Compute => AWS_COMPUTE,
                Family::Database => AWS_DATABASE,
                Family::Networking => AWS_NETWORKING,
            };
            let shape = if *tile {
                format!(
                    "strokeColor=#ffffff;fillColor={colour};shape=mxgraph.aws4.resourceIcon;\
                     resIcon=mxgraph.aws4.{name};"
                )
            } else {
                format!("strokeColor=none;fillColor={colour};shape=mxgraph.aws4.{name};")
            };
            format!(
                "sketch=0;outlineConnect=0;dashed=0;verticalLabelPosition=bottom;\
                 verticalAlign=top;align=center;html=0;fontSize=11;aspect=fixed;{shape}{}",
                font(Some(AWS_INK))
            )
        }
        Look::Box(category) => {
            let (shape, paint) = match category {
                ResourceCategory::LoadBalancer => ("ellipse;", &theme.lb),
                ResourceCategory::Database => ("shape=cylinder3;boundedLbl=1;size=8;", &theme.db),
                ResourceCategory::Serverless => ("shape=component;", &theme.serverless),
                ResourceCategory::Compute => ("rounded=1;", &theme.compute),
                ResourceCategory::Other => ("rounded=1;", &theme.resource_other),
            };
            boxed(shape, paint.fill, paint.border, false)
        }
        Look::Cidr => boxed(
            "shape=note;size=10;",
            theme.cidr.fill,
            theme.cidr.border,
            false,
        ),
        Look::PrefixList => boxed(
            "shape=note;size=10;",
            theme.prefix_list.fill,
            theme.prefix_list.border,
            false,
        ),
        Look::Unresolved => boxed(
            "shape=note;size=10;",
            theme.unresolved.fill,
            theme.unresolved.border,
            true,
        ),
    }
}

/// A cell's rectangle in absolute coordinates (the placement stores a zone
/// member relative to its zone).
fn absolute(scene: &Scene, placement: &Placement, cell: usize) -> Rect {
    let mut at = placement.cells[cell];
    if let Some(z) = scene.cells[cell].zone {
        at.x += placement.zones[z].x;
        at.y += placement.zones[z].y;
    }
    at
}

/// Where `point` sits on `cell`, as draw.io's `0..=1` attachment ratios.
fn anchor(point: Point, cell: Rect) -> (f64, f64) {
    let along = |value: f64, start: f64, length: f64| {
        if length > 0.0 {
            ((value - start) / length).clamp(0.0, 1.0)
        } else {
            0.5
        }
    };
    (
        along(point.x, cell.x, cell.w),
        along(point.y, cell.y, cell.h),
    )
}

/// The point halfway along a polyline, by length.
fn midpoint(path: &[Point]) -> Point {
    let length = |a: &Point, b: &Point| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let mut remaining = path.windows(2).map(|s| length(&s[0], &s[1])).sum::<f64>() / 2.0;
    for segment in path.windows(2) {
        let (a, b) = (&segment[0], &segment[1]);
        let step = length(a, b);
        if step > 0.0 && remaining <= step {
            let t = remaining / step;
            return Point {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
        }
        remaining -= step;
    }
    path.last().copied().unwrap_or(Point { x: 0.0, y: 0.0 })
}

/// Escape text for an XML attribute. Labels are plain text for draw.io
/// (`html=0`), so a line break is a character reference, not markup. A
/// character XML forbids becomes U+FFFD.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#9;"),
            '\r' => out.push_str("&#13;"),
            // XML 1.0 has no way to carry these, even as a reference: a file
            // containing one does not open.
            c if c < ' ' || c == '\u{FFFE}' || c == '\u{FFFF}' => out.push('\u{FFFD}'),
            c => out.push(c),
        }
    }
    out
}

/// An attachment ratio, four decimals, never `-0`.
fn ratio(value: f64) -> String {
    let text = format!("{value:.4}");
    if text == "-0.0000" {
        "0.0000".to_string()
    } else {
        text
    }
}

/// A coordinate with one decimal. Never `-0.0`, which would make two equal
/// layouts differ textually.
fn num(value: f64) -> String {
    let text = format!("{value:.1}");
    if text == "-0.0" {
        "0.0".to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn num_keeps_one_decimal() {
        assert_eq!(num(12.345), "12.3");
        assert_eq!(num(7.0), "7.0");
    }

    #[test]
    fn num_never_writes_negative_zero() {
        assert_eq!(num(-0.0), "0.0");
        assert_eq!(num(-0.04), "0.0");
    }

    #[test]
    fn escape_covers_xml_specials_and_line_breaks() {
        assert_eq!(
            escape("a & <b> \"c\"\nd"),
            "a &amp; &lt;b&gt; &quot;c&quot;&#10;d"
        );
    }

    #[test]
    fn escape_never_emits_a_character_xml_forbids() {
        // A control character is illegal in XML 1.0 even as a reference; tab and
        // carriage return are legal but must be references to survive in an
        // attribute.
        assert_eq!(
            escape("a\u{1}b\tc\rd\u{FFFE}"),
            "a\u{FFFD}b&#9;c&#13;d\u{FFFD}"
        );
    }

    #[test]
    fn anchor_is_relative_to_the_cell_and_clamped() {
        let cell = Rect {
            x: 100.0,
            y: 50.0,
            w: 48.0,
            h: 48.0,
        };
        assert_eq!(anchor(Point { x: 148.0, y: 62.0 }, cell), (1.0, 0.25));
        assert_eq!(anchor(Point { x: 99.0, y: 200.0 }, cell), (0.0, 1.0));
    }

    #[test]
    fn midpoint_follows_the_path_length() {
        let path = [
            Point { x: 0.0, y: 0.0 },
            Point { x: 10.0, y: 0.0 },
            Point { x: 10.0, y: 30.0 },
        ];
        assert_eq!(midpoint(&path), Point { x: 10.0, y: 10.0 });
    }
}
