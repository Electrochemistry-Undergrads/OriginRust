//! The violin options of `argos plot` (`--violin-*`) and of MCP's style: Origin's Plot Details Distribution tab
//! for violins (graphing spec 14.22).

use anyhow::{Result, anyhow, bail};

use argos_core::graph_style::RidgeBandwidth;
use argos_core::violin_style::{MAX_EXTEND_PCT, MAX_SCALE_PCT, ViolinScale, level_count, split_levels};
use argos_core::{ColumnId, Project, WindowId};

use crate::plot::Style;

fn has_settings(s: &Style) -> bool {
    s.violin_bandwidth.is_some()
        || s.violin_extend.is_some()
        || s.violin_scale.is_some()
        || s.violin_scale_max.is_some()
        || s.violin_split.is_some()
        || s.violin_scale_within.is_some()
}

/// The kernel bandwidth rule: scott, silverman, sd:K or a number above zero.
fn bandwidth(text: &str) -> Result<RidgeBandwidth> {
    let usage = || anyhow!("--violin-bandwidth must be scott, silverman, sd:K or a number above zero (got {text:?})");
    let positive = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).ok_or_else(usage);
    let lower = text.trim().to_ascii_lowercase();
    Ok(match lower.as_str() {
        "scott" => RidgeBandwidth::Scott,
        "silverman" => RidgeBandwidth::Silverman,
        t => match t.strip_prefix("sd:") {
            Some(k) => RidgeBandwidth::KSd(positive(k)?),
            None => RidgeBandwidth::Custom(positive(t)?),
        },
    })
}

fn scale(text: &str) -> Result<ViolinScale> {
    let wanted = text.trim().to_ascii_lowercase();
    ViolinScale::ALL
        .into_iter()
        .find(|s| s.label().to_ascii_lowercase() == wanted)
        .ok_or_else(|| anyhow!("--violin-scale must be count, width or area (got {text:?})"))
}

/// Applies the `--violin-*` options to every violin plot of graph `graph`. The violins of a graph share
/// these settings, as in the Distribution tab.
pub(crate) fn restyle(project: &mut Project, graph: WindowId, s: &Style) -> Result<()> {
    if !has_settings(s) {
        return Ok(());
    }
    let Some(g) = project.graph(graph) else { return Ok(()) };
    // Each violin: its layer, plot, Y column, whether it is a half violin, and the split column it already has
    // (Split Violin sets one from its template).
    let violins: Vec<(usize, usize, ColumnId, bool, Option<ColumnId>)> = g
        .layers
        .iter()
        .enumerate()
        .flat_map(|(l, layer)| {
            layer
                .plots
                .iter()
                .enumerate()
                .filter(|(_, p)| p.kind.is_violin())
                .map(move |(p, plot)| (l, p, plot.y, plot.kind.is_half_violin(), plot.decor.violin.split_by))
        })
        .collect();
    if violins.is_empty() {
        bail!("the --violin options need a graph with a violin plot");
    }
    if let Some(e) = s.violin_extend
        && !(e.is_finite() && (0.0..=MAX_EXTEND_PCT).contains(&e))
    {
        bail!("--violin-extend must be between 0 and {MAX_EXTEND_PCT} (got {e})");
    }
    if let Some(m) = s.violin_scale_max
        && !(m.is_finite() && (1.0..=MAX_SCALE_PCT).contains(&m))
    {
        bail!("--violin-scale-max must be between 1 and {MAX_SCALE_PCT} (got {m})");
    }
    let rule = s.violin_bandwidth.as_deref().map(bandwidth).transpose()?;
    let scale = s.violin_scale.as_deref().map(scale).transpose()?;
    // The split column is named in the sheet of each violin's Y column; it must hold exactly two levels.
    let mut splits = Vec::with_capacity(violins.len());
    for &(_, _, y, half, _) in &violins {
        if half && (s.violin_split.is_some() || s.violin_scale_within.is_some()) {
            bail!("--violin-split and --violin-scale-within need a two-sided violin; a half violin has one side");
        }
        let split = match &s.violin_split {
            None => None,
            Some(name) => {
                let (_, sheet, _) = project.locate(y).ok_or_else(|| anyhow!("--violin-split: no such column"))?;
                let col = sheet.column_by_name(name.trim()).ok_or_else(|| {
                    anyhow!("--violin-split: column '{name}' was not found in sheet '{}'", sheet.name)
                })?;
                if split_levels(col).is_none() {
                    let n = level_count(col);
                    let held = if n == 3 { "three or more levels".to_string() } else { format!("{n} level(s)") };
                    bail!("--violin-split: column '{name}' holds {held}; Inner Split needs exactly two");
                }
                Some(col.id)
            }
        };
        splits.push(split);
    }
    // Scale within plot scales the two halves of each violin, so each one needs a split column: the one given now,
    // else the one its template set.
    if s.violin_scale_within == Some(true) {
        for (&(_, _, _, _, existing), split) in violins.iter().zip(&splits) {
            let effective = if s.violin_split.is_some() { *split } else { existing };
            if effective.is_none() {
                bail!("--violin-scale-within needs a split violin: give --violin-split or use -t split-violin");
            }
        }
    }
    let g = project.graph_mut(graph).expect("it is there");
    for ((l, p, _, _, _), split) in violins.into_iter().zip(splits) {
        let plot = &mut g.layers[l].plots[p];
        let v = &mut plot.decor.violin;
        if let Some(rule) = rule {
            v.bandwidth = rule;
        }
        if let Some(e) = s.violin_extend {
            v.extend_pct = e;
        }
        if let Some(m) = scale {
            v.scale = m;
        }
        if let Some(m) = s.violin_scale_max {
            v.scale_max_pct = m;
        }
        if s.violin_split.is_some() {
            v.split_by = split;
        }
        if let Some(w) = s.violin_scale_within {
            v.scale_within_plot = w;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bandwidth_rules_are_read_as_the_help_names_them() {
        assert_eq!(bandwidth("Scott").unwrap(), RidgeBandwidth::Scott);
        assert_eq!(bandwidth("silverman").unwrap(), RidgeBandwidth::Silverman);
        assert_eq!(bandwidth("sd:1.5").unwrap(), RidgeBandwidth::KSd(1.5));
        assert_eq!(bandwidth("0.25").unwrap(), RidgeBandwidth::Custom(0.25));
        for bad in ["sd:0", "-1", "nan", "wide"] {
            assert!(bandwidth(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn the_scale_modes_are_count_width_and_area() {
        assert_eq!(scale("Area").unwrap(), ViolinScale::Area);
        assert_eq!(scale(" count ").unwrap(), ViolinScale::Count);
        assert!(scale("height").is_err());
    }
}
