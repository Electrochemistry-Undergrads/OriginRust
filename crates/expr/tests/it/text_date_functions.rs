//! The text, date and logical functions of T809. The expected values are the ones printed on OriginLab's function
//! reference pages (`https://docs.originlab.com/labtalk/ref/<name>-func/`), except where a test says otherwise;
//! weeks, days of the year and differences of dates are checked against Python's `datetime`
//! (`fixtures/calendar.tsv`).

use argos_expr::{ColumnRef, Expr, Host, SimpleHost, Value};

fn value(formula: &str) -> Value {
    let host = SimpleHost::new();
    let expr = Expr::parse(formula).unwrap_or_else(|e| panic!("{formula}: {e}"));
    expr.eval_values(&host, 1).unwrap_or_else(|e| panic!("{formula}: {e}")).remove(0)
}

fn number(formula: &str) -> f64 {
    match value(formula) {
        Value::Num(x) => x,
        Value::Text(s) => panic!("{formula} gave the text {s:?}"),
    }
}

fn check(cases: &[(&str, f64)]) {
    for &(formula, want) in cases {
        let got = number(formula);
        assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{formula}: {got}, not {want}");
    }
}

fn missing(formulas: &[&str]) {
    for formula in formulas {
        assert!(number(formula).is_nan(), "{formula}: {}", number(formula));
    }
}

fn texts(cases: &[(&str, &str)]) {
    for &(formula, want) in cases {
        assert_eq!(value(formula), Value::Text(want.into()), "{formula}");
    }
}

#[test]
fn trim_and_value_after_the_reference_pages() {
    texts(&[
        ("trim(\" abc ABC \", 0)$", "abc ABC"),
        ("trim(\"  a   b  c \")$", "a b c"),
        ("trim(\" abc abc \", 1)$", "abcabc"),
        ("trim(\"1. Olivia Grace Bennett\")$", "1. Olivia Grace Bennett"),
    ]);
    check(&[
        ("value(\"+.50\")", 0.5),
        ("value(\"50%\")", 0.5),
        ("value(\"2k\")", 2000.0),
        ("value(\"12,3\", 1)", 12.3),
        ("value(\"1.234,5\", 1)", 1234.5),
        ("value(\"1,071\", 0)", 1071.0),
        ("value(\"-1e3 m\")", -1.0),
        ("value(\"3u\")", 3e-6),
        ("value(\" 12 \")", 12.0),
        ("value(\"\")", 0.0),
    ]);
    // Origin 2016 gives a missing value for a cell holding 1,234, 12.5v or 42y (measured, `expr_strings`); the
    // current help prints value("1,071") = 1071, which Argos gives only with the second argument 0.
    missing(&[
        "value(\"1,071\")",
        "value(\"12.5v\")",
        "value(\"42y\")",
        "value(\"k\")",
        "value(\"1,07\", 0)",
        "value(\"inf\")",
    ]);
}

#[test]
fn weekday_weeknum_quarter_and_datepart_print_as_the_pages() {
    check(&[
        ("weekday(2454825)", 4.0),
        ("weekday(2454825, 1)", 5.0),
        ("weekday(2454825, 2)", 3.0),
        ("weekday(2454825, 3)", 4.0),
        ("weekday(12)", -1.0),
        ("weeknum(date(1/11/2009))", 3.0),
        ("weeknum(2454842, 2)", 2.0),
        ("weeknum(date(1/1/2022), 1, 1)", 1.0),
        ("weeknum(date(1/1/2022), 1, 2)", 52.0),
        ("weeknum(12)", -1.0),
        ("quarter(2454829.5745718)", 4.0),
        ("datepart(yyyy, 2457360.5107885)", 2015.0),
        ("datepart(\"w\", 2457360.5107885)", 5.0),
        ("datepart(w, 2457360.5107885, 1)", 6.0),
        ("datepart(ww, date(1/1/2022))", 1.0),
        ("datepart(ww, date(1/1/2022), 4)", 52.0),
        ("datepart(q, date(5/7/2014))", 2.0),
        ("datepart(h, date(2020,1,1) + time(13,5,9))", 13.0),
        ("datepart(n, date(2020,1,1) + time(13,5,9))", 5.0),
        ("datepart(s, date(2020,1,1) + time(13,5,9))", 9.0),
        ("datepart(do, 2457360.5107885)", 2457360.0),
        ("datedif(date(1/1/2001), date(1/1/2003), \"Y\")", 2.0),
    ]);
    missing(&[
        "datedif(date(1/1/2003), date(1/1/2001), \"D\")",
        "datedif(2454825, 2454826, \"W\")",
        "weekday(2454825, 4)",
    ]);
}

#[test]
fn date_and_time_texts() {
    check(&[
        ("date(\"3/5/2014\")", 2456721.0),
        ("date(3/5/2014)", 2456721.0),
        ("date(\"3/5/2014\", \"dd/MM/yyyy\")", 2456780.0),
        ("date(3/5/14)", 2456721.0),
        ("date(3/5/14, 2)", 2456780.0),
        ("date(\"2014/03/05\", 3)", 2456721.0),
        ("date(\"3/5/2014 12:00\")", 2456721.5),
        ("date(\"Thu Sep 24 09\", \"ddd MMM dd yy\") - date(2009,9,24)", 0.0),
        ("date(\"Fri Sep 24 09\", \"ddd MMM dd yy\") - date(2009,9,24)", 0.0),
        ("date(\"28/1/1986 13:13\", 2) - date(1986,1,28)", (13.0 * 60.0 + 13.0) / 1440.0),
        ("time(\"20:50:25\")", 0.86834490740741),
        ("time(\"2 20:50:25\", \"DDD HH:mm:ss\")", 2.8683449074074),
        ("time(\"8:30 PM\")", 20.5 / 24.0),
    ]);
    missing(&[
        "date(\"XXX Sep 24 09\", \"ddd MMM dd yy\")",
        "date(\"2/30/2014\")",
        "date(\"13/1/2014\")",
        "date(\"3/5/2014x\")",
        "date(\"\")",
        "date(2020)",
        "time(\"noon\")",
    ]);
    texts(&[
        ("date2str(2456573.123, \"dd/MM/yyyy HH:mm\")$", "08/10/2013 02:57"),
        ("time2str(0.1875, \"HH:mm\")$", "04:30"),
        (
            "date2str(date(2014,3,5) + time(15,4,9), \"dddd', 'MMMM' 'd', 'yy' 'h':'mm':'ss' 'tt\")$",
            "Wednesday, March 5, 14 3:04:09 PM",
        ),
        ("date2str(date(2014,3,5), \"yyyy'Q'q D\")$", "2014Q1 3"),
        ("monthname(2454827.5982639, 0)$", "December"),
        ("monthname(2454827.5982639)$", "Dec"),
        ("monthname(2454827.5982639, 1)$", "D"),
        ("monthname(12)$", "-1"),
        ("weekdayname(2454825, -1)$", "THU"),
        ("weekdayname(2454825, 0)$", "Thursday"),
        ("weekdayname(2)$", "Tue"),
        ("weekdayname(8)$", ""),
        ("yearname(2454827.5982639, 2)$", "2008"),
        ("yearname(2454827.5982639)$", "'08"),
        ("yearname(1998, 0)$", "98"),
    ]);
}

#[test]
fn hours_minutes_and_seconds() {
    check(&[
        ("hour(0.6997854)", 16.0),
        ("hour(2454827.5982639)", 14.0),
        ("minute(0.6997854)", 47.0),
        ("minute(2454827.5982639)", 21.0),
        ("second(0.5997454)", 38.003),
        ("hour(time(25,30,21), 1)", 25.0),
        ("minute(time(25,30,21), 1)", 1530.0),
        ("second(time(25,30,21), 1, 1)", 91821.0),
        ("unixtime(0) - date(1970,1,1)", 0.0),
        ("unixtime(0, 8) - date(1970,1,1)", 1.0 / 3.0),
        ("unixtime(unixtime(1.5e9, 8), 8, 1)", 1.5e9),
    ]);
    // The pages print more digits than the date number keeps of the printed input.
    for (formula, want) in [("second(0.5997454, 0)", 38.002541363239), ("second(2454827.5982639, 0)", 30.000942349434)]
    {
        assert!((number(formula) - want).abs() < 5e-5, "{formula}: {}", number(formula));
    }
}

#[test]
fn logical_functions_choose_one_value() {
    texts(&[
        ("if(1 > 0, \"Above\", \"Below\")$", "Above"),
        ("if(0, \"x\")$", ""),
        ("ifs(0.6 > 0.5, \"Large\", 0.6 < 0.3, \"Small\", 1, \"Median\")$", "Large"),
        ("ifs(0.4 > 0.5, \"Large\", 0.4 < 0.3, \"Small\", 1, \"Median\")$", "Median"),
        ("switch(\"Boy\", \"Apple\", \"Fruit\", \"Boy\", \"People\", \"Other\")$", "People"),
        ("switch(\"Dog\", \"Apple\", \"Fruit\", \"Other\")$", "Other"),
        ("switch(\"Dog\", \"Apple\", \"Fruit\")$", ""),
        ("ifna(1/0, \"missing\")$", "missing"),
        ("iferror(na(), \"invalid\")$", "invalid"),
    ]);
    check(&[
        ("if(2 > 1, 5)", 5.0),
        ("if(1, 2, )", 2.0),
        ("ifs(0, 1, 1, 2, 1, 3)", 2.0),
        ("switch(2, 1, 10, 2, 20, 30)", 20.0),
        ("switch(3, 1, 10, 2, 20, 30)", 30.0),
        ("ifna(1/0, 1e10)", 1e10),
        ("ifna(3, 1e10)", 3.0),
        ("iferror(6/3, 0)", 2.0),
    ]);
    missing(&["if(0, 5)", "if(0, 2, )", "ifs(0, 1, 0, 2)", "switch(3, 1, 10)"]);
    for bad in ["ifs(1, 2, 3)", "ifs(1)", "switch(1, 2)", "ifna(1)", "if(1)", "if(1, 2, 3, 4)"] {
        assert!(Expr::parse(bad).is_err(), "{bad}");
    }
    // Numbers only, without the text evaluator, so that fitting functions and function plots can use them.
    let expr = Expr::parse("ifs(x < 0, -x, x > 1, 1, 1, x) + ifna(na(), x) + switch(x, 2, 5, 0)").unwrap();
    assert_eq!(expr.eval(&SimpleHost::new().var("x", 2.0)).unwrap(), 8.0);
}

#[test]
fn search_and_test_functions_after_the_reference_pages() {
    let s = "\"[Results]\" + char(34) + \"March 2009\" + char(34) + \"!\" + char(34) + \"Average Return\" + char(34) + \"[1:31]\"";
    texts(&[
        (&format!("between({s}, \"[\", \"]\")$"), "Results"),
        (&format!("between({s}, \"]\", \"!\")$"), "\"March 2009\""),
        (&format!("between({s}, \"!\", \"[\")$"), "\"Average Return\""),
        ("between(\"abc\", \"x\", \"c\")$", ""),
        ("gettoken(\"sss|abc|def|abc|xyz|abc\", 3, \"|\")$", "def"),
        ("gettoken(\"a,b\", 2, 44)$", "b"),
        ("gettoken(\"a,b\", 3, \",\")$", ""),
        ("spanincluding(\"cabinet\", \"acB\")$", "ca"),
        ("spanexcluding(\"Hello World! Goodbye!\", \"ho\")$", "Hell"),
        ("stripleading(\"1. this is a test\")$", "this is a test"),
        ("stripleading(\"b) two\")$", "two"),
        ("stripleading(\"\u{2022} item\")$", "item"),
        ("stripleading(\"1.5 kg\")$", "kg"),
        ("stripleading(\"-5 K\")$", "-5 K"),
        ("stripleading(\"e.g. this\")$", "e.g. this"),
    ]);
    check(&[
        ("comparenocase(\"ABC\", \"abc\")", 0.0),
        ("comparenocase(\"ijk\", \"ab\")", 1.0),
        ("comparenocase(\"ijk\", \"xyz\")", -1.0),
        ("comparenocase(\"ijk\", \"IjK\")", 0.0),
        ("findoneof(\"abcdef\", \"xd\")", 4.0),
        ("findoneof(\"abcdef\", \"xyz\")", 0.0),
        ("getat(\"sss abc def\", 5)", 97.0),
        ("matchbegin(\"From: test@Originlab.com\", \"From*@\", 1)", 1.0),
        ("matchbegin(\"search inside this string\", \"?in\")", 8.0),
        ("matchend(\"From: test@Originlab.com\", \"From*@\", 1)", 11.0),
        ("matchend(\"search inside this string\", \"in?\")", 9.0),
        ("matchbegin(\"abc\", \"B\")", 2.0),
        ("matchbegin(\"abc\", \"B\", 1, 1)", -1.0),
        ("matchbegin(\"abc\", \"a\", 2)", -1.0),
        ("matchbegin(\"abc\", \"*c\")", 3.0),
        ("matchbegin(\"aaaaaaaaaaaaaaaaaaaaaaaab\", \"*a*a*a*a*a*c\")", -1.0),
        ("numbervalue(\"1,000.05\")", 1000.05),
        ("round(numbervalue(\"1,000.05\"), 1)", 1000.1),
        ("numbervalue(\"5.000,0\", \",\", \".\")", 5000.0),
        ("numbervalue(\"4,227\", \",\")", 4.227),
        ("isempty(\"\")", 1.0),
        ("isempty(\"hello\")", 0.0),
        ("isempty(\"--\")", 0.0),
        ("istext(\"abc\")", 1.0),
        ("istext(\"123\")", 0.0),
        ("istext(\"\")", 1.0),
    ]);
    missing(&["getat(\"ab\", 3)", "numbervalue(\"abc\")"]);
}

/// Text in column A, numbers in B and C.
struct Sheet;

impl Host for Sheet {
    fn variable(&self, _: &str) -> Option<f64> {
        None
    }
    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        let data: [f64; 3] = match col {
            ColumnRef::Short(n) if n == "A" => [f64::NAN; 3],
            ColumnRef::Short(n) if n == "B" => [1.0, 2.0, f64::NAN],
            _ => [10.0, 20.0, 30.0],
        };
        data.get(row).copied()
    }
    fn has_column(&self, _: &ColumnRef) -> bool {
        true
    }
    fn text_cell(&self, col: &ColumnRef, row: usize) -> Option<String> {
        matches!(col, ColumnRef::Short(n) if n == "A")
            .then(|| ["Apple", "boy", "Cat"].get(row).map(|s| s.to_string()))?
    }
    fn column_has_text(&self, col: &ColumnRef) -> bool {
        matches!(col, ColumnRef::Short(n) if n == "A")
    }
}

#[test]
fn choices_over_columns_give_text_and_numbers_and_name_every_column() {
    let text = |s: &str| Value::Text(s.into());
    let run = |formula: &str| Expr::parse(formula).unwrap().eval_values(&Sheet, 3).unwrap();
    assert_eq!(
        run("switch(col(A)$, \"Apple\", \"Fruit\", \"Boy\", \"People\", \"Animal\")$"),
        [text("Fruit"), text("People"), text("Animal")],
    );
    assert_eq!(
        run("ifs(col(B) == 1, col(A)$, col(B) == 2, col(C), 1, \"none\")"),
        [text("Apple"), Value::Num(20.0), text("none")]
    );
    assert_eq!(run("ifna(col(B), col(A))"), [Value::Num(1.0), Value::Num(2.0), text("Cat")]);
    assert_eq!(run("ifna(col(A), 0)"), [text("Apple"), text("boy"), text("Cat")]);
    let words = [text("Apple"), text("boy"), text("Cat")];
    assert_eq!(run("ifna(col(A), \"u\")$"), words);
    assert_eq!(run("iferror(col(A), \"u\")$"), words);
    assert_eq!(run("ifna(ifna(col(A), \"u\"), \"v\")$"), words);
    assert_eq!(run("ifna(col(B), col(A))$"), [text("1"), text("2"), text("Cat")]);
    assert_eq!(run("ifna(col(A), \"u\")$ + \"v\""), [text("Applev"), text("boyv"), text("Catv")]);
    assert_eq!(run("isempty(col(B))"), [Value::Num(0.0), Value::Num(0.0), Value::Num(1.0)]);
    let refs = |formula: &str| Expr::parse(formula).unwrap().columns().len();
    assert_eq!(refs("ifs(col(A) > 0, col(B), 1, col(C))"), 3);
    assert_eq!(refs("switch(col(A), col(B), col(C), col(D))"), 4);
    assert_eq!(refs("iferror(col(A), col(B))"), 2);
}

/// `fixtures/calendar.tsv` was written by `fixtures/calendar.py` with Python's `datetime`.
#[test]
fn weeks_parts_and_differences_agree_with_python() {
    let table = include_str!("../fixtures/calendar.tsv");
    let mut rows = 0;
    for line in table.lines().filter(|l| !l.starts_with('#')) {
        let (formula, want) = line.split_once('\t').unwrap();
        check(&[(formula, want.parse().unwrap())]);
        rows += 1;
    }
    assert!(rows > 2000, "{rows}");
}

#[test]
fn addday_date_texts_of_a_column_and_long_chains() {
    let times = [0.9, 0.1, f64::NAN, 0.5, 0.2];
    let host = SimpleHost::new().short("A", &times);
    let got = Expr::parse("addday(col(A))").unwrap().eval_rows(&host, 5).unwrap();
    assert_eq!([got[0], got[1], got[3], got[4]], [0.9, 1.1, 1.5, 2.2]);
    assert!(got[2].is_nan());
    let run = |formula: &str| Expr::parse(formula).unwrap().eval_values(&Sheet, 3).unwrap();
    // A column of date texts is read as texts, a number column is not a date.
    assert!(run("date(col(B))").iter().all(|v| v.number().is_nan()));
    assert_eq!(run("matchbegin(col(A), \"a\")"), [Value::Num(1.0), Value::Num(-1.0), Value::Num(2.0)]);
    let pairs: Vec<String> = (0..40).map(|k| format!("x == {k}, {k}")).collect();
    let ifs = Expr::parse(&format!("ifs({})", pairs.join(", "))).unwrap();
    assert_eq!(ifs.eval(&SimpleHost::new().var("x", 39.0)).unwrap(), 39.0);
}

#[test]
fn a_date_text_that_does_not_fit_its_format_is_missing() {
    check(&[("date(\"3/5/2014\", \"MM/dd/yy\")", 2456721.0), ("date(\"3/5/2014 12:00\", \"MM/dd/yy\")", 2456721.5)]);
    check(&[("date(\"12/31/1999\", \"MM/dd/yy\") - date(1999,12,31)", 0.0)]);
    missing(&["date(\"3/5/20141\")", "date(\"3/5/201412:00\")", "date(\"3/5/2014x12\")"]);
}

#[test]
fn compact_date_and_time_formats_read_each_field_at_its_width() {
    let clock = (20.0 * 3600.0 + 50.0 * 60.0 + 25.0) / 86_400.0;
    check(&[
        ("date(\"20140305 205025\", \"yyyyMMdd HHmmss\")", 2456721.0 + clock),
        ("date(\"140305\", \"yyMMdd\")", 2456721.0),
        ("date(\"20140305\", \"yyyyMMdd HHmmss\")", 2456721.0),
        ("date(\"120000 03/05/14\", \"HHmmss MM/dd/yy\")", 2456721.5),
        ("time(\"205025\", \"HHmmss\")", clock),
        ("time(\"2050\", \"HHmm\")", (20.0 * 60.0 + 50.0) / 1440.0),
    ]);
    missing(&[
        "date(\"20140305 20\", \"yyyyMMdd HHmmss\")",
        "date(\"20140305 2050\", \"yyyyMMdd HHmmss\")",
        "date(\"201435\", \"yyyyMMdd\")",
        "time(\"2050251\", \"HHmmss\")",
        "time(\"915\", \"Hmm\")",
    ]);
}

#[test]
fn fractions_of_a_second_in_a_format() {
    let t = (8.0 * 3600.0 + 7.0 * 60.0 + 6.54) / 86_400.0;
    check(&[
        ("time(\"08:07:06.54\", \"HH:mm:ss.##\")", t),
        ("time(\"08:07:06.54\", \"HH:mm:ss.#\")", t),
        ("time(\"08:07:06\", \"HH:mm:ss.##\")", t - 0.54 / 86_400.0),
        ("time(\"10:20:30.5 AM\", \"hh:mm:ss.## tt\")", (10.0 * 3600.0 + 20.0 * 60.0 + 30.5) / 86_400.0),
        ("date(\"3/5/14 08:07:06.54\", \"MM/dd/yy HH:mm:ss.##\") - date(2014,3,5) - time(\"08:07:06.54\")", 0.0),
    ]);
}

/// The numbers measured for the display of Time and Date columns (docs/spec/workbook-model.md); `date2str` and
/// `time2str` themselves were not measured.
#[test]
fn times_are_written_as_columns_display_them() {
    texts(&[
        ("time2str(0.0004, \"HH:mm:ss\")$", "00:00:35"),
        ("time2str(0.0004, \"HH:mm\")$", "00:00"),
        ("time2str(0.0004, \"HH:mm:ss.##\")$", "00:00:34.56"),
        ("time2str(0.00068981, \"HH:mm\")$", "00:01"),
        ("time2str(0.99999999, \"HH:mm:ss\")$", "24:00:00"),
        ("time2str(0.99999999, \"HH:mm:ss.###\")$", "23:59:59.999"),
        ("time2str(0.5997454, \"HH:mm:ss.####\")$", "14:23:38.0026"),
        ("time2str(1.0625, \"HH:mm\")$", "25:30"),
        ("time2str(time(25,30,21), \"HH:mm:ss\")$", "25:30:21"),
        ("time2str(2.5, \"HH:mm:ss\")$", "60:00:00"),
        ("time2str(1000.5, \"HH:mm:ss\")$", "12:00:00"),
        ("time2str(1.0625, \"hh tt\")$", "01 AM"),
        ("time2str(1.0625, \"DDD:HH\")$", "001:01"),
        ("time2str(-1.0625, \"HH:mm\")$", "-25:30"),
        ("date2str(2461355.9999999, \"MM/dd/yyyy HH:mm:ss\")$", "11/11/2026 24:00:00"),
        ("date2str(2461355.5730440, \"MM/dd/yyyy HH:mm:ss\")$", "11/11/2026 13:45:11"),
    ]);
}

#[test]
fn switch_computes_its_value_once() {
    let run = |formula: &str| {
        let expr = Expr::parse(formula).unwrap();
        expr.eval_values_seeded(&SimpleHost::new(), 200, 7).unwrap()
    };
    for v in run("switch(int(rnd()*3), 0, \"a\", 1, \"b\", 2, \"c\")$") {
        assert!(["a", "b", "c"].map(|s| Value::Text(s.into())).contains(&v), "{v:?}");
    }
    for v in run("switch(int(rnd()*3), 0, 10, 1, 11, 2, 12)") {
        assert!((10.0..=12.0).contains(&v.number()), "{v:?}");
    }
    // Nested in the compared value, this would take 39 to the power of the depth if the value were computed again
    // for every comparison.
    let pairs: Vec<String> = (1..40).map(|k| format!("{k}, {k}")).collect();
    let mut formula = "39".to_string();
    for _ in 0..8 {
        formula = format!("switch({formula}, {})", pairs.join(", "));
    }
    check(&[(&formula, 39.0)]);
    // Texts without case, a number beside a text as it is written, `$` and a choice inside a comparison.
    check(&[("switch(\"BOY\", \"boy\", 1, 2)", 1.0), ("switch(2, \"2\", 1, 0)", 1.0)]);
    check(&[("switch(1, 1, \"x\", \"y\")$ == \"X\"", 1.0)]);
}

#[test]
fn stripleading_takes_a_number_and_a_dash() {
    texts(&[("stripleading(\"1- abc\")$", "abc"), ("stripleading(\"3-4 days\")$", "3-4 days")]);
    check(&[("istext(\"NaN\")", 1.0), ("istext(\"inf\")", 1.0), ("istext(\"infinity\")", 1.0)]);
}

#[test]
fn ifna_with_a_dollar_gives_the_text_of_a_number() {
    texts(&[("ifna(1, \"missing\")$", "1"), ("iferror(6/3, 0)$", "2"), ("ifna(1, \"missing\")$ + \"x\"", "1x")]);
}

#[test]
fn an_unquoted_time_says_to_quote_it() {
    for formula in ["time(20:50:25)", "date(28/1/1986 13:13, 2)"] {
        let error = Expr::parse(formula).unwrap_err().to_string();
        assert!(error.contains("in quotes"), "{formula}: {error}");
    }
}

/// The digits are those of OriginLab's picture of `IfNA(A/B,"missing")$`: 14 significant ones.
#[test]
fn ifna_with_a_dollar_keeps_fourteen_digits() {
    texts(&[
        ("ifna(1/0.52122, \"missing\")$", "1.9185756494379"),
        ("ifna(date(2014,3,5), \"n\")$", "2456721"),
        ("iferror(1234567, \"u\")$", "1234567"),
        ("ifna(na(), na())$", "--"),
    ]);
}

#[test]
fn a_call_that_lacks_its_parenthesis_is_not_told_to_quote_a_time() {
    for formula in ["date(2014,3,5", "date(col(A)", "time(1,2,3"] {
        let error = Expr::parse(formula).unwrap_err().to_string();
        assert!(error.contains("expected ')'"), "{formula}: {error}");
    }
    let error = Expr::parse("time(35:400:500)").unwrap_err().to_string();
    assert!(error.contains("in quotes"), "{error}");
}
