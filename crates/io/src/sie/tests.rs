//! Hand-made SIE files: XML metadata blocks (group 0) and data blocks, decoded by the decoders they describe.

use super::*;

fn block(group: u32, payload: &[u8]) -> Vec<u8> {
    let size = payload.len() as u32 + 20;
    let mut b = size.to_be_bytes().to_vec();
    b.extend(group.to_be_bytes());
    b.extend(MAGIC.to_be_bytes());
    b.extend(payload);
    b.extend(0u32.to_be_bytes());
    b.extend(size.to_be_bytes());
    b
}

/// A time history: a block's start index (u64) then float32 values, as Somat writes them.
const TIME_HISTORY: &str = r#"<decoder id="2">
  <read var="v0" bits="64" type="uint" endian="little"/>
  <loop var="v0">
   <read var="v1" bits="32" type="float" endian="little"/>
   <sample/>
  </loop>
 </decoder>"#;

/// Messages: a variable-length time delta and length, then raw octets.
const MESSAGES: &str = r#"<decoder id="3">
 <read var="v0" bits="64" type="uint" endian="little"/>
 <loop>
  <set var="delta" value="0"/>
  <loop var="done" start="0" increment="0" end="1">
   <read var="t" bits="8" type="uint" endian="little"/>
   <set var="delta" value="{($delta * 128) + ($t &amp; 127)}"/>
   <set var="done" value="{!($t &amp; 128)}"/>
  </loop>
  <set var="v0" value="{$v0 + $delta}"/>
  <set var="size" value="0"/>
  <loop var="done" start="0" increment="0" end="1">
   <read var="t" bits="8" type="uint" endian="little"/>
   <set var="size" value="{($size * 0x80) + ($t &amp; 127)}"/>
   <set var="done" value="{!($t &amp; 128)}"/>
  </loop>
  <read var="v1" octets="{$size}" type="raw"/>
  <sample/>
 </loop>
</decoder>"#;

fn floats(start: u64, v: &[f32]) -> Vec<u8> {
    let mut b = start.to_le_bytes().to_vec();
    for x in v {
        b.extend(x.to_le_bytes());
    }
    b
}

fn file(xml: &[&str], data: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (k, part) in xml.iter().enumerate() {
        let text = if k == 0 {
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<sie version=\"0.1\">\n{part}")
        } else {
            part.to_string()
        };
        out.extend(block(0, text.as_bytes()));
    }
    for (g, d) in data {
        out.extend(block(*g, d));
    }
    out
}

#[test]
fn a_time_history_in_two_blocks() {
    // As Origin's sequential.sie: base channel 0 (Time scaled by 1 / sample rate, sine in millivolts) and test channel 1
    // reading group 4; the second block starts at sample 3. The test is repeated later with its stop time.
    let channels = format!(
        r#"{TIME_HISTORY}
 <ch id="0" name="th@sine" private="base">
  <tag id="core:description">Sim FG sine</tag>
  <dim index="0"><tag id="core:label">Time</tag><tag id="core:units">secs</tag><xform scale="0.5" offset="0"/><data decoder="2" v="0"/></dim>
  <dim index="1"><tag id="core:label">sine</tag><tag id="core:units">millivolts</tag><data decoder="2" v="1"/><tag id="core:range_min">-1000</tag></dim>
 </ch>
 <test id="0"><ch id="1" base="0" group="4" name="th@sine.RN_1"/><tag id="core:start_time">2026</tag></test>"#
    );
    let f = file(
        &[&channels, r#" <test id="0"><tag ch="1" id="core:output_samples">5</tag></test>"#],
        &[(4, floats(0, &[1.0, 2.0, 3.0])), (4, floats(3, &[4.0, 5.0]))],
    );
    assert!(looks_like_sie(&f));
    let r = read_sie(&f, "C:/data/run.sie").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.workbook.sheets.len(), 1);
    let s = &r.workbook.sheets[0];
    assert_eq!(s.name, "Test id 0_run.sie");
    let (t, y) = (&s.columns[0], &s.columns[1]);
    assert_eq!((t.long_name.as_str(), t.units.as_str(), t.designation), ("Time", "secs", Designation::X));
    assert_eq!(t.numeric().unwrap(), [0.0, 0.5, 1.0, 1.5, 2.0]);
    assert_eq!((y.long_name.as_str(), y.units.as_str(), y.designation), ("sine", "millivolts", Designation::Y));
    assert_eq!(y.numeric().unwrap(), [1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(y.params.get("Channel Name").map(String::as_str), Some("th@sine.RN_1"));
    assert_eq!(y.params.get("range_min").map(String::as_str), Some("-1000"));
}

#[test]
fn messages_histograms_and_two_tests() {
    // Test 0: messages (variable-length deltas, raw text as lowercase hex). Test 1: a histogram whose bin index looks
    // up the bin channel's bounds.
    let xml = format!(
        r#"{MESSAGES}
 <decoder id="4"><loop var="v0"><read var="v1" bits="32" type="float" endian="little"/><read var="v2" bits="32" type="float" endian="little"/><sample/></loop></decoder>
 <decoder id="5"><read var="n" bits="32" type="uint" endian="little"/><loop var="v1" start="0" end="{{$n}}"><read var="v0" bits="32" type="uint" endian="little"/><sample/></loop></decoder>
 <ch id="0" name="msg" private="base">
  <dim index="0"><tag id="core:label">Time</tag><xform scale="0.1" offset="0"/><data decoder="3" v="0"/></dim>
  <dim index="1"><tag id="core:label">message</tag><data decoder="3" v="1"/></dim>
 </ch>
 <ch id="1" private="bin"><dim index="0"><data decoder="4" v="0"/></dim><dim index="1"><data decoder="4" v="1"/></dim><dim index="2"><data decoder="4" v="2"/></dim></ch>
 <ch id="2" base="1" group="5" private="bin"/>
 <ch id="3" name="hist" private="base">
  <dim index="0"><tag id="core:label">Counts</tag><data decoder="5" v="0"/></dim>
  <dim index="1"><tag id="core:label">x</tag><data decoder="5" v="1"/><xform index_ch="2" index_dim="1"/></dim>
  <dim index="2"><tag id="core:label">x</tag><data decoder="5" v="1"/><xform index_ch="2" index_dim="2"/></dim>
 </ch>
 <test id="0"><ch id="10" base="0" group="4" name="msg.RN_1"/></test>
 <test id="1"><ch id="11" base="3" group="6" name="hist.RN_1"/></test>"#
    );
    // Messages: start 0; delta 2 "AB"; delta 200 (two bytes: 0x81 0x48) "C".
    let mut msg = 0u64.to_le_bytes().to_vec();
    msg.extend([2, 2, b'A', b'B', 0x81, 0x48, 1, b'C']);
    let bins = [(-1.0f32, 0.0f32), (0.0, 1.0), (1.0, 2.0)]
        .iter()
        .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat())
        .collect();
    let mut counts = 3u32.to_le_bytes().to_vec();
    for c in [5u32, 0, 7] {
        counts.extend(c.to_le_bytes());
    }
    let f = file(&[&xml], &[(4, msg), (5, bins), (6, counts)]);
    let r = read_sie(&f, "mixed.sie").unwrap();
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Test id 0_mixed.sie", "Test id 1_mixed.sie"]);
    let m = &r.workbook.sheets[0].columns;
    let t = m[0].numeric().unwrap();
    assert!((t[0] - 0.2).abs() < 1e-12 && (t[1] - 20.2).abs() < 1e-12, "{t:?}");
    assert_eq!(m[1].text().unwrap(), ["4142", "43"]);
    let h = &r.workbook.sheets[1].columns;
    assert_eq!(h[0].numeric().unwrap(), [5.0, 0.0, 7.0]);
    assert_eq!(h[1].numeric().unwrap(), [-1.0, 0.0, 1.0]);
    assert_eq!(h[2].numeric().unwrap(), [0.0, 1.0, 2.0]);
}

#[test]
fn expressions_and_refusals() {
    let v: HashMap<String, Val> =
        [("size".to_string(), Val::Num(3.0)), ("t".to_string(), Val::Num(0x85 as f64))].into();
    assert_eq!(eval("{($size * 0x80) + ($t & 127)}", &v), 389.0);
    assert_eq!(eval("{!($t & 128)}", &v), 0.0);
    assert_eq!(eval("{$size - 20}", &v), -17.0);
    assert!(!looks_like_sie(b"not an sie file at all"));
    assert!(read_sie(b"not an sie file at all", "x.sie").is_err());
    let f = file(&["<decoder id=\"2\"/>"], &[]);
    assert!(read_sie(&f, "empty.sie").unwrap_err().to_string().contains("no test channels"));
}

#[test]
fn tests_in_id_order_and_long_sheet_names() {
    // As Origin 2016 (measured, T686): test 5 written before test 2 still gives test 2 the first sheet, "Test id 0_";
    // a sheet name cut to 31 characters keeps the whole one as its long name.
    let channels = format!(
        r#"{TIME_HISTORY}
 <ch id="0" name="th@a" private="base">
  <dim index="0"><tag id="core:label">Time</tag><xform scale="0.1" offset="0"/><data decoder="2" v="0"/></dim>
  <dim index="1"><tag id="core:label">sine</tag><data decoder="2" v="1"/></dim>
 </ch>
 <test id="5"><ch id="10" base="0" group="4" name="th@a.RN_5"/></test>
 <test id="2"><ch id="11" base="0" group="5" name="th@a.RN_2"/></test>"#
    );
    let f = file(&[&channels], &[(4, floats(0, &[1.0, 2.0, 3.0])), (5, floats(0, &[9.5, 8.5]))]);
    let r = read_sie(&f, "multiple-three-runs.sie").unwrap();
    let s = &r.workbook.sheets;
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].name, "Test id 0_multiple-three-runs.s");
    assert_eq!(s[0].long_name, "Test id 0_multiple-three-runs.sie");
    assert_eq!(s[0].columns[1].params.get("Channel Name").map(String::as_str), Some("th@a.RN_2"));
    assert_eq!(s[0].columns[1].numeric().unwrap(), [9.5, 8.5]);
    assert_eq!(s[1].columns[1].numeric().unwrap(), [1.0, 2.0, 3.0]);
}

#[test]
fn a_loop_that_reads_nothing_stops() {
    // A damaged read inside an open loop ("<re\0d ...>" is no longer a read): the pass samples without reading, so
    // the loop must stop instead of sampling until memory runs out (T690).
    let xml = r#"<decoder id="9"><read var="v1" bits="32" type="float" endian="little"/><loop var="v0"><rexd var="v2" bits="32" type="float"/><sample/></loop></decoder>
 <ch id="0" name="h" private="base">
  <dim index="0"><tag id="core:label">x</tag><data decoder="9" v="0"/></dim>
  <dim index="1"><tag id="core:label">y</tag><data decoder="9" v="1"/></dim>
 </ch>
 <test id="0"><ch id="1" base="0" group="4" name="h.RN_1"/></test>"#;
    let f = file(&[xml], &[(4, floats(0, &[1.0, 2.0, 3.0]))]);
    let r = read_sie(&f, "loop.sie");
    let rows = r.map(|r| r.workbook.sheets.first().map_or(0, |s| s.columns.first().map_or(0, |c| c.len())));
    assert!(rows.as_ref().map_or(true, |&n| n <= 4), "{rows:?}");
}
