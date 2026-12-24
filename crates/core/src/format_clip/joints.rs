//! Panels that touch, for a paste onto several axes (T72, graphing 26.21). The panel layouts hide the
//! tick labels and the title of an axis on the joint and keep its ticks out of the neighbour
//! (graphing 15.4 steps 5 and 6, merge's Show Axes Frame). A format meant for all axes of a graph
//! leaves that alone; a paste onto one chosen axis does not come through here.

use crate::graph::{Axis, AxisSide, Frame, Graph, TickDirection};

/// What one axis keeps of its joints with other panels.
pub(super) struct Joint {
    labels_hidden: bool,
    title_hidden: bool,
    major_tick: TickDirection,
    minor_tick: TickDirection,
    /// Another panel touches the side the axis is drawn on.
    side: bool,
    /// Another panel touches the end of the axis, and its last label is left out for it.
    end_label_hidden: bool,
}

impl Joint {
    /// The joints of an axis of layer `layer` as they are before the paste.
    pub(super) fn of(graph: &Graph, layer: usize, y: bool) -> Joint {
        let own = graph.page_frame(layer);
        let touches = |place: fn(&Frame, &Frame) -> bool| {
            (0..graph.layers.len()).any(|i| i != layer && place(&own, &graph.page_frame(i)))
        };
        let l = &graph.layers[layer];
        let axis = if y { &l.y_axis } else { &l.x_axis };
        let (side, end) =
            if y { (touches(on_the_left), touches(above)) } else { (touches(below), touches(on_the_right)) };
        Joint {
            labels_hidden: !axis.show_tick_labels,
            title_hidden: !axis.show_title,
            major_tick: axis.major_tick,
            minor_tick: axis.minor_tick,
            side: side && axis.side == AxisSide::Normal,
            end_label_hidden: end && axis.hide_end_label,
        }
    }

    /// Puts back what the paste must not change at the joints.
    pub(super) fn keep(&self, axis: &mut Axis) {
        if self.side {
            axis.show_tick_labels &= !self.labels_hidden;
            axis.show_title &= !self.title_hidden;
            axis.major_tick = kept_direction(self.major_tick, axis.major_tick);
            axis.minor_tick = kept_direction(self.minor_tick, axis.minor_tick);
        }
        axis.hide_end_label |= self.end_label_hidden;
    }
}

/// The pasted direction, except that ticks that did not reach out of the frame still do not.
fn kept_direction(before: TickDirection, pasted: TickDirection) -> TickDirection {
    match before {
        TickDirection::None => TickDirection::None,
        TickDirection::In => crate::panels::inward(pasted),
        TickDirection::Out | TickDirection::Both => pasted,
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn same_column(a: &Frame, b: &Frame) -> bool {
    near(a.left, b.left) && near(a.width, b.width)
}

fn same_row(a: &Frame, b: &Frame) -> bool {
    near(a.top, b.top) && near(a.height, b.height)
}

fn below(own: &Frame, other: &Frame) -> bool {
    same_column(own, other) && near(own.top + own.height, other.top)
}

fn above(own: &Frame, other: &Frame) -> bool {
    below(other, own)
}

fn on_the_right(own: &Frame, other: &Frame) -> bool {
    same_row(own, other) && near(own.left + own.width, other.left)
}

fn on_the_left(own: &Frame, other: &Frame) -> bool {
    on_the_right(other, own)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::graph::TickDirection as T;
    use crate::ids::WindowId;
    use crate::panels::{PanelLayout, panel_layers};
    use crate::template::Template;

    fn panels(count: usize, layout: &PanelLayout) -> Graph {
        let mut g = Template::Line.new_graph(WindowId(1), "Panels");
        let base = g.layers[0].clone();
        panel_layers(&mut g, &base, count, layout).unwrap();
        g
    }

    /// An axis whose ticks point out, with shown labels and title, and a prefix.
    fn clip() -> FormatClip {
        let mut g = Template::Line.new_graph(WindowId(2), "Source");
        let x = &mut g.layers[0].x_axis;
        (x.major_tick, x.minor_tick) = (T::Out, T::Both);
        (x.show_tick_labels, x.show_title, x.hide_end_label) = (true, true, false);
        x.title = Some("Copied".into());
        x.tick_prefix = "p".into();
        x.color = Color::RED;
        copy_axis(&g, 0, false, AxisPart::All).unwrap()
    }

    fn paste(g: &mut Graph, targets: AxisTargets) {
        for part in [AxisPart::All, AxisPart::TickDirection, AxisPart::Ticks, AxisPart::TickLabels, AxisPart::TitleText]
        {
            assert!(paste_axes(g, targets, &clip(), part));
        }
    }

    #[test]
    fn a_stack_keeps_its_joint_and_the_outer_axis_takes_everything() {
        let mut g = panels(3, &PanelLayout::stack(3));
        paste(&mut g, AxisTargets::AllAxes);
        for (k, l) in g.layers.iter().enumerate() {
            let x = &l.x_axis;
            let outer = k == 0;
            assert_eq!((x.show_tick_labels, x.show_title), (outer, outer), "panel {k}");
            let ticks = if outer { (T::Out, T::Both) } else { (T::In, T::In) };
            assert_eq!((x.major_tick, x.minor_tick), ticks, "panel {k}");
            assert_eq!((x.color, x.tick_prefix.as_str()), (Color::RED, "p"), "the rest pastes on panel {k}");
            let y = &l.y_axis;
            assert_eq!((y.show_tick_labels, y.show_title, y.major_tick), (true, true, T::Out), "panel {k}");
            assert_eq!(y.hide_end_label, k < 2, "panel {k}: the label under another panel stays out");
        }
    }

    #[test]
    fn joined_columns_keep_their_joint_too() {
        let mut g = panels(2, &PanelLayout { h_gap: 0.0, link_y: true, ..PanelLayout::arrange(1, 2) });
        paste(&mut g, AxisTargets::AllAxes);
        let y = [&g.layers[0].y_axis, &g.layers[1].y_axis].map(|y| (y.show_tick_labels, y.show_title, y.major_tick));
        assert_eq!(y, [(true, true, T::Out), (false, false, T::In)]);
        assert_eq!(g.layers.iter().map(|l| l.x_axis.hide_end_label).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn ticks_that_a_merge_took_away_stay_away() {
        let mut g = panels(2, &PanelLayout::stack(2));
        let x = &mut g.layers[1].x_axis;
        (x.major_tick, x.minor_tick) = (T::None, T::None);
        paste(&mut g, AxisTargets::Bottom);
        assert_eq!((g.layers[1].x_axis.major_tick, g.layers[1].x_axis.minor_tick), (T::None, T::None));
    }

    #[test]
    fn without_a_joint_or_on_one_chosen_axis_everything_pastes() {
        // Panels apart: labels hidden by hand are shown again, as before.
        let mut g = panels(2, &PanelLayout::arrange(2, 1));
        let hide = |g: &mut Graph, k: usize| {
            let x = &mut g.layers[k].x_axis;
            (x.show_tick_labels, x.show_title, x.major_tick) = (false, false, T::In);
        };
        hide(&mut g, 0);
        paste(&mut g, AxisTargets::Bottom);
        let x = &g.layers[0].x_axis;
        assert_eq!((x.show_tick_labels, x.show_title, x.major_tick), (true, true, T::Out));
        // One axis chosen by hand on the joint takes the format as it is.
        let mut g = panels(2, &PanelLayout::stack(2));
        assert!(paste_axis(&mut g, 1, false, &clip(), AxisPart::TickLabels));
        assert!(paste_axis(&mut g, 1, false, &clip(), AxisPart::TickDirection));
        assert_eq!((g.layers[1].x_axis.show_tick_labels, g.layers[1].x_axis.major_tick), (true, T::Out));
    }
}
