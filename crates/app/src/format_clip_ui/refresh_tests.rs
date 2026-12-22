use super::*;
use argos_core::{Project, template::Template};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT: AtomicU64 = AtomicU64::new(0);

fn file() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "argos-format-refresh-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir.join("clipboard.json")
}

fn clip(min: f64, axis: bool) -> FormatClip {
    let mut project = Project::new();
    let id = project.add_graph(Template::Line);
    let graph = project.graph_mut(id).unwrap();
    graph.layers[0].x_axis.min = Some(min);
    if axis {
        format_clip::copy_axis(graph, 0, false, AxisPart::Scales).unwrap()
    } else {
        format_clip::copy_graph(graph, GraphPart::Scales)
    }
}

fn clean(path: &Path) {
    if path.is_file() {
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(path.parent().unwrap()).unwrap();
}

#[test]
fn running_reader_receives_later_copies_and_changes_clipboard_kind_without_restart() {
    let path = file();
    let mut writer = Clipboard::new(Some(path.clone()));
    let mut reader = Clipboard::new(Some(path.clone()));
    let now = Instant::now();
    reader.poll(now);
    assert_eq!(reader.value, None);
    let graph = clip(2.0, false);
    writer.remember(graph.clone());
    reader.poll(now + Duration::from_secs(1));
    assert_eq!(reader.value, Some(graph));
    let axis = clip(3.0, true);
    writer.remember(axis.clone());
    let bytes = fs::read(&path).unwrap();
    reader.poll(now + Duration::from_secs(2));
    assert_eq!(reader.value, Some(axis));
    assert_eq!(fs::read(&path).unwrap(), bytes, "observing is read-only");
    clean(&path);
}

#[test]
fn refresh_is_throttled_and_periodic_verification_handles_identical_metadata() {
    let path = file();
    storage::save(&path, &clip(2.0, true)).unwrap();
    let mut reader = Clipboard::new(Some(path.clone()));
    let now = Instant::now();
    reader.poll(now);
    let stamp = storage::stamp(&path);
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let alternate = path.with_file_name("alternate.json");
    let changed = clip(3.0, true);
    storage::save(&alternate, &changed).unwrap();
    let bytes = fs::read(&alternate).unwrap();
    assert_eq!(bytes.len() as u64, fs::metadata(&path).unwrap().len());
    fs::write(&path, bytes).unwrap();
    fs::File::options().write(true).open(&path).unwrap().set_modified(modified).unwrap();
    assert_eq!(storage::stamp(&path), stamp, "same file, length and timestamps");
    reader.poll(now + Duration::from_millis(100));
    assert_eq!(reader.value, Some(clip(2.0, true)));
    reader.poll(now + Duration::from_secs(3));
    assert_eq!(reader.value, Some(changed));
    fs::remove_file(alternate).unwrap();
    clean(&path);
}

#[test]
fn corrupt_unknown_oversized_or_missing_external_snapshots_keep_the_last_good_value() {
    let path = file();
    let original = clip(2.0, false);
    storage::save(&path, &original).unwrap();
    let mut reader = Clipboard::new(Some(path.clone()));
    let now = Instant::now();
    for (index, bytes) in [b"broken".as_slice(), br#"{"version":99,"format":{}}"#, br#"{"version":1,"format":null}"#]
        .into_iter()
        .enumerate()
    {
        fs::write(&path, bytes).unwrap();
        reader.poll(now + Duration::from_secs(index as u64 * 3));
        assert_eq!(reader.value, Some(original.clone()));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    fs::File::create(&path).unwrap().set_len(16 * 1024 * 1024 + 1).unwrap();
    reader.poll(now + Duration::from_secs(10));
    assert_eq!(reader.value, Some(original.clone()));
    fs::remove_file(&path).unwrap();
    reader.poll(now + Duration::from_secs(13));
    assert_eq!(reader.value, Some(original));
    let recovered = clip(9.0, true);
    storage::save(&path, &recovered).unwrap();
    reader.poll(now + Duration::from_secs(16));
    assert_eq!(reader.value, Some(recovered));
    clean(&path);
}

#[test]
fn failed_local_copy_keeps_memory_instead_of_reloading_the_older_disk_copy() {
    let path = file();
    storage::save(&path, &clip(2.0, true)).unwrap();
    let mut clipboard = Clipboard::new(Some(path.clone()));
    let bytes = fs::read(&path).unwrap();
    let mut project = Project::new();
    let id = project.add_graph(Template::Line);
    let font = project.graph(id).unwrap().layers[0].new_label_font();
    project.graph_mut(id).unwrap().layers[0].labels.push(argos_core::graph::TextLabel::new(
        "x".repeat(16 * 1024 * 1024 + 1),
        0.5,
        0.5,
        font,
    ));
    let oversized = format_clip::copy_graph(project.graph(id).unwrap(), GraphPart::Text);
    clipboard.remember(oversized.clone());
    clipboard.poll(Instant::now() + Duration::from_secs(3));
    assert!(clipboard.value.as_ref() == Some(&oversized), "failed save keeps the oversized memory copy");
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let replacement = clip(8.0, false);
    storage::save(&path, &replacement).unwrap();
    clipboard.poll(Instant::now() + Duration::from_secs(6));
    assert_eq!(clipboard.value, Some(replacement));
    clean(&path);
}

#[test]
fn memory_only_clipboards_do_not_read_a_profile() {
    let mut clipboard = Clipboard::new(None);
    let value = clip(4.0, true);
    clipboard.remember(value.clone());
    clipboard.poll(Instant::now() + Duration::from_secs(3));
    assert_eq!(clipboard.value, Some(value));
    assert_eq!(clipboard.file, None);
}
