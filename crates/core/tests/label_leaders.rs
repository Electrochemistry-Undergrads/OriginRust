use sheaf_core::Color;
use sheaf_core::graph::{Dash, DataLabels, LabelLeader};

#[test]
fn old_label_records_keep_leaders_disabled_without_a_new_serialized_field() {
    let labels = DataLabels::default();
    let json = serde_json::to_value(&labels).unwrap();
    assert!(json.get("leader").is_none());
    let restored: DataLabels = serde_json::from_value(json).unwrap();
    assert_eq!(restored.leader, LabelLeader::default());
    assert!(!restored.leader.enabled);
    assert_eq!(restored.leader.width_pt, 0.5);
    assert_eq!(restored.leader.dash, Dash::Solid);
    assert_eq!(restored.leader.color, None);
}

#[test]
fn disabled_labels_and_leaders_retain_their_custom_styles_on_round_trip() {
    let labels = DataLabels {
        leader: LabelLeader {
            enabled: false,
            threshold_percent: 10.0,
            width_pt: 1.5,
            dash: Dash::DashDot,
            color: Some(Color::BLUE),
        },
        ..Default::default()
    };
    let value = serde_json::to_value(&labels).unwrap();
    assert!(value.get("leader").is_some());
    assert_eq!(serde_json::from_value::<DataLabels>(value).unwrap(), labels);
}
