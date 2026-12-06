//! Scene → positions and routes.
//!
//! The only module that knows the layout engine (`elkrs`, a Rust port of the
//! Eclipse Layout Kernel's layered algorithm). Swapping the engine touches
//! nothing else.

use super::scene::Scene;
use crate::model::GroupKind;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    Right,
    Down,
    Left,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub(super) x: f64,
    pub(super) y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) w: f64,
    pub(super) h: f64,
}

/// One arrow's path, in absolute coordinates.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Route {
    /// Start, bends, end.
    pub(super) points: Vec<Point>,
    pub(super) label: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placement {
    pub(super) width: f64,
    pub(super) height: f64,
    /// Absolute. Same order as `Scene::zones`.
    pub(super) zones: Vec<Rect>,
    /// Relative to the cell's zone when it has one, absolute otherwise. Same
    /// order as `Scene::cells`.
    pub(super) cells: Vec<Rect>,
    /// Same order as `Scene::arrows`.
    pub(super) arrows: Vec<Route>,
}

pub(super) fn place(scene: &Scene, direction: Direction) -> Result<Placement, String> {
    let input = elk_graph(scene, direction).to_string();
    // The engine is young: a panic inside it must surface as an ordinary error.
    let output = std::panic::catch_unwind(|| elkrs::create_elk().layout_json(&input))
        .map_err(|_| "the layout engine panicked".to_string())??;
    read_placement(scene, &output)
}

/// The scene as an ELK graph. Ids are generated from indices (`z0`, `n0`,
/// `e0`): zones are compound nodes, every arrow is declared at the root.
fn elk_graph(scene: &Scene, direction: Direction) -> Value {
    let cell = |i: usize| {
        let cell = &scene.cells[i];
        let mut node = json!({
            "id": format!("n{i}"),
            "width": cell.size.w,
            "height": cell.size.h,
        });
        if let Some(label) = cell.label_below {
            node["labels"] = json!([{ "text": cell.label, "width": label.w, "height": label.h }]);
            node["layoutOptions"] =
                json!({ "elk.nodeLabels.placement": "OUTSIDE V_BOTTOM H_CENTER" });
        }
        node
    };

    let mut children: Vec<Value> = scene
        .zones
        .iter()
        .enumerate()
        .map(|(z, zone)| {
            let mut options = json!({
                "elk.nodeLabels.placement": "INSIDE V_TOP H_LEFT",
                "elk.padding": "[top=34,left=24,bottom=24,right=24]",
            });
            // Everything outside the VPC is pinned to the first layer, so that
            // entry points read in the flow direction.
            if zone.kind != GroupKind::Vpc {
                options["elk.layered.layering.layerConstraint"] = json!("FIRST");
            }
            let members: Vec<Value> = (0..scene.cells.len())
                .filter(|&i| scene.cells[i].zone == Some(z))
                .map(cell)
                .collect();
            json!({
                "id": format!("z{z}"),
                "labels": [{
                    "text": zone.label,
                    "width": zone.label_size.w,
                    "height": zone.label_size.h,
                }],
                "layoutOptions": options,
                "children": members,
            })
        })
        .collect();
    children.extend(
        (0..scene.cells.len())
            .filter(|&i| scene.cells[i].zone.is_none())
            .map(cell),
    );

    let edges: Vec<Value> = scene
        .arrows
        .iter()
        .enumerate()
        .map(|(i, arrow)| {
            let (from, to) = if backward(scene, i) {
                (arrow.to, arrow.from)
            } else {
                (arrow.from, arrow.to)
            };
            json!({
                "id": format!("e{i}"),
                "sources": [format!("n{from}")],
                "targets": [format!("n{to}")],
                "labels": [{
                    "text": arrow.labels.join("\n"),
                    "width": arrow.label_size.w,
                    "height": arrow.label_size.h,
                }],
            })
        })
        .collect();

    let direction = match direction {
        Direction::Right => "RIGHT",
        Direction::Down => "DOWN",
        Direction::Left => "LEFT",
        Direction::Up => "UP",
    };
    json!({
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered",
            "elk.direction": direction,
            "elk.hierarchyHandling": "INCLUDE_CHILDREN",
            "elk.edgeRouting": "ORTHOGONAL",
            "elk.layered.spacing.nodeNodeBetweenLayers": "70",
            "elk.spacing.nodeNode": "40",
            "elk.spacing.edgeEdge": "12",
            "elk.spacing.edgeNode": "18",
            "elk.layered.spacing.edgeEdgeBetweenLayers": "12",
            "elk.layered.spacing.edgeNodeBetweenLayers": "18",
            "elk.edgeLabels.inline": "false",
            "elk.spacing.edgeLabel": "3",
        },
        "children": children,
        "edges": edges,
    })
}

/// Whether an arrow runs against the flow direction: it leaves the inside for
/// a pinned (outside) zone. The engine is given such an arrow reversed, so it is
/// routed like an inbound one instead of looping around the whole diagram; the
/// route is flipped back when read, so the arrowhead still ends on the outside.
fn backward(scene: &Scene, arrow: usize) -> bool {
    let pinned = |cell: usize| {
        scene.cells[cell]
            .zone
            .is_some_and(|z| scene.zones[z].kind != GroupKind::Vpc)
    };
    let arrow = &scene.arrows[arrow];
    pinned(arrow.to) && !pinned(arrow.from)
}

fn number(value: &Value, key: &str) -> Result<f64, String> {
    value[key]
        .as_f64()
        .ok_or_else(|| format!("layout output lacks `{key}`"))
}

fn rect(value: &Value) -> Result<Rect, String> {
    Ok(Rect {
        x: number(value, "x")?,
        y: number(value, "y")?,
        w: number(value, "width")?,
        h: number(value, "height")?,
    })
}

fn index(id: &str, prefix: char) -> Option<usize> {
    id.strip_prefix(prefix)?.parse().ok()
}

/// Every slot filled, or an error naming what the engine left out.
fn all<T>(found: Vec<Option<T>>, what: &str) -> Result<Vec<T>, String> {
    found
        .into_iter()
        .collect::<Option<Vec<T>>>()
        .ok_or_else(|| format!("layout output lacks some {what}"))
}

/// Read positions back from the engine's output, by generated id.
///
/// A node's coordinates are relative to its parent. An edge's are relative to
/// the node that carries it in the output (the root or a zone), so routes are
/// shifted by that owner's origin to make them absolute.
fn read_placement(scene: &Scene, output: &Value) -> Result<Placement, String> {
    let mut zones = vec![None; scene.zones.len()];
    let mut cells = vec![None; scene.cells.len()];
    let mut arrows = vec![None; scene.arrows.len()];

    let empty = Vec::new();
    let list = |value: &'_ Value, key: &str| value[key].as_array().unwrap_or(&empty).clone();

    let mut owners = vec![(output.clone(), Point { x: 0.0, y: 0.0 })];
    for child in list(output, "children") {
        let id = child["id"].as_str().unwrap_or_default();
        let place = rect(&child)?;
        if let Some(z) = index(id, 'z').filter(|&z| z < zones.len()) {
            zones[z] = Some(place);
            for member in list(&child, "children") {
                let id = member["id"].as_str().unwrap_or_default();
                if let Some(n) = index(id, 'n').filter(|&n| n < cells.len()) {
                    cells[n] = Some(rect(&member)?);
                }
            }
            owners.push((
                child,
                Point {
                    x: place.x,
                    y: place.y,
                },
            ));
        } else if let Some(n) = index(id, 'n').filter(|&n| n < cells.len()) {
            cells[n] = Some(place);
        }
    }

    for (owner, origin) in &owners {
        for edge in list(owner, "edges") {
            let id = edge["id"].as_str().unwrap_or_default();
            let Some(e) = index(id, 'e').filter(|&e| e < arrows.len()) else {
                continue;
            };
            let section = &edge["sections"][0];
            let point = |value: &Value| -> Result<Point, String> {
                Ok(Point {
                    x: number(value, "x")? + origin.x,
                    y: number(value, "y")? + origin.y,
                })
            };
            let mut points = vec![point(&section["startPoint"])?];
            for bend in list(section, "bendPoints") {
                points.push(point(&bend)?);
            }
            points.push(point(&section["endPoint"])?);
            let mut label = rect(&edge["labels"][0])?;
            label.x += origin.x;
            label.y += origin.y;
            if backward(scene, e) {
                points.reverse();
            }
            arrows[e] = Some(Route { points, label });
        }
    }

    Ok(Placement {
        width: number(output, "width").unwrap_or(0.0),
        height: number(output, "height").unwrap_or(0.0),
        zones: all(zones, "zones")?,
        cells: all(cells, "cells")?,
        arrows: all(arrows, "arrows")?,
    })
}

#[cfg(test)]
mod tests {
    use super::super::scene::{Arrow, Cell, Look, Size, Zone};
    use super::*;
    use crate::render::{EdgeCategory, Emphasis};

    fn cell(zone: Option<usize>) -> Cell {
        Cell {
            label: "x".to_string(),
            look: Look::Cidr,
            size: Size { w: 60.0, h: 36.0 },
            label_below: None,
            zone,
            tooltip: None,
        }
    }

    fn arrow(from: usize, to: usize) -> Arrow {
        Arrow {
            from,
            to,
            labels: vec!["tcp/443".to_string()],
            category: EdgeCategory::Secure,
            emphasis: Emphasis::default(),
            label_size: Size { w: 46.0, h: 13.0 },
        }
    }

    fn zone(label: &str, kind: GroupKind) -> Zone {
        Zone {
            label: label.to_string(),
            kind,
            label_size: Size { w: 80.0, h: 16.0 },
        }
    }

    fn two_cells(arrows: Vec<Arrow>) -> Scene {
        Scene {
            zones: vec![],
            cells: vec![cell(None), cell(None)],
            arrows,
        }
    }

    #[test]
    fn target_sits_right_of_source() {
        let p = place(&two_cells(vec![arrow(0, 1)]), Direction::Right).unwrap();
        assert!(p.cells[1].x > p.cells[0].x);
        assert_eq!((p.cells[0].w, p.cells[0].h), (60.0, 36.0));
    }

    #[test]
    fn down_direction_stacks_vertically() {
        let p = place(&two_cells(vec![arrow(0, 1)]), Direction::Down).unwrap();
        assert!(p.cells[1].y > p.cells[0].y);
    }

    #[test]
    fn external_zone_is_pinned_first() {
        // The only flow leaves the VPC: unpinned, External would land after it.
        let scene = Scene {
            zones: vec![
                zone("External", GroupKind::External),
                zone("VPC", GroupKind::Vpc),
            ],
            cells: vec![cell(Some(0)), cell(Some(1))],
            arrows: vec![arrow(1, 0)],
        };
        let p = place(&scene, Direction::Right).unwrap();
        assert!(p.zones[0].x < p.zones[1].x);
    }

    #[test]
    fn outbound_arrow_takes_the_short_way_back() {
        // A flow leaving the VPC for a pinned zone must not loop around the
        // diagram: it stays between its two ends, and still starts at its
        // real source.
        let scene = Scene {
            zones: vec![
                zone("External", GroupKind::External),
                zone("VPC", GroupKind::Vpc),
            ],
            cells: vec![cell(Some(0)), cell(Some(1))],
            arrows: vec![arrow(1, 0)],
        };
        let p = place(&scene, Direction::Right).unwrap();
        let outside_right = p.zones[0].x + p.cells[0].x + p.cells[0].w;
        let inside_left = p.zones[1].x + p.cells[1].x;
        let route = &p.arrows[0].points;
        assert!(
            (route[0].x - inside_left).abs() < 0.01,
            "starts on its source"
        );
        assert!((route[route.len() - 1].x - outside_right).abs() < 0.01);
        for point in route {
            assert!(point.x >= outside_right - 0.01 && point.x <= inside_left + 0.01);
        }
    }

    #[test]
    fn inbound_arrow_is_left_untouched() {
        let scene = Scene {
            zones: vec![
                zone("External", GroupKind::External),
                zone("VPC", GroupKind::Vpc),
            ],
            cells: vec![cell(Some(0)), cell(Some(1))],
            arrows: vec![arrow(0, 1)],
        };
        let p = place(&scene, Direction::Right).unwrap();
        let route = &p.arrows[0].points;
        assert!(route[0].x < route[route.len() - 1].x);
    }

    #[test]
    fn route_is_orthogonal_and_joins_its_ends() {
        let scene = Scene {
            zones: vec![
                zone("External", GroupKind::External),
                zone("VPC", GroupKind::Vpc),
            ],
            cells: vec![cell(Some(0)), cell(Some(1)), cell(Some(1))],
            arrows: vec![arrow(0, 1), arrow(1, 2), arrow(2, 0)],
        };
        let p = place(&scene, Direction::Right).unwrap();
        assert_eq!(p.arrows.len(), 3);
        for route in &p.arrows {
            assert!(route.points.len() >= 2);
            for pair in route.points.windows(2) {
                assert!(pair[0].x == pair[1].x || pair[0].y == pair[1].y);
            }
        }
        // Routes are absolute: the first arrow starts on the border of its
        // source cell, itself offset by its zone.
        let start = p.arrows[0].points[0];
        let (zone, source) = (p.zones[0], p.cells[0]);
        let (left, top) = (zone.x + source.x, zone.y + source.y);
        assert!(start.x >= left - 0.01 && start.x <= left + source.w + 0.01);
        assert!(start.y >= top - 0.01 && start.y <= top + source.h + 0.01);
    }

    #[test]
    fn placement_is_deterministic() {
        let scene = two_cells(vec![arrow(0, 1)]);
        assert_eq!(
            place(&scene, Direction::Right),
            place(&scene, Direction::Right)
        );
    }

    #[test]
    fn no_arrows_still_places() {
        let p = place(&two_cells(vec![]), Direction::Right).unwrap();
        assert_eq!(p.cells.len(), 2);
        assert!(p.arrows.is_empty());
    }

    #[test]
    fn empty_scene_places() {
        let scene = Scene {
            zones: vec![],
            cells: vec![],
            arrows: vec![],
        };
        assert!(place(&scene, Direction::Right).is_ok());
    }
}
