//! Statistics > Time Series Analysis (T776): Origin's options of the decomposition and the smoothing, Trend Analysis and
//! Moving Average Smoothing, clicked through their windows.

use super::*;
use argos_core::analysis::{MovingAverageSpec, SmoothInit, Tool, TrendAnalysisSpec, TrendModel};

/// The number box named `label`.
fn type_number(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    h.key_press(egui::Key::Tab);
    settle(h);
}

/// 16 growing values with a season of 4, and the window of `entry` open on them.
fn open(name: &str, entry: &str) -> Harness<'static, ArgosApp> {
    let factor = [1.2, 0.8, 1.05, 0.95];
    let mut text = String::from("t,v\n");
    for i in 0..16 {
        text.push_str(&format!("{i},{}\n", (30.0 + 5.0 * f64::from(i)) * factor[i as usize % 4]));
    }
    let mut h = start(vec![csv_file(name, "ts", &text)]);
    show_window(&mut h, "Book1 - ts.csv");
    menu_path(&mut h, &["Statistics", "Time Series Analysis", entry]);
    assert!(h.state().analysis.is_some());
    h
}

fn ok(h: &mut Harness<'static, ArgosApp>) {
    click(h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
}

fn tool(h: &Harness<'static, ArgosApp>) -> Tool {
    h.state().analysis.as_ref().unwrap().tool().unwrap()
}

#[test]
fn trend_analysis_fits_the_chosen_curve_and_forecasts() {
    let mut h = open("ts-trend", "Trend Analysis...");
    let graphs = project(&h).graphs().count();
    assert_eq!(tool(&h), Tool::TrendAnalysis(TrendAnalysisSpec::default()), "a line and no forecasts");
    assert!(!has_label(&h, "Steps to forecast"));
    for (name, model) in [("Logistic", TrendModel::Logistic), ("Quadratic", TrendModel::Quadratic)] {
        click(&mut h, name);
        assert!(matches!(tool(&h), Tool::TrendAnalysis(s) if s.model == model), "{name}");
    }
    click(&mut h, "Exponential growth");
    click(&mut h, "Forecast");
    type_number(&mut h, "Steps to forecast", "5");
    ok(&mut h);
    let (sheet, forecast) = result_column(&h, "Forecast");
    assert!(sheet.starts_with("TrendAnalysis"), "{sheet}");
    assert_eq!(forecast.len(), 5);
    let (_, value) = result_column(&h, "Value");
    assert!(value.len() == 5 && value[1] > 1.0, "B0, B1, MAPE, MAD, MSD: {value:?}");
    let ratio = forecast[4] / forecast[3];
    assert!((ratio - value[1]).abs() < 1e-12, "each forecast is B1 times the last: {forecast:?}");
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Trend analysis"));
}

#[test]
fn moving_average_smoothing_has_its_length_centre_forecasts_and_curve() {
    let mut h = open("ts-moving", "Moving Average Smoothing...");
    assert_eq!(tool(&h), Tool::MovingAverage(MovingAverageSpec::default()));
    type_number(&mut h, "Moving average length", "4");
    click(&mut h, "Centre");
    click(&mut h, "Forecast");
    type_number(&mut h, "Steps to forecast", "3");
    click(&mut h, "Draw the one-step forecasts instead of the averages");
    ok(&mut h);
    let (sheet, smoothed) = result_column(&h, "Smoothed");
    assert!(sheet.starts_with("MASmooth"), "{sheet}");
    assert!(smoothed[1].is_nan() && smoothed[2].is_finite(), "centred: {smoothed:?}");
    let (_, y) = result_column(&h, "v");
    let last = y[12..].iter().sum::<f64>() / 4.0;
    let (_, forecast) = result_column(&h, "Forecast");
    let (_, upper) = result_column(&h, "Upper 95%");
    assert!(forecast.len() == 3 && forecast.iter().all(|f| (f - last).abs() < 1e-12), "{forecast:?}");
    assert!(upper[0] > last);
    let plots = &project(&h).graphs().last().unwrap().layers[0].plots;
    assert_eq!((plots.len(), plots[1].label.as_deref()), (5, Some("Fit")));
    assert_eq!(h.state().doc.undo_label(), Some("Moving average smoothing"));
}

#[test]
fn the_decomposition_takes_origins_components_and_forecasts() {
    let mut h = open("ts-decompose", "Seasonal Decomposition...");
    h.state_mut().analysis.as_mut().unwrap().set_decompose_period(4);
    settle(&mut h);
    click(&mut h, "Multiplicative");
    click(&mut h, "Forecast");
    type_number(&mut h, "Steps to forecast", "4");
    // The classical method and STL have neither components nor forecasts.
    click(&mut h, "Moving average, means per season");
    assert!(!has_label(&h, "Components") && !has_label(&h, "Steps to forecast"));
    click(&mut h, "Trend line, medians per season");
    click(&mut h, "Seasonal only");
    assert!(matches!(tool(&h), Tool::Decompose(s) if s.seasonal_only && s.horizon == 4));
    click(&mut h, "Trend plus seasonal");
    ok(&mut h);
    let (_, index) = result_column(&h, "Seasonal index");
    assert_eq!(index.len(), 4);
    assert!((index.iter().sum::<f64>() - 4.0).abs() < 1e-12 && index[0] > index[1], "{index:?}");
    let (_, forecast) = result_column(&h, "Forecast");
    assert!(forecast.len() == 4 && forecast[0] > forecast[1], "the season goes on: {forecast:?}");
    let panels: Vec<usize> = project(&h).graphs().map(|g| g.layers.len()).collect();
    // The season graph has its seasonal index and percent variation and, since T776, the box charts by season of the
    // detrended data and of the residuals: four panels.
    assert_eq!(panels[panels.len() - 3..], [1, 4, 4], "decomposition, components, season");
    // One undo step takes everything away again.
    menu(&mut h, "Edit", "Undo Seasonal decomposition");
    assert_eq!(project(&h).graphs().count(), panels.len() - 3);
}

#[test]
fn exponential_smoothing_takes_origins_initial_states_and_arima_constants() {
    let mut h = open("ts-smooth", "Exponential Smoothing Forecast...");
    click(&mut h, "Regression on time (simple: the mean)");
    click(&mut h, "Number of points to initialize");
    assert!(matches!(tool(&h), Tool::ExpSmooth(s) if s.init == SmoothInit::FirstPoints(6)), "as Origin's window");
    type_number(&mut h, "Points", "5");
    click(&mut h, "Constants of the optimal ARIMA model (otherwise least squares)");
    click(&mut h, "Draw the smoothed values instead of the one-step forecasts");
    let Tool::ExpSmooth(s) = tool(&h) else { panic!("the smoothing tool") };
    assert!(s.init == SmoothInit::FirstPoints(5) && s.arima_constants && s.plot_smoothed, "{s:?}");
    ok(&mut h);
    let (_, mape) = result_column(&h, "MAPE");
    assert!(mape[0] > 0.0, "{mape:?}");
    let (_, smoothed) = result_column(&h, "Smoothed");
    assert_eq!(smoothed.len(), 16);
    let plots = &project(&h).graphs().last().unwrap().layers[0].plots;
    assert_eq!(plots[1].label.as_deref(), Some("Smoothed"));
}

/// Statistics > Time Series Analysis > Stationarity Tests (T372): the Phillips-Perron tick adds its row to the table.
#[test]
fn the_stationarity_window_ticks_phillips_perron_and_adds_its_row() {
    let mut text = String::from("t,walk\n");
    let (mut st, mut y) = (7u64, 0.0);
    for i in 0..150 {
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        y += (st >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        text.push_str(&format!("{i},{y}\n"));
    }
    let mut h = start(vec![csv_file("stationarity-pp", "ts", &text)]);
    show_window(&mut h, "Book1 - ts.csv");
    menu_path(&mut h, &["Statistics", "Time Series Analysis", "Stationarity Tests (ADF, KPSS)..."]);
    click(&mut h, "Phillips-Perron test");
    let Tool::Stationarity(s) = tool(&h) else { panic!("the stationarity tool") };
    assert!(s.pp && s.pp_lags.is_none(), "{s:?}");
    ok(&mut h);
    // ADF, KPSS and Phillips-Perron rows for the one series.
    let (_, crit) = result_column(&h, "Critical 5%");
    assert_eq!(crit.len(), 3, "{crit:?}");
    assert!(crit[2] < -2.8, "{crit:?}");
}
