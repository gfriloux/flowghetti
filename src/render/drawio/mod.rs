//! The draw.io emitter.
//!
//! Three steps, one submodule each: the domain graph becomes a *scene*
//! (appearance, sizes, merged flows), the scene is placed, and the placed scene
//! is written as draw.io XML.

mod layout;
mod scene;
mod xml;

use super::{Theme, ThemeChoice};
use crate::model::Graph;
use layout::Direction;

/// Render the graph as a draw.io file: positioned boxes, routed arrows.
pub fn to_drawio(
    graph: &Graph,
    rankdir: &str,
    choice: ThemeChoice,
    title: Option<&str>,
) -> crate::Result<String> {
    let theme = match choice {
        ThemeChoice::Light => Theme::light(),
        ThemeChoice::Dark => Theme::dark(),
    };
    let scene = scene::build(graph);
    let placement = layout::place(&scene, direction(rankdir)).map_err(crate::Error::Layout)?;
    Ok(xml::write(&scene, &placement, &theme, title))
}

/// Map Graphviz's `rankdir` onto a flow direction. An unknown value falls back
/// to left-to-right rather than failing.
fn direction(rankdir: &str) -> Direction {
    match rankdir.to_ascii_uppercase().as_str() {
        "TB" => Direction::Down,
        "RL" => Direction::Left,
        "BT" => Direction::Up,
        _ => Direction::Right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Edge, Group, GroupKind, Node, NodeKind, PortSpec};

    fn node(id: &str, label: &str, kind: NodeKind, group: Option<&str>) -> Node {
        Node {
            id: id.to_string(),
            label: label.to_string(),
            tooltip: None,
            kind,
            group: group.map(str::to_string),
        }
    }

    fn ec2(id: &str, name: &str, group: Option<&str>) -> Node {
        let kind = NodeKind::Resource {
            type_: "ec2".to_string(),
        };
        node(id, &format!("{name}\n(ec2)"), kind, group)
    }

    fn flow(from: &str, to: &str, port: i64) -> Edge {
        Edge {
            from: from.to_string(),
            to: to.to_string(),
            protocol: "tcp".to_string(),
            port: PortSpec::Single(port),
        }
    }

    fn emit(nodes: Vec<Node>, edges: Vec<Edge>, groups: Vec<Group>) -> String {
        let graph = Graph {
            nodes,
            edges,
            groups,
        };
        to_drawio(&graph, "LR", ThemeChoice::Light, None).unwrap()
    }

    #[test]
    fn empty_graph_is_a_valid_file() {
        let out = emit(vec![], vec![], vec![]);
        assert!(out.starts_with("<mxfile>"));
        assert!(out.ends_with("</mxfile>\n"));
        assert!(out.contains(r#"<mxCell id="0"/><mxCell id="1" parent="0"/>"#));
    }

    #[test]
    fn escapes_markup_in_labels() {
        let out = emit(
            vec![node("x", r#"a & <b> "c""#, NodeKind::Cidr, None)],
            vec![],
            vec![],
        );
        assert!(out.contains(r#"a &amp; &lt;b&gt; &quot;c&quot;"#));
        assert!(!out.contains("<b>"));
    }

    #[test]
    fn multiline_label_keeps_its_line_break() {
        let out = emit(
            vec![node("x", "1.1.1.1/32\n2.2.2.2/32", NodeKind::Cidr, None)],
            vec![],
            vec![],
        );
        assert!(out.contains(r#"value="1.1.1.1/32&#10;2.2.2.2/32""#));
    }

    #[test]
    fn model_ids_do_not_leak() {
        let out = emit(
            vec![node("cidr:0.0.0.0/0", "0.0.0.0/0", NodeKind::Cidr, None)],
            vec![],
            vec![],
        );
        assert!(!out.contains("cidr:"));
        assert!(out.contains(r#"id="n0""#));
    }

    #[test]
    fn a_zone_member_is_its_child() {
        let out = emit(
            vec![ec2("a", "web", Some("vpc"))],
            vec![],
            vec![Group {
                id: "vpc".to_string(),
                label: "VPC vpc-1".to_string(),
                kind: GroupKind::Vpc,
            }],
        );
        assert!(out.contains(r#"id="z0" value="VPC vpc-1""#));
        assert!(out.contains(r#"vertex="1" parent="z0""#));
        assert!(out.contains("mxgraph.aws4.group_vpc2"));
        assert!(out.contains("resIcon=mxgraph.aws4.ec2"));
    }

    #[test]
    fn parallel_flows_draw_one_arrow_with_both_labels() {
        let out = emit(
            vec![ec2("a", "a", None), ec2("b", "b", None)],
            vec![flow("a", "b", 9300), flow("a", "b", 9200)],
            vec![],
        );
        assert_eq!(out.matches(r#"edge="1""#).count(), 1);
        assert!(out.contains(r#"source="n0" target="n1""#));
        assert!(out.contains(r#"value="tcp/9200&#10;tcp/9300""#));
    }

    #[test]
    fn tooltip_is_carried() {
        let mut cidr = node("x", "10.0.0.0/8", NodeKind::Cidr, None);
        cidr.tooltip = Some("local.office_cidr".to_string());
        let out = emit(vec![cidr], vec![], vec![]);
        assert!(out.contains(r#"tooltip="local.office_cidr""#));
    }

    fn chain(rankdir: &str) -> String {
        let graph = Graph {
            nodes: vec![ec2("a", "a", None), ec2("b", "b", None)],
            edges: vec![flow("a", "b", 443)],
            groups: vec![],
        };
        to_drawio(&graph, rankdir, ThemeChoice::Light, None).unwrap()
    }

    #[test]
    fn rankdir_changes_the_flow_direction() {
        assert_ne!(chain("TB"), chain("LR"));
        assert_ne!(chain("RL"), chain("LR"));
        assert_ne!(chain("BT"), chain("TB"));
    }

    #[test]
    fn rankdir_is_case_insensitive() {
        assert_eq!(chain("tb"), chain("TB"));
    }

    #[test]
    fn unknown_rankdir_falls_back_to_left_to_right() {
        assert_eq!(chain("ZZ"), chain("LR"));
    }

    fn titled(title: Option<&str>, theme: ThemeChoice) -> String {
        let graph = Graph {
            nodes: vec![ec2("a", "a", None), ec2("b", "b", None)],
            edges: vec![flow("a", "b", 443)],
            groups: vec![],
        };
        to_drawio(&graph, "LR", theme, title).unwrap()
    }

    #[test]
    fn title_is_opt_in_and_escaped() {
        assert!(!titled(None, ThemeChoice::Light).contains(r#"id="title""#));
        let out = titled(Some("staging & prod"), ThemeChoice::Light);
        assert!(out.contains(r#"id="title" value="staging &amp; prod""#));
    }

    #[test]
    fn dark_theme_sets_the_canvas_and_keeps_aws_colours() {
        let light = titled(Some("t"), ThemeChoice::Light);
        let dark = titled(Some("t"), ThemeChoice::Dark);
        assert!(!light.contains("background="));
        assert!(dark.contains(r##"background="#1e1f24""##));
        // Icons keep the AWS brand colour; their text turns light.
        assert!(dark.contains("fillColor=#ED7100"));
        assert!(dark.contains("fontColor=#f0f0f0"));
    }

    #[test]
    fn output_is_deterministic() {
        let graph = || {
            emit(
                vec![ec2("a", "a", None), ec2("b", "b", None)],
                vec![flow("a", "b", 443)],
                vec![],
            )
        };
        assert_eq!(graph(), graph());
    }
}
