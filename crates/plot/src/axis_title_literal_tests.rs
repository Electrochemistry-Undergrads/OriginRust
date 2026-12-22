//! Literal blocks must protect automatic axis-title substitutions (T58).
use super::*;
use crate::scene::{Item, ObjectKind};
use argos_core::template::Template;

fn literal_title(raw: &str) -> (Project, WindowId) {
    let (mut p, g) = tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0]]);
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
    (p, g)
}

fn rendered_title(p: &Project, g: WindowId) -> String {
    let scene = graph_scene(p, g).unwrap();
    let mut text = String::new();
    for layer in &scene.layers {
        for object in layer.objects.iter().filter(|object| object.kind == ObjectKind::YTitle) {
            for item in &layer.overlay[object.items.clone()] {
                if let Item::Text(item) = item {
                    text.push_str(&item.text);
                }
            }
        }
    }
    text
}

#[test]
fn verbatim_axis_title_keeps_its_automatic_token_literal() {
    let (p, g) = literal_title(r"\v(%(?Y,@LL))");
    assert_eq!(rendered_title(&p, g), "%(?Y,@LL)", "a verbatim axis title must keep its automatic token literal");
}

#[test]
fn protected_title_bodies_preserve_tokens_inside_styles_and_unicode() {
    for tag in ['h', 'v'] {
        let raw = format!("Ω \\b(\\{tag}(%(?X,@LL) + %(?Y,@LG))) / %(?Y,@LL)");
        let (p, g) = literal_title(&raw);
        let title = rendered_title(&p, g);
        assert!(title.contains("%(?X,@LL) + %(?Y,@LG)"), "{tag}: {title}");
        assert!(title.ends_with("/ Current 1"), "{tag}: {title}");
        assert!(!title.contains("Potential"), "{tag}: {title}");
        assert!(!title.contains("Current 1 (mA)"), "{tag}: {title}");
    }
}

#[test]
fn escaped_markers_expand_but_a_real_block_after_an_escaped_slash_does_not() {
    for raw in [r"\\v(%(?Y,@LL))", r"\\h(%(?Y,@LL))"] {
        let (p, g) = literal_title(raw);
        let title = rendered_title(&p, g);
        assert!(title.contains("Current 1"), "{raw}: {title}");
        assert!(!title.contains("%(?Y,@LL)"), "{raw}: {title}");
    }
    for raw in [r"\\\v(%(?Y,@LL))", r"\\\h(%(?Y,@LL))"] {
        let (p, g) = literal_title(raw);
        let title = rendered_title(&p, g);
        assert!(title.contains("%(?Y,@LL)"), "{raw}: {title}");
        assert!(!title.contains("Current 1"), "{raw}: {title}");
    }
}

#[test]
fn unterminated_literal_title_blocks_protect_the_remaining_text() {
    for raw in [r"prefix \v(%(?Y,@LL)", r"prefix \h(%(?Y,@LL)"] {
        let (p, g) = literal_title(raw);
        let title = rendered_title(&p, g);
        assert!(title.contains("%(?Y,@LL)"), "{raw}: {title}");
        assert!(!title.contains("Current 1"), "{raw}: {title}");
    }
}

#[test]
fn metadata_inserted_into_a_title_is_not_rescanned_and_leaves_the_project_unchanged() {
    let (mut p, g) = literal_title("%(?Y,@LL)");
    let y = p.graph(g).unwrap().layers[0].plots[0].y;
    p.column_mut(y).unwrap().long_name = r"\v(%(?X,@LL))".into();
    let before = p.clone();
    assert_eq!(rendered_title(&p, g), "%(?X,@LL)");
    assert_eq!(p, before);
}

#[test]
fn ordinary_and_malformed_automatic_title_tokens_keep_their_existing_rules() {
    let (p, g) = literal_title(r"\b(%(?x,@LL)) %(?Y,@LG) %(?Z) %(?Xoops) %(?Y");
    assert_eq!(rendered_title(&p, g), "Potential Current 1 (mA) %(?Z) %(?Xoops) %(?Y");
}
