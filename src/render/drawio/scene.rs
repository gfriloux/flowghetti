//! Domain graph → scene: what each element looks like and how big it is.
//!
//! Presentation decisions only — no coordinates (see `layout`) and no draw.io
//! syntax (see `xml`).

use super::super::{EdgeCategory, Emphasis, ResourceCategory, classify, classify_edge, emphasis};
use crate::model::{Graph, GroupKind, NodeKind};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub(super) w: f64,
    pub(super) h: f64,
}

pub(super) struct Scene {
    /// Same order as `Graph::groups`.
    pub(super) zones: Vec<Zone>,
    /// Same order as `Graph::nodes`, followed by one cell per flow endpoint
    /// that names no node.
    pub(super) cells: Vec<Cell>,
    /// Sorted by `(from, to)`.
    pub(super) arrows: Vec<Arrow>,
}

pub(super) struct Zone {
    pub(super) label: String,
    pub(super) kind: GroupKind,
    pub(super) label_size: Size,
}

pub(super) struct Cell {
    /// The bare name under an icon, the model's full label otherwise.
    pub(super) label: String,
    pub(super) look: Look,
    pub(super) size: Size,
    /// `Some` when the label is drawn below an icon rather than inside a box.
    pub(super) label_below: Option<Size>,
    /// Index into `Scene::zones`.
    pub(super) zone: Option<usize>,
    pub(super) tooltip: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Look {
    Icon(Icon),
    /// A resource whose type has no known icon.
    Box(ResourceCategory),
    Cidr,
    PrefixList,
    Unresolved,
}

/// An AWS architecture icon: its name in the AWS icon set and the service
/// family that decides its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Icon {
    pub(super) name: &'static str,
    pub(super) family: Family,
    /// Drawn as a filled square tile (most services) or as a bare glyph (the
    /// individual load balancer kinds).
    pub(super) tile: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Family {
    Compute,
    Database,
    Networking,
}

/// One drawn arrow: every flow sharing a source and a destination.
pub(super) struct Arrow {
    /// Indices into `Scene::cells`.
    pub(super) from: usize,
    pub(super) to: usize,
    /// One `protocol/port` per merged flow, sorted.
    pub(super) labels: Vec<String>,
    /// The flows' shared category, `Neutral` when they differ.
    pub(super) category: EdgeCategory,
    /// The strongest emphasis among the merged flows.
    pub(super) emphasis: Emphasis,
    pub(super) label_size: Size,
}

const ICON_SIDE: f64 = 48.0;

/// The AWS icon for a free-form resource type, if one is known.
fn icon_for(type_: &str) -> Option<Icon> {
    use Family::{Compute, Database, Networking};
    let tile = |name, family| Icon {
        name,
        family,
        tile: true,
    };
    let glyph = |name| Icon {
        name,
        family: Networking,
        tile: false,
    };
    Some(match type_.to_ascii_lowercase().as_str() {
        "ec2" | "instance" | "vm" => tile("ec2", Compute),
        "ecs" | "container" => tile("ecs", Compute),
        "fargate" => tile("fargate", Compute),
        "eks" | "node" => tile("eks", Compute),
        "lambda" | "function" => tile("lambda", Compute),
        "rds" | "db" | "database" | "postgres" | "postgresql" | "mysql" | "mariadb" => {
            tile("rds", Database)
        }
        "aurora" => tile("aurora", Database),
        "dynamodb" => tile("dynamodb", Database),
        "elasticache" | "redis" | "memcached" => tile("elasticache", Database),
        "alb" => glyph("application_load_balancer"),
        "nlb" => glyph("network_load_balancer"),
        "elb" | "clb" => glyph("classic_load_balancer"),
        "gwlb" => glyph("gateway_load_balancer"),
        "lb" | "loadbalancer" => tile("elastic_load_balancing", Networking),
        _ => return None,
    })
}

/// `(longest line, line count)` of a possibly multi-line text, in characters.
fn extent(text: &str) -> (f64, f64) {
    let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    (longest as f64, text.lines().count().max(1) as f64)
}

fn box_size(label: &str) -> Size {
    let (longest, lines) = extent(label);
    Size {
        w: 7.5 * longest + 24.0,
        h: 22.0 + 14.0 * lines,
    }
}

pub(super) fn build(graph: &Graph) -> Scene {
    let zones = graph
        .groups
        .iter()
        .map(|group| Zone {
            label: group.label.clone(),
            kind: group.kind,
            label_size: Size {
                w: 7.0 * group.label.chars().count() as f64 + 30.0,
                h: 16.0,
            },
        })
        .collect();

    let mut cells: Vec<Cell> = graph
        .nodes
        .iter()
        .map(|node| {
            let zone = node
                .group
                .as_ref()
                .and_then(|id| graph.groups.iter().position(|group| &group.id == id));
            let icon = match &node.kind {
                NodeKind::Resource { type_ } => icon_for(type_),
                _ => None,
            };
            let (label, look, size, label_below) = match (icon, &node.kind) {
                (Some(icon), _) => {
                    // The icon says what the resource is: keep only its name.
                    let name = node.label.lines().next().unwrap_or("").to_string();
                    let below = Size {
                        w: 6.5 * name.chars().count() as f64,
                        h: 14.0,
                    };
                    let side = Size {
                        w: ICON_SIDE,
                        h: ICON_SIDE,
                    };
                    (name, Look::Icon(icon), side, Some(below))
                }
                (None, kind) => {
                    let look = match kind {
                        NodeKind::Resource { type_ } => Look::Box(classify(type_)),
                        NodeKind::Cidr => Look::Cidr,
                        NodeKind::PrefixList => Look::PrefixList,
                        NodeKind::Unresolved => Look::Unresolved,
                    };
                    (node.label.clone(), look, box_size(&node.label), None)
                }
            };
            Cell {
                label,
                look,
                size,
                label_below,
                zone,
                tooltip: node.tooltip.clone(),
            }
        })
        .collect();

    // Flows sharing both ends are drawn as one arrow. The map keeps the arrows
    // sorted by `(from, to)`.
    let mut index: BTreeMap<&str, usize> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    // A flow may name an endpoint that is no node (a typo in `from`/`to`). It
    // gets an unresolved-looking cell of its own, so the flow stays visible.
    for edge in &graph.edges {
        for id in [edge.from.as_str(), edge.to.as_str()] {
            if !index.contains_key(id) {
                index.insert(id, cells.len());
                cells.push(Cell {
                    label: id.to_string(),
                    look: Look::Unresolved,
                    size: box_size(id),
                    label_below: None,
                    zone: None,
                    tooltip: None,
                });
            }
        }
    }
    let mut merged: BTreeMap<(usize, usize), Vec<(String, EdgeCategory)>> = BTreeMap::new();
    for edge in &graph.edges {
        let (from, to) = (index[edge.from.as_str()], index[edge.to.as_str()]);
        merged
            .entry((from, to))
            .or_default()
            .push((edge.label(), classify_edge(&edge.protocol, &edge.port)));
    }
    let arrows = merged
        .into_iter()
        .map(|((from, to), mut flows)| {
            flows.sort_by(|a, b| a.0.cmp(&b.0));
            flows.dedup_by(|a, b| a.0 == b.0);
            let first = flows[0].1;
            let category = if flows.iter().all(|(_, c)| *c == first) {
                first
            } else {
                EdgeCategory::Neutral
            };
            let emphasis = flows.iter().fold(Emphasis::default(), |acc, (_, c)| {
                let e = emphasis(c);
                Emphasis {
                    bold: acc.bold || e.bold,
                    dashed: acc.dashed || e.dashed,
                    thick: acc.thick || e.thick,
                }
            });
            let labels: Vec<String> = flows.into_iter().map(|(label, _)| label).collect();
            let longest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let label_size = Size {
                w: 6.0 * longest as f64 + 4.0,
                h: 13.0 * labels.len() as f64,
            };
            Arrow {
                from,
                to,
                labels,
                category,
                emphasis,
                label_size,
            }
        })
        .collect();

    Scene {
        zones,
        cells,
        arrows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Edge, Group, Node, PortSpec};

    fn resource(id: &str, name: &str, type_: &str) -> Node {
        Node {
            id: id.to_string(),
            label: format!("{name}\n({type_})"),
            tooltip: None,
            kind: NodeKind::Resource {
                type_: type_.to_string(),
            },
            group: None,
        }
    }

    fn flow(from: &str, to: &str, protocol: &str, port: i64) -> Edge {
        Edge {
            from: from.to_string(),
            to: to.to_string(),
            protocol: protocol.to_string(),
            port: PortSpec::Single(port),
        }
    }

    fn scene(nodes: Vec<Node>, edges: Vec<Edge>) -> Scene {
        build(&Graph {
            nodes,
            edges,
            groups: vec![],
        })
    }

    fn pair() -> Vec<Node> {
        vec![resource("a", "a", "ec2"), resource("b", "b", "ec2")]
    }

    #[test]
    fn merges_parallel_flows() {
        let s = scene(
            pair(),
            vec![flow("a", "b", "tcp", 9300), flow("a", "b", "tcp", 9200)],
        );
        assert_eq!(s.arrows.len(), 1);
        assert_eq!(s.arrows[0].labels, ["tcp/9200", "tcp/9300"]);
        assert_eq!(
            s.arrows[0].label_size,
            Size {
                w: 6.0 * 8.0 + 4.0,
                h: 26.0
            }
        );
    }

    #[test]
    fn keeps_opposite_flows_apart() {
        let s = scene(
            pair(),
            vec![flow("a", "b", "tcp", 8080), flow("b", "a", "tcp", 8080)],
        );
        assert_eq!(s.arrows.len(), 2);
        assert_eq!((s.arrows[0].from, s.arrows[0].to), (0, 1));
        assert_eq!((s.arrows[1].from, s.arrows[1].to), (1, 0));
    }

    #[test]
    fn mixed_categories_fall_back_to_neutral() {
        let s = scene(
            pair(),
            vec![flow("a", "b", "tcp", 443), flow("a", "b", "tcp", 8080)],
        );
        assert_eq!(s.arrows[0].category, EdgeCategory::Neutral);
        assert!(s.arrows[0].emphasis.thick);
    }

    #[test]
    fn shared_category_is_kept() {
        let s = scene(
            pair(),
            vec![flow("a", "b", "tcp", 5432), flow("a", "b", "tcp", 9200)],
        );
        assert_eq!(s.arrows[0].category, EdgeCategory::Database);
    }

    #[test]
    fn permissive_emphasis_survives_merge() {
        let s = scene(
            pair(),
            vec![flow("a", "b", "all", 0), flow("a", "b", "tcp", 22)],
        );
        assert!(s.arrows[0].emphasis.dashed && s.arrows[0].emphasis.bold);
    }

    #[test]
    fn flow_to_an_undeclared_endpoint_keeps_its_arrow() {
        // A typo in `from` must stay visible, as it does in the DOT output.
        let s = scene(
            vec![resource("res:a", "a", "ec2")],
            vec![flow("res:ghost", "res:a", "tcp", 443)],
        );
        assert_eq!(s.cells.len(), 2);
        assert_eq!(s.cells[1].look, Look::Unresolved);
        assert_eq!(s.cells[1].label, "res:ghost");
        assert_eq!(s.cells[1].zone, None);
        assert_eq!(s.arrows.len(), 1);
        assert_eq!((s.arrows[0].from, s.arrows[0].to), (1, 0));
    }

    #[test]
    fn icon_for_known_type() {
        let s = scene(vec![resource("a", "web-1", "ec2")], vec![]);
        assert!(matches!(
            s.cells[0].look,
            Look::Icon(Icon { name: "ec2", .. })
        ));
        assert_eq!(s.cells[0].size, Size { w: 48.0, h: 48.0 });
        assert_eq!(s.cells[0].label, "web-1");
        assert_eq!(s.cells[0].label_below, Some(Size { w: 32.5, h: 14.0 }));
    }

    #[test]
    fn box_for_unknown_type() {
        let s = scene(vec![resource("a", "old", "mainframe")], vec![]);
        assert_eq!(s.cells[0].look, Look::Box(ResourceCategory::Other));
        assert!(s.cells[0].label.contains("(mainframe)"));
        assert_eq!(s.cells[0].label_below, None);
    }

    #[test]
    fn multiline_label_sizes_the_box() {
        let s = scene(
            vec![Node {
                id: "cidr:x".to_string(),
                label: "1.1.1.1/32\n2.2.2.2/32".to_string(),
                tooltip: None,
                kind: NodeKind::Cidr,
                group: None,
            }],
            vec![],
        );
        assert_eq!(s.cells[0].look, Look::Cidr);
        assert_eq!(
            s.cells[0].size,
            Size {
                w: 7.5 * 10.0 + 24.0,
                h: 22.0 + 14.0 * 2.0
            }
        );
    }

    #[test]
    fn ungrouped_node_has_no_zone() {
        let s = scene(vec![resource("a", "a", "ec2")], vec![]);
        assert_eq!(s.cells[0].zone, None);
    }

    #[test]
    fn grouped_node_points_at_its_zone() {
        let mut node = resource("a", "a", "ec2");
        node.group = Some("vpc".to_string());
        let s = build(&Graph {
            nodes: vec![node],
            edges: vec![],
            groups: vec![
                Group {
                    id: "ext".to_string(),
                    label: "External".to_string(),
                    kind: GroupKind::External,
                },
                Group {
                    id: "vpc".to_string(),
                    label: "VPC vpc-1".to_string(),
                    kind: GroupKind::Vpc,
                },
            ],
        });
        assert_eq!(s.cells[0].zone, Some(1));
        assert_eq!(
            s.zones[1].label_size,
            Size {
                w: 7.0 * 9.0 + 30.0,
                h: 16.0
            }
        );
    }
}
