//! The Graphviz DOT emitter.
//!
//! The only module that knows DOT syntax. Output is deterministic so it can be
//! compared against golden files.

use super::{
    EdgeCategory, Emphasis, ResourceCategory, Theme, ThemeChoice, classify, classify_edge, emphasis,
};
use crate::model::{Edge, Graph, Group, Node, NodeKind};

pub fn to_dot(
    graph: &Graph,
    rankdir: &str,
    choice: ThemeChoice,
    legend: bool,
    title: Option<&str>,
) -> String {
    let theme = match choice {
        ThemeChoice::Light => Theme::light(),
        ThemeChoice::Dark => Theme::dark(),
    };

    let mut out = String::new();
    out.push_str("digraph flows {\n");
    out.push_str(&format!("  rankdir={rankdir};\n"));
    if let Some(bg) = theme.bg {
        out.push_str(&format!("  bgcolor={};\n", quote(bg)));
    }
    if let Some(title) = title {
        out.push_str(&format!("  label={};\n", quote(title)));
        out.push_str("  labelloc=t;\n");
        out.push_str("  fontname=\"sans-serif\";\n");
        out.push_str("  fontsize=16;\n");
        if let Some(font) = theme.node_font {
            out.push_str(&format!("  fontcolor={};\n", quote(font)));
        }
    }

    let mut node_defaults =
        String::from("fontname=\"sans-serif\", penwidth=1.6, gradientangle=270");
    if let Some(font) = theme.node_font {
        node_defaults.push_str(&format!(", fontcolor={}", quote(font)));
    }
    out.push_str(&format!("  node [{node_defaults}];\n"));
    out.push_str("  edge [fontname=\"sans-serif\", penwidth=1.4];\n");

    for group in &graph.groups {
        out.push_str(&render_group(group, graph, &theme));
    }
    for node in &graph.nodes {
        if node.group.is_none() {
            out.push_str(&render_node(node, &theme));
        }
    }
    for edge in &graph.edges {
        out.push_str(&render_edge(edge, &theme));
    }
    if legend {
        out.push_str(&render_legend(&theme));
    }

    out.push_str("}\n");
    out
}

fn render_node(node: &Node, theme: &Theme) -> String {
    node_line(node, theme, "  ")
}

/// A single node declaration line, at the given indent. Shared by top-level
/// nodes (`render_node`) and nodes nested inside a group cluster.
fn node_line(node: &Node, theme: &Theme, indent: &str) -> String {
    let style = theme.style(&node.kind);
    let attrs = node_attrs(&node.label, &style, node.tooltip.as_deref());
    format!("{indent}{} [{attrs}];\n", quote(&node.id))
}

/// Render a zone as a `subgraph cluster_*`, wrapping its member nodes. Styled
/// from the active theme's palette for the group's kind. Member nodes are taken
/// from `graph.nodes` (already sorted) filtered by membership.
fn render_group(group: &Group, graph: &Graph, theme: &Theme) -> String {
    let zone = theme.group_style(&group.kind);
    let mut out = format!(
        "  subgraph {} {{\n",
        quote(&format!("cluster_{}", group.id))
    );
    out.push_str(&format!("    label={};\n", quote(&group.label)));
    out.push_str("    labelloc=t;\n");
    out.push_str("    fontsize=12;\n");
    out.push_str("    style=\"rounded,filled\";\n");
    out.push_str(&format!("    fillcolor={};\n", quote(zone.fill)));
    out.push_str(&format!("    color={};\n", quote(zone.border)));
    out.push_str(&format!("    fontcolor={};\n", quote(zone.font)));
    for node in &graph.nodes {
        if node.group.as_deref() == Some(group.id.as_str()) {
            out.push_str(&node_line(node, theme, "    "));
        }
    }
    out.push_str("  }\n");
    out
}

/// Build the bracketed attribute list for a node from its label, style and an
/// optional tooltip. Shared by [`render_node`] and the legend.
fn node_attrs(label: &str, style: &NodeStyle, tooltip: Option<&str>) -> String {
    let mut style_words = vec!["filled"];
    if style.rounded {
        style_words.push("rounded");
    }
    if style.dashed {
        style_words.push("dashed");
    }
    let mut attrs = format!(
        "label={}, shape={}, style=\"{}\", fillcolor={}, color={}",
        quote(label),
        style.shape,
        style_words.join(","),
        quote(style.fill),
        quote(style.border),
    );
    if let Some(tooltip) = tooltip {
        attrs.push_str(&format!(", tooltip={}", quote(tooltip)));
    }
    attrs
}

fn render_edge(edge: &Edge, theme: &Theme) -> String {
    let style = theme.edge_style(classify_edge(&edge.protocol, &edge.port));
    let mut attrs = format!(
        "label={}, color={}, fontcolor={}",
        quote(&edge.label()),
        quote(style.color),
        quote(style.color),
    );
    let mut style_words = Vec::new();
    if style.bold {
        style_words.push("bold");
    }
    if style.dashed {
        style_words.push("dashed");
    }
    if !style_words.is_empty() {
        attrs.push_str(&format!(", style=\"{}\"", style_words.join(",")));
    }
    if style.thick {
        attrs.push_str(", penwidth=2.2");
    }
    format!(
        "  {} -> {} [{attrs}];\n",
        quote(&edge.from),
        quote(&edge.to),
    )
}

/// Render a legend cluster documenting the node categories, styled in the active
/// theme's palette. One representative node per category, kept on a row by an
/// invisible chain. Opt-in (`--legend`).
fn render_legend(theme: &Theme) -> String {
    let entries: [(&str, &str, NodeKind); 7] = [
        ("lg_compute", "compute (ec2/ecs…)", resource("ec2")),
        ("lg_lb", "load balancer", resource("nlb")),
        ("lg_db", "database", resource("rds")),
        ("lg_serverless", "serverless (lambda)", resource("lambda")),
        ("lg_cidr", "CIDR / endpoint", NodeKind::Cidr),
        ("lg_prefixlist", "prefix list", NodeKind::PrefixList),
        ("lg_unresolved", "unresolved ref", NodeKind::Unresolved),
    ];

    let mut out = String::new();
    out.push_str("  subgraph cluster_legend {\n");
    out.push_str("    label=\"Legend\";\n");
    out.push_str("    labelloc=t;\n");
    out.push_str("    fontsize=12;\n");
    out.push_str("    style=\"rounded\";\n");
    out.push_str("    color=\"#999999\";\n");
    if let Some(font) = theme.node_font {
        out.push_str(&format!("    fontcolor={};\n", quote(font)));
    }
    out.push_str("    node [fontsize=10];\n");

    for (id, label, kind) in &entries {
        let attrs = node_attrs(label, &theme.style(kind), None);
        out.push_str(&format!("    {} [{attrs}];\n", quote(id)));
    }

    let chain = entries
        .iter()
        .map(|(id, _, _)| quote(id))
        .collect::<Vec<_>>()
        .join(" -> ");
    out.push_str(&format!("    {chain} [style=invis];\n"));
    out.push_str("  }\n");
    out
}

/// Helper: a `NodeKind::Resource` of the given type, for legend entries.
fn resource(type_: &str) -> NodeKind {
    NodeKind::Resource {
        type_: type_.to_string(),
    }
}

/// The visual style applied to a node.
///
/// `shape`, `rounded` and `dashed` are **structural** — they encode the node's
/// category and never change between themes. `fill` and `border` are the
/// **palette**, supplied by the active [`Theme`] (`fill` may be a `a:b` gradient).
struct NodeStyle {
    shape: &'static str,
    fill: &'static str,
    border: &'static str,
    dashed: bool,
    rounded: bool,
}

/// The visual style applied to an edge. `color` is the palette (theme-supplied);
/// `bold`, `dashed` and `thick` are structural emphasis tied to the category.
struct EdgeStyle {
    color: &'static str,
    bold: bool,
    dashed: bool,
    thick: bool,
}

impl Theme {
    /// The full style for a node: its structural shape/rounding/dashing plus
    /// this theme's fill and border.
    fn style(&self, kind: &NodeKind) -> NodeStyle {
        match kind {
            NodeKind::Resource { type_ } => self.resource_style(classify(type_)),
            NodeKind::Cidr => NodeStyle {
                shape: "note",
                fill: self.cidr.fill,
                border: self.cidr.border,
                dashed: false,
                rounded: false,
            },
            NodeKind::PrefixList => NodeStyle {
                shape: "note",
                fill: self.prefix_list.fill,
                border: self.prefix_list.border,
                dashed: false,
                rounded: false,
            },
            NodeKind::Unresolved => NodeStyle {
                shape: "note",
                fill: self.unresolved.fill,
                border: self.unresolved.border,
                dashed: true,
                rounded: false,
            },
        }
    }

    fn resource_style(&self, category: ResourceCategory) -> NodeStyle {
        match category {
            ResourceCategory::LoadBalancer => NodeStyle {
                shape: "ellipse",
                fill: self.lb.fill,
                border: self.lb.border,
                dashed: false,
                rounded: false,
            },
            ResourceCategory::Database => NodeStyle {
                shape: "cylinder",
                fill: self.db.fill,
                border: self.db.border,
                dashed: false,
                rounded: false,
            },
            ResourceCategory::Serverless => NodeStyle {
                shape: "component",
                fill: self.serverless.fill,
                border: self.serverless.border,
                dashed: false,
                rounded: false,
            },
            // Box-shaped resources get rounded corners.
            ResourceCategory::Compute => NodeStyle {
                shape: "box",
                fill: self.compute.fill,
                border: self.compute.border,
                dashed: false,
                rounded: true,
            },
            ResourceCategory::Other => NodeStyle {
                shape: "box",
                fill: self.resource_other.fill,
                border: self.resource_other.border,
                dashed: false,
                rounded: true,
            },
        }
    }
    /// The full style for an edge: this theme's colour plus the category's
    /// structural emphasis.
    fn edge_style(&self, category: EdgeCategory) -> EdgeStyle {
        let Emphasis {
            bold,
            dashed,
            thick,
        } = emphasis(&category);
        EdgeStyle {
            color: self.edge_color(&category),
            bold,
            dashed,
            thick,
        }
    }
}

/// Quote and escape a string as a DOT identifier/label.
fn quote(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GroupKind, PortSpec};

    #[test]
    fn quote_escapes_specials() {
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote("a\nb"), "\"a\\nb\"");
        assert_eq!(quote("a\\b"), "\"a\\\\b\"");
    }

    #[test]
    fn renders_rankdir_shapes_and_tooltip() {
        let graph = Graph {
            nodes: vec![
                Node {
                    id: "res:app".to_string(),
                    label: "app\n(ec2)".to_string(),
                    tooltip: None,
                    kind: NodeKind::Resource {
                        type_: "ec2".to_string(),
                    },
                    group: None,
                },
                Node {
                    id: "cidr:x".to_string(),
                    label: "203.0.113.0/24".to_string(),
                    tooltip: Some("local.office".to_string()),
                    kind: NodeKind::Cidr,
                    group: None,
                },
            ],
            edges: vec![Edge {
                from: "cidr:x".to_string(),
                to: "res:app".to_string(),
                protocol: "tcp".to_string(),
                port: PortSpec::Single(443),
            }],
            groups: Vec::new(),
        };

        let dot = to_dot(&graph, "TB", ThemeChoice::Light, false, None);

        assert!(dot.contains("rankdir=TB;"));
        // no legend or title unless requested
        assert!(!dot.contains("cluster_legend"));
        assert!(!dot.contains("labelloc=t"));
        // light theme adds no canvas / node-font overrides
        assert!(!dot.contains("bgcolor"));
        assert!(
            !dot.contains(
                "node [fontname=\"sans-serif\", penwidth=1.6, gradientangle=270, fontcolor"
            )
        );
        assert!(dot.contains("shape=box")); // ec2 resource
        assert!(dot.contains("shape=note")); // cidr endpoint
        assert!(dot.contains("tooltip=\"local.office\""));
        // tcp/443 is classified as a secure flow: coloured + thickened.
        assert!(dot.contains(
            "\"cidr:x\" -> \"res:app\" [label=\"tcp/443\", color=\"#2e6fd8\", fontcolor=\"#2e6fd8\", penwidth=2.2];"
        ));
    }

    fn node(kind: NodeKind) -> String {
        render_node(
            &Node {
                id: "n".to_string(),
                label: "n".to_string(),
                tooltip: None,
                kind,
                group: None,
            },
            &Theme::light(),
        )
    }

    fn edge(protocol: &str, port: PortSpec) -> String {
        render_edge(
            &Edge {
                from: "a".to_string(),
                to: "b".to_string(),
                protocol: protocol.to_string(),
                port,
            },
            &Theme::light(),
        )
    }

    #[test]
    fn colours_edges_by_protocol_and_port() {
        // secure web: blue + thick
        let secure = edge("tcp", PortSpec::Single(443));
        assert!(secure.contains("color=\"#2e6fd8\""));
        assert!(secure.contains("penwidth=2.2"));
        // database port: green
        assert!(edge("tcp", PortSpec::Single(5432)).contains("color=\"#2e9e4f\""));
        // admin: orange
        assert!(edge("tcp", PortSpec::Single(22)).contains("color=\"#d98a1f\""));
        // permissive `all`: red, bold + dashed
        let permissive = edge("all", PortSpec::Single(0));
        assert!(permissive.contains("color=\"#d64545\""));
        assert!(permissive.contains("style=\"bold,dashed\""));
        // unknown port degrades to the neutral colour, no emphasis
        let neutral = edge("tcp", PortSpec::Single(8080));
        assert!(neutral.contains("color=\"#5f6b7a\""));
        assert!(!neutral.contains("penwidth"));
        assert!(!neutral.contains("style="));
    }

    #[test]
    fn external_group_renders_as_a_cluster_wrapping_its_members() {
        let graph = Graph {
            nodes: vec![
                Node {
                    id: "cidr:x".to_string(),
                    label: "203.0.113.0/24".to_string(),
                    tooltip: None,
                    kind: NodeKind::Cidr,
                    group: Some("external".to_string()),
                },
                Node {
                    id: "res:app".to_string(),
                    label: "app".to_string(),
                    tooltip: None,
                    kind: NodeKind::Resource {
                        type_: "ec2".to_string(),
                    },
                    group: None,
                },
            ],
            edges: Vec::new(),
            groups: vec![Group {
                id: "external".to_string(),
                label: "External".to_string(),
                kind: GroupKind::External,
            }],
        };

        let dot = to_dot(&graph, "LR", ThemeChoice::Light, false, None);

        // the cluster is emitted, themed, and labelled
        assert!(dot.contains("subgraph \"cluster_external\" {"));
        assert!(dot.contains("label=\"External\";"));
        assert!(dot.contains("style=\"rounded,filled\";"));
        assert!(dot.contains("fillcolor=\"#f0f0f0\";"));
        // the member node is nested (4-space indent), the ungrouped one is not
        assert!(dot.contains("    \"cidr:x\" ["));
        assert!(dot.contains("  \"res:app\" ["));
        assert!(!dot.contains("    \"res:app\" ["));
    }

    #[test]
    fn dark_theme_sets_canvas_and_dark_palette() {
        let graph = Graph {
            nodes: vec![Node {
                id: "res:db".to_string(),
                label: "db".to_string(),
                tooltip: None,
                kind: NodeKind::Resource {
                    type_: "rds".to_string(),
                },
                group: None,
            }],
            edges: vec![Edge {
                from: "res:db".to_string(),
                to: "res:db".to_string(),
                protocol: "tcp".to_string(),
                port: PortSpec::Single(443),
            }],
            groups: Vec::new(),
        };

        let dot = to_dot(&graph, "LR", ThemeChoice::Dark, false, None);

        // dark canvas + light node text
        assert!(dot.contains("bgcolor=\"#1e1f24\""));
        assert!(dot.contains("fontcolor=\"#f0f0f0\""));
        // dark node fill (rds) and dark edge colour (secure)
        assert!(dot.contains("fillcolor=\"#4a3413\""));
        assert!(dot.contains("color=\"#5ba2e8\""));
    }

    #[test]
    fn legend_is_opt_in_and_themed() {
        let graph = Graph {
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
        };

        // off by default
        assert!(!to_dot(&graph, "LR", ThemeChoice::Light, false, None).contains("cluster_legend"));

        // on request: a legend cluster with one entry per category
        let light = to_dot(&graph, "LR", ThemeChoice::Light, true, None);
        assert!(light.contains("subgraph cluster_legend"));
        assert!(light.contains("\"lg_compute\""));
        assert!(light.contains("\"lg_unresolved\""));
        assert!(light.contains("[style=invis]"));
        // legend swatches use the active theme's palette (dark fill here)
        let dark = to_dot(&graph, "LR", ThemeChoice::Dark, true, None);
        assert!(dark.contains("\"lg_db\" [label=\"database\", shape=cylinder"));
        assert!(dark.contains("fillcolor=\"#4a3413\""));
    }

    #[test]
    fn title_is_opt_in_and_themed() {
        let graph = Graph {
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
        };

        // off by default: no graph-level label
        assert!(!to_dot(&graph, "LR", ThemeChoice::Light, false, None).contains("labelloc=t"));

        // on request: a top-anchored graph title
        let titled = to_dot(&graph, "LR", ThemeChoice::Light, false, Some("staging"));
        assert!(titled.contains("label=\"staging\";"));
        assert!(titled.contains("labelloc=t;"));

        // dark gives the title a light font colour
        let dark = to_dot(&graph, "LR", ThemeChoice::Dark, false, Some("staging"));
        assert!(dark.contains("fontcolor=\"#f0f0f0\""));
    }

    #[test]
    fn styles_resources_by_category() {
        let compute = node(NodeKind::Resource {
            type_: "ec2".into(),
        });
        assert!(compute.contains("shape=box"));
        // compute boxes are rounded and get a coloured border + gradient fill
        assert!(compute.contains("style=\"filled,rounded\""));
        assert!(compute.contains("color=\"#3b7dd8\""));
        assert!(compute.contains("fillcolor=\"#eaf3ff:#cfe8ff\""));
        assert!(
            node(NodeKind::Resource {
                type_: "nlb".into()
            })
            .contains("shape=ellipse")
        );
        assert!(
            node(NodeKind::Resource {
                type_: "rds".into()
            })
            .contains("shape=cylinder")
        );
        assert!(
            node(NodeKind::Resource {
                type_: "lambda".into()
            })
            .contains("shape=component")
        );
        // unknown type falls back to a neutral grey box
        let unknown = node(NodeKind::Resource {
            type_: "weird".into(),
        });
        assert!(unknown.contains("shape=box"));
        assert!(unknown.contains("fillcolor=\"#f5f5f5:#e0e0e0\""));
    }

    #[test]
    fn flags_unresolved_endpoint_as_dashed() {
        assert!(node(NodeKind::Unresolved).contains("style=\"filled,dashed\""));
        assert!(node(NodeKind::Cidr).contains("style=\"filled\""));
        assert!(node(NodeKind::PrefixList).contains("fillcolor=\"#eee9fb\""));
    }
}
