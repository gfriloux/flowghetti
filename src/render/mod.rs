//! Stage 4 — render the domain graph.
//!
//! This module holds what every emitter shares: the semantic classification of
//! nodes and flows, and the colour palettes. Each emitter lives in its own
//! submodule and is the only place that knows its output syntax.

mod dot;
mod drawio;

pub use dot::to_dot;
pub use drawio::to_drawio;

use crate::model::{Graph, GroupKind, PortSpec};

/// The output format. Selected at the CLI; carries no clap dependency so
/// `render` stays independent of the interface layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// Graphviz DOT: `dot` does the layout.
    #[default]
    Dot,
    /// A draw.io file, already laid out.
    Drawio,
}

/// Render the graph in the requested format.
///
/// The legend only exists in DOT: the draw.io export ignores `legend`.
pub fn render(
    graph: &Graph,
    format: Format,
    rankdir: &str,
    theme: ThemeChoice,
    legend: bool,
    title: Option<&str>,
) -> crate::Result<String> {
    match format {
        Format::Dot => {
            // `rankdir` is emitted verbatim as a DOT attribute value: only the
            // four Graphviz orientations may reach it.
            if !matches!(rankdir, "LR" | "TB" | "RL" | "BT") {
                return Err(crate::Error::InvalidRankdir(rankdir.to_string()));
            }
            Ok(to_dot(graph, rankdir, theme, legend, title))
        }
        Format::Drawio => to_drawio(graph, rankdir, theme, title),
    }
}

/// Which named palette to render with. Selected at the CLI; carries no clap
/// dependency so `render` stays independent of the interface layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    #[default]
    Light,
    Dark,
}

/// The semantic category of an internal resource, derived from its (free-form)
/// AWS type. Purely about *what* a resource is — carries no colour. A [`Theme`]
/// turns a category into a concrete node style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ResourceCategory {
    LoadBalancer,
    Database,
    Serverless,
    Compute,
    Other,
}

/// Classify a free-form AWS type into a [`ResourceCategory`]. Theme-independent.
pub(super) fn classify(type_: &str) -> ResourceCategory {
    const LB: &[&str] = &["nlb", "alb", "elb", "clb", "gwlb", "lb", "loadbalancer"];
    const DB: &[&str] = &[
        "rds",
        "aurora",
        "db",
        "database",
        "dynamodb",
        "elasticache",
        "redis",
        "memcached",
        "postgres",
        "postgresql",
        "mysql",
        "mariadb",
    ];
    const SERVERLESS: &[&str] = &["lambda", "function"];
    const COMPUTE: &[&str] = &[
        "ec2",
        "instance",
        "vm",
        "ecs",
        "fargate",
        "eks",
        "container",
        "node",
    ];

    let t = type_.to_ascii_lowercase();
    if LB.contains(&t.as_str()) {
        ResourceCategory::LoadBalancer
    } else if DB.contains(&t.as_str()) {
        ResourceCategory::Database
    } else if SERVERLESS.contains(&t.as_str()) {
        ResourceCategory::Serverless
    } else if COMPUTE.contains(&t.as_str()) {
        ResourceCategory::Compute
    } else {
        ResourceCategory::Other
    }
}

/// The semantic category of a flow, derived from its protocol and port. Purely
/// about *what kind* of flow it is — carries no colour. A [`Theme`] turns a
/// category into a concrete edge style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EdgeCategory {
    /// Secure web (HTTPS).
    Secure,
    /// Administrative access (SSH, RDP).
    Admin,
    /// Database / cache ports.
    Database,
    /// A fully-permissive `all` rule — worth flagging loudly.
    Permissive,
    /// Anything else (plain HTTP, app ports, ranges, unknown).
    Neutral,
}

/// Classify a flow into an [`EdgeCategory`]. Theme-independent; unknown
/// protocol/port combinations degrade to [`EdgeCategory::Neutral`].
pub(super) fn classify_edge(protocol: &str, port: &PortSpec) -> EdgeCategory {
    if protocol == "all" {
        return EdgeCategory::Permissive;
    }
    match port {
        PortSpec::Single(443 | 8443) => EdgeCategory::Secure,
        PortSpec::Single(22 | 3389) => EdgeCategory::Admin,
        PortSpec::Single(5432 | 3306 | 1433 | 1521 | 6379 | 11211 | 27017 | 9200 | 5601) => {
            EdgeCategory::Database
        }
        _ => EdgeCategory::Neutral,
    }
}

/// The structural emphasis of a flow category. Theme-independent: a theme only
/// supplies the colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Emphasis {
    pub(super) bold: bool,
    pub(super) dashed: bool,
    pub(super) thick: bool,
}

/// The emphasis tied to a flow category: secure web is thick, a permissive
/// `all` rule is flagged loudly (bold, dashed, thick), the rest is plain.
pub(super) fn emphasis(category: &EdgeCategory) -> Emphasis {
    match category {
        EdgeCategory::Secure => Emphasis {
            thick: true,
            ..Emphasis::default()
        },
        EdgeCategory::Permissive => Emphasis {
            bold: true,
            dashed: true,
            thick: true,
        },
        EdgeCategory::Admin | EdgeCategory::Database | EdgeCategory::Neutral => Emphasis::default(),
    }
}

/// A fill + border pair for one node slot. `fill` may be a `a:b` gradient.
pub(super) struct Paint {
    pub(super) fill: &'static str,
    pub(super) border: &'static str,
}

/// The palette for a zone cluster: a flat `fill`, a `border` colour, and the
/// `font` colour of the cluster label.
pub(super) struct ZonePaint {
    pub(super) fill: &'static str,
    pub(super) border: &'static str,
    pub(super) font: &'static str,
}

/// A named palette: maps node categories to a [`Paint`]. Shapes, rounding and
/// the dashed marker are structural and live in the style methods, not here.
///
/// `bg` and `node_font` are emitted only when `Some` — that keeps the light
/// theme's output identical to flowghetti's pre-theme rendering (no `bgcolor`,
/// default black node text), while dark themes opt into a dark canvas and light
/// node text.
pub(super) struct Theme {
    pub(super) bg: Option<&'static str>,
    pub(super) node_font: Option<&'static str>,
    pub(super) lb: Paint,
    pub(super) db: Paint,
    pub(super) serverless: Paint,
    pub(super) compute: Paint,
    pub(super) resource_other: Paint,
    pub(super) cidr: Paint,
    pub(super) prefix_list: Paint,
    pub(super) unresolved: Paint,
    pub(super) zone_vpc: ZonePaint,
    pub(super) zone_external: ZonePaint,
    pub(super) zone_named: ZonePaint,
    pub(super) edge_secure: &'static str,
    pub(super) edge_admin: &'static str,
    pub(super) edge_database: &'static str,
    pub(super) edge_permissive: &'static str,
    pub(super) edge_neutral: &'static str,
}

impl Theme {
    /// The default light palette: soft vertical gradients with a saturated
    /// border per category, on the default (white) canvas with black text.
    pub(super) fn light() -> Self {
        Theme {
            bg: None,
            node_font: None,
            lb: Paint {
                fill: "#e2f7e2:#bfeec0",
                border: "#2e9e4f",
            },
            db: Paint {
                fill: "#fff0d6:#ffd699",
                border: "#d98a1f",
            },
            serverless: Paint {
                fill: "#f6e6ff:#e9ccff",
                border: "#9b51e0",
            },
            compute: Paint {
                fill: "#eaf3ff:#cfe8ff",
                border: "#3b7dd8",
            },
            resource_other: Paint {
                fill: "#f5f5f5:#e0e0e0",
                border: "#9aa0a6",
            },
            cidr: Paint {
                fill: "#f7f7f7",
                border: "#9aa0a6",
            },
            prefix_list: Paint {
                fill: "#eee9fb",
                border: "#8a6dd6",
            },
            unresolved: Paint {
                fill: "#fff3cd",
                border: "#d9a300",
            },
            zone_vpc: ZonePaint {
                fill: "#eef4ff",
                border: "#3b7dd8",
                font: "#2e6fd8",
            },
            zone_external: ZonePaint {
                fill: "#f0f0f0",
                border: "#9aa0a6",
                font: "#5f6b7a",
            },
            // Named zones share one teal palette, distinct from VPC (blue) and
            // External (grey).
            zone_named: ZonePaint {
                fill: "#e6f5f3",
                border: "#2aa39a",
                font: "#1f857d",
            },
            edge_secure: "#2e6fd8",
            edge_admin: "#d98a1f",
            edge_database: "#2e9e4f",
            edge_permissive: "#d64545",
            edge_neutral: "#5f6b7a",
        }
    }

    /// A dark palette: deep flat fills with luminous borders on a dark canvas,
    /// light node text, and brighter edge colours that read on a dark
    /// background. Same shapes, rounding and emphasis as [`Theme::light`].
    pub(super) fn dark() -> Self {
        Theme {
            bg: Some("#1e1f24"),
            node_font: Some("#f0f0f0"),
            lb: Paint {
                fill: "#1f3d2a",
                border: "#4ec97a",
            },
            db: Paint {
                fill: "#4a3413",
                border: "#e0a23f",
            },
            serverless: Paint {
                fill: "#33214a",
                border: "#b888f0",
            },
            compute: Paint {
                fill: "#1d3147",
                border: "#5ba2e8",
            },
            resource_other: Paint {
                fill: "#2a2b30",
                border: "#8a8f98",
            },
            cidr: Paint {
                fill: "#2a2b30",
                border: "#8a8f98",
            },
            prefix_list: Paint {
                fill: "#2c2740",
                border: "#a98fe0",
            },
            unresolved: Paint {
                fill: "#3a3416",
                border: "#e0c14a",
            },
            zone_vpc: ZonePaint {
                fill: "#1d2a3d",
                border: "#5ba2e8",
                font: "#a9c8ef",
            },
            zone_external: ZonePaint {
                fill: "#26272c",
                border: "#8a8f98",
                font: "#c9ced6",
            },
            zone_named: ZonePaint {
                fill: "#15302c",
                border: "#3fb3a8",
                font: "#86d3ca",
            },
            edge_secure: "#5ba2e8",
            edge_admin: "#e0a23f",
            edge_database: "#4ec97a",
            edge_permissive: "#e86060",
            edge_neutral: "#9aa4b2",
        }
    }

    /// This theme's palette for a zone cluster, keyed by the group's kind.
    pub(super) fn group_style(&self, kind: &GroupKind) -> &ZonePaint {
        match kind {
            GroupKind::Vpc => &self.zone_vpc,
            GroupKind::External => &self.zone_external,
            GroupKind::Named => &self.zone_named,
        }
    }

    /// This theme's colour for a flow category.
    pub(super) fn edge_color(&self, category: &EdgeCategory) -> &'static str {
        match category {
            EdgeCategory::Secure => self.edge_secure,
            EdgeCategory::Admin => self.edge_admin,
            EdgeCategory::Database => self.edge_database,
            EdgeCategory::Permissive => self.edge_permissive,
            EdgeCategory::Neutral => self.edge_neutral,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Node, NodeKind};

    #[test]
    fn drawio_export_ignores_the_legend() {
        let graph = Graph {
            nodes: vec![Node {
                id: "cidr:10.0.0.0/8".to_string(),
                label: "10.0.0.0/8".to_string(),
                tooltip: None,
                kind: NodeKind::Cidr,
                group: None,
            }],
            edges: vec![],
            groups: vec![],
        };
        let run = |legend| {
            render(
                &graph,
                Format::Drawio,
                "LR",
                ThemeChoice::Light,
                legend,
                None,
            )
            .unwrap()
        };
        assert_eq!(run(true), run(false));
        assert!(!run(true).contains("legend"));
    }
}
