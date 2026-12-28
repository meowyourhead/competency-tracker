//! Smoke tests for the app shell, driven headlessly with egui_kittest.

use std::time::Instant;

use competency_tracker::dates::{fmt_date, now_ts};
use competency_tracker::model::{AssignState, Assignment, Record, Staff, StaffStatus, TestSystem};
use competency_tracker::session::Session;
use competency_tracker::snapshot::DataDir;
use competency_tracker::ui::app::TrackerApp;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

fn harness(app: TrackerApp) -> Harness<'static, TrackerApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_theme(egui::Theme::Light)
        .build_ui_state(|ui, app: &mut TrackerApp| app.show_root(ui), app)
}

#[cfg(debug_assertions)]
fn admin_app(s: Session) -> TrackerApp {
    TrackerApp::new_for_admin_test(s)
}

#[cfg(not(debug_assertions))]
fn admin_app(mut s: Session) -> TrackerApp {
    assert!(s.unlock_admin(&std::env::var("TRACKER_TEST_PASSWORD").unwrap()));
    TrackerApp::new_for_test(s)
}

fn session(dir: &tempfile::TempDir, pid: u32) -> Session {
    let data_dir = DataDir {
        root: dir.path().join("CompetencyData"),
    };
    Session::open(data_dir, "tester", "pc", pid, now_ts(), Instant::now()).unwrap()
}

#[test]
fn shows_sidebar_nav() {
    let dir = tempfile::tempdir().unwrap();
    let h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    for label in ["Summary", "Sections", "Personnel", "History", "Settings"] {
        h.get_by_role_and_label(egui::accesskit::Role::Button, label);
    }
    assert!(h.query_by_label("Competency Tracker").is_none());
}

#[test]
fn viewer_banner_when_lock_held() {
    let dir = tempfile::tempdir().unwrap();
    // Another process (pid 999) takes the edit lock first.
    let other = {
        let data_dir = DataDir {
            root: dir.path().join("CompetencyData"),
        };
        Session::open(data_dir, "agnes", "pc2", 999, now_ts(), Instant::now()).unwrap()
    };
    assert!(other.is_editing());
    let h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    h.get_by_label_contains("agnes is editing");
}

#[test]
fn failed_save_on_close_cancels_and_offers_retry() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    assert!(s.is_editing());
    s.mutate(now_ts(), |d, _| d.settings.due_soon_days = 45)
        .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    // Make saving impossible: replace the snapshots folder with a file.
    let snaps = dir.path().join("CompetencyData").join("snapshots");
    std::fs::remove_dir_all(&snaps).unwrap();
    std::fs::write(&snaps, b"not a folder").unwrap();

    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    let commands = &h.output().viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(commands
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::CancelClose)));
    h.run();
    h.get_by_label_contains("Couldn't save your changes:");
    h.get_by_label("Retry");
    h.get_by_label("Quit anyway");
    assert!(
        h.state().session().is_editing(),
        "edits and lock are kept until the user decides"
    );
}

#[test]
fn failed_save_on_close_with_nothing_unsaved_just_closes() {
    let dir = tempfile::tempdir().unwrap();
    let s = session(&dir, 1);
    assert!(s.is_editing());
    let mut h = harness(TrackerApp::new_for_test(s));
    let snaps = dir.path().join("CompetencyData").join("snapshots");
    std::fs::remove_dir_all(&snaps).unwrap();
    std::fs::write(&snaps, b"not a folder").unwrap();

    close_window(&mut h);
    assert!(!root_commands(&h)
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::CancelClose)));
    assert!(!h.state().session().is_editing());
    assert!(
        !dir.path().join("CompetencyData").join("edit.lock").exists(),
        "lock released"
    );
}

fn close_window(h: &mut Harness<'static, TrackerApp>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
}

fn root_commands(h: &Harness<'static, TrackerApp>) -> Vec<egui::ViewportCommand> {
    h.output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|v| v.commands.clone())
        .unwrap_or_default()
}

#[test]
fn close_after_lock_lost_shows_conflict_then_closes() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| d.settings.due_soon_days = 45)
        .unwrap();
    // Another process takes over the lock while our edits are unsaved.
    let data_dir = DataDir {
        root: dir.path().join("CompetencyData"),
    };
    std::fs::remove_file(data_dir.lock_path()).unwrap();
    let other = Session::open(data_dir, "agnes", "pc2", 999, now_ts(), Instant::now()).unwrap();
    assert!(other.is_editing());

    let mut h = harness(TrackerApp::new_for_test(s));
    close_window(&mut h);
    assert!(root_commands(&h)
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::CancelClose)));
    h.run();
    h.get_by_label_contains("Someone else took over editing. Your changes were saved to");
    h.get_by_label("Close").click();
    h.step();
    assert!(root_commands(&h)
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Close)));
}

#[test]
fn theme_toggle_switches_dark() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    assert!(!h.ctx.global_style().visuals.dark_mode);
    h.get_by_label("Switch to dark mode").click();
    h.run();
    assert!(h.ctx.global_style().visuals.dark_mode);
    assert!(h.query_by_label("Switch to light mode").is_some());
}

fn staff(id: &str, name: &str, title: &str, test_id: &str) -> Staff {
    let since = now_ts().date_naive() - chrono::Days::new(400);
    Staff {
        id: id.into(),
        name: name.into(),
        title: title.into(),
        joined: None,
        status: StaffStatus::Active,
        assignments: [(
            test_id.to_string(),
            Assignment {
                state: AssignState::Assigned,
                since,
            },
        )]
        .into(),
    }
}

/// Initial stage completed `days_ago`; the Semi-annual stage is due 6 months later.
fn initial(staff_id: &str, test_id: &str, days_ago: u64) -> Record {
    Record {
        id: format!("r-{staff_id}-{test_id}"),
        staff_id: staff_id.into(),
        test_id: test_id.into(),
        stage_index: 0,
        stage_label: "Initial".into(),
        completed_on: now_ts().date_naive() - chrono::Days::new(days_ago),
        comment: String::new(),
        by: "tester".into(),
        at: now_ts(),
        imported: false,
        unconfirmed: false,
    }
}

/// Chemistry: Cobas, Architect. Agnes (Cobas) is overdue; Bram (Architect) is on track.
fn seeded(dir: &tempfile::TempDir, agnes_days_ago: u64) -> Harness<'static, TrackerApp> {
    let mut s = session(dir, 1);
    s.mutate(now_ts(), |d, _| {
        let test = |id: &str, name: &str, order| TestSystem {
            id: id.into(),
            name: name.into(),
            order,
            retired: false,
            rule_id: None,
        };
        d.sections[0].tests = vec![test("t-cobas", "Cobas", 0), test("t-arch", "Architect", 1)];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
        d.staff
            .push(staff("p-bram", "Bram", "Senior MLT", "t-arch"));
        d.records
            .push(initial("p-agnes", "t-cobas", agnes_days_ago));
        d.records.push(initial("p-bram", "t-arch", 30));
    })
    .unwrap();
    let mut h = harness(admin_app(s));
    h.run();
    h
}

#[test]
fn summary_shows_figures_and_action_row() {
    let dir = tempfile::tempdir().unwrap();
    let h = seeded(&dir, 365);
    h.get_by_label("Staff 2");
    h.get_by_label("Assessments current 50%");
    h.get_by_label("Outstanding 1");
    h.get_by_label("Overdue 1");
    h.get_by_label("Due soon 0");
    h.get_by_label("Overdue (1)");
    h.get_by_label("Agnes \u{b7} Cobas");
    // The register lists both people.
    button(&h, "Agnes");
    button(&h, "Bram");
}

#[test]
fn summary_status_figure_filters_and_toggles_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    h.get_by_label("Overdue 1").click();
    h.run();
    assert!(
        h.query_by_label("Bram").is_none(),
        "only people with overdue assessments are listed"
    );
    button(&h, "Agnes");
    h.get_by_label("Staff 1");
    h.get_by_label("Overdue 1").click();
    h.run();
    assert!(
        h.query_by_label("Bram").is_some(),
        "a second click shows everyone again"
    );
}

#[cfg(windows)]
#[test]
fn current_windows_user_can_opt_in_to_admin_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Admins");
    button(&h, "Add current user as admin").click();
    h.run();
    button(&h, "Remove my automatic admin access");
    button(&h, "Stop editing").click();
    h.run();
    drop(h);
    let reopened = session(&dir, 2);
    assert!(reopened.is_editing());
    assert!(reopened.is_admin());
}

#[test]
fn staff_and_status_filters_work_in_sections_and_all() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Sections").click();
    h.run();
    h.get_by_label_contains("Staff member  ").click();
    h.run();
    h.query_all_by_label("Agnes").last().unwrap().click();
    h.run();
    h.get_by_label_contains("Staff member: Agnes");
    assert!(h.query_by_label("Bram \u{b7} Architect").is_none());
    button(&h, "All").click();
    h.run();
    h.get_by_label_contains("Status  ").click();
    h.run();
    h.get_by_label("Up to date").click();
    h.run();
    h.get_by_label("No matches");
    button(&h, "Clear filters").click();
    h.run();
    h.get_by_label("Bram \u{b7} Architect");
}

#[test]
fn summary_tokens_filter_and_section_rows_navigate() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    assert!(h.query_by_label("Clear filters").is_none());
    button(&h, "Chemistry").click();
    h.run();
    h.get_by_label("Clear filters");
    button(&h, "All").click();
    h.run();
    assert!(h.query_by_label("Clear filters").is_none());
    h.get_by_label("Chemistry 50% current").click();
    h.run();
    button(&h, "All");
    button(&h, "Chemistry").click_secondary();
    h.run();
    button(&h, "Edit section").click();
    h.run();
    h.get_by_label("Edit section");
    button(&h, "Cancel").click();
    h.run();
    button(&h, "Chemistry");
}

#[test]
fn summary_row_click_opens_detail() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    assert!(h.query_by_label("Close panel").is_none());
    h.get_by_label("Agnes \u{b7} Cobas").click();
    h.run();
    h.get_by_label("Close panel");
}

#[test]
fn summary_register_name_opens_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    h.get_by_label("Bram").click();
    h.run();
    h.get_by_label("\u{2190} All staff");
    h.get_by_label("Architect");
}

#[test]
fn summary_empty_states() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    h.run();
    h.get_by_label_contains("No data yet");

    let dir = tempfile::tempdir().unwrap();
    let h = seeded(&dir, 30); // both on track
    h.get_by_label("Nothing is overdue.");
    assert!(h.query_by_label("Agnes \u{b7} Cobas").is_none());
}

#[test]
fn fonts_register_serif_and_medium_and_headings_render() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    // Fonts installed on the first pass take effect on the next one.
    h.run();
    h.step();
    let families: Vec<egui::FontFamily> = h
        .ctx
        .fonts(|f| f.definitions().families.keys().cloned().collect());
    for name in ["serif", "serif-text", "medium"] {
        assert!(
            families.contains(&egui::FontFamily::Name(name.into())),
            "missing family {name}"
        );
    }
    let regular = h
        .ctx
        .fonts(|f| f.definitions().families[&egui::FontFamily::Proportional][0].clone());
    assert_eq!(regular, "Inter-Regular");
    h.ctx.fonts(|f| {
        let defs = f.definitions();
        for family in ["serif", "serif-text"] {
            let chain = &defs.families[&egui::FontFamily::Name(family.into())];
            let expected = if cfg!(debug_assertions)
                && std::path::Path::new("tiempos-font-family.zip").exists()
            {
                "TestTiempos"
            } else {
                "SourceSerif4"
            };
            assert!(chain[0].starts_with(expected));
            assert!(chain.iter().any(|face| face.starts_with("SourceSerif4")));
        }
    });
    // Pages carry no title of their own: the sidebar names them.
    assert_eq!(h.query_all_by_label("Summary").count(), 1);
}

#[test]
fn window_buttons_replace_the_title_bar() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    button(&h, "Minimize").click();
    h.step();
    assert!(root_commands(&h)
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Minimized(true))));
    button(&h, "Maximize").click();
    h.step();
    assert!(root_commands(&h)
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Maximized(true))));
    button(&h, "Close window").click();
    h.step();
    assert!(root_commands(&h)
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Close)));
}

#[test]
fn title_bar_shows_presence_and_toggles_editing_in_both_sidebar_widths() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    h.run();
    h.get_by_label("tester \u{b7} Editing");
    // No idle timer is shown any more.
    assert!(h.query_by_label_contains("Editing stops in").is_none());
    button(&h, "Collapse sidebar").click();
    h.run();
    // The controls live in the title bar, so collapsing changes nothing.
    h.get_by_label("Switch to dark mode");
    button(&h, "Stop editing").click();
    h.run();
    assert!(!h.state().session().is_editing());
    h.get_by_label("tester \u{b7} Viewing");
    button(&h, "Start editing").click();
    h.run();
    assert!(h.state().session().is_editing());
}

#[test]
fn merge_two_people_keeps_both_competencies() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_personnel(&mut h);
    tick(&mut h, 0); // the header box: both
    h.get_by_label("2 people selected");
    button(&h, "Merge").click();
    h.run();
    h.get_by_label("Merge 2 people");
    h.get_by_label("Keep Bram").click();
    h.run();
    button(&h, "Merge into Bram").click();
    h.run();
    let data = h.state().session().data();
    assert_eq!(data.staff.len(), 1);
    let bram = &data.staff[0];
    assert_eq!(bram.name, "Bram");
    assert!(bram.assignments.contains_key("t-cobas"));
    assert!(bram.assignments.contains_key("t-arch"));
    assert_eq!(
        data.records
            .iter()
            .filter(|r| r.staff_id == "p-bram")
            .count(),
        2
    );
    assert!(h.query_by_label("Merge 2 people").is_none());
}

#[test]
fn all_sections_is_one_table_grouped_by_section() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        let test = |id: &str, name: &str| TestSystem {
            id: id.into(),
            name: name.into(),
            order: 0,
            retired: false,
            rule_id: None,
        };
        d.sections[0].tests = vec![test("t-cobas", "Cobas")];
        d.sections[1].tests = vec![test("t-sysmex", "Sysmex")];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
        d.staff.push(staff("p-bram", "Bram", "MLT", "t-sysmex"));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "Sections").click();
    h.run();
    button(&h, "All").click();
    h.run();
    // One table: both sections' columns, one row per person.
    h.get_by_label("Agnes \u{b7} Cobas");
    h.get_by_label("Bram \u{b7} Sysmex");
    // Each person also has a cell under the other section's test.
    h.get_by_label("Agnes \u{b7} Sysmex");
    h.get_by_label("Bram \u{b7} Cobas");
}

#[test]
fn summary_register_search_narrows_people() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 30); // both on track
    summary_search(&h).click();
    h.run();
    summary_search(&h).type_text("Agnes");
    h.run();
    h.get_by_label("Agnes");
    assert!(h.query_by_label("Bram").is_none());
}

#[test]
fn summary_search_with_no_match_shows_no_matches() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 30);
    summary_search(&h).click();
    h.run();
    summary_search(&h).type_text("zzzz");
    h.run();
    h.get_by_label("No matches");
}

#[test]
fn summary_no_data_state_reads_full_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    h.run();
    h.get_by_label("No data yet \u{2014} import your Excel tracker from Settings");
}

/// Goes to Sections (Chemistry is first) and clicks the grid cell named `cell`.
fn open_cell(h: &mut Harness<'static, TrackerApp>, cell: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Sections")
        .click();
    h.run();
    h.get_by_label(cell).click();
    h.run();
}

#[test]
fn grid_shows_pill_and_opens_detail() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Sections")
        .click();
    h.run();
    let done = now_ts().date_naive() - chrono::Days::new(365);
    let due = fmt_date(done.checked_add_months(chrono::Months::new(6)).unwrap());
    assert!(h.query_by_label("Bram \u{b7} Architect").is_some());
    assert!(h.query_by_label("Close panel").is_none());
    let chemistry = h.query_all_by_label("Chemistry").count();
    h.get_by_label("Agnes \u{b7} Cobas").click();
    h.run();
    h.get_by_label("Close panel");
    // The panel's subtitle names the test, with its section as a chip.
    assert_eq!(h.query_all_by_label("Chemistry").count(), chemistry + 1);
    // The cell's pill and stage, as the panel shows them.
    h.get_by_label(&due);
    h.get_by_label("for Semi-annual");
}

/// Agnes has six Cobas completions, one stage a year apart.
fn six_completions(dir: &tempfile::TempDir) -> (Harness<'static, TrackerApp>, Vec<String>) {
    let mut s = session(dir, 1);
    let labels = [
        "Initial",
        "Semi-annual",
        "1st Annual",
        "2nd Annual",
        "3rd Annual",
        "4th Annual",
    ];
    let today = now_ts().date_naive();
    let lines: Vec<String> = (0..6u64)
        .map(|i| {
            // Each history entry's details toggle names its stage and date.
            format!(
                "Show details of {}, {}",
                labels[i as usize],
                fmt_date(today - chrono::Days::new(2200 - i * 365))
            )
        })
        .collect();
    s.mutate(now_ts(), |d, _| {
        d.sections[0].tests = vec![TestSystem {
            id: "t-cobas".into(),
            name: "Cobas".into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
        for i in 0..6u64 {
            let mut r = initial("p-agnes", "t-cobas", 2200 - i * 365);
            r.id = format!("r-{i}");
            r.stage_index = i as u32;
            r.stage_label = labels[i as usize].into();
            d.records.push(r);
        }
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    (h, lines)
}

#[test]
fn refresh_selects_earlier_completion_and_target() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = six_completions(&dir);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    button(
        &h,
        &format!(
            "{}  Refresh dates",
            egui_phosphor::regular::ARROWS_CLOCKWISE
        ),
    )
    .click();
    h.run();
    h.get_by_value(&format!(
        "4th Annual - {}",
        fmt_date(h.state().session().data().records[5].completed_on)
    ))
    .click();
    h.run();
    h.get_by_label_contains("3rd Annual - ").click();
    h.run();
    h.get_by_value("5th Annual (+12 months)").click();
    h.run();
    h.get_by_label("6th Annual (+12 months)").click();
    h.run();
    let expected = h.state().session().data().records[4].completed_on + chrono::Months::new(12);
    h.get_by_label(&format!("New: 6th Annual due {}", fmt_date(expected)));
    button(&h, "Apply date").click();
    h.run();
    let d = h.state().session().data();
    assert_eq!(d.records.len(), 6);
    assert_eq!(d.due_overrides[0].due_on, expected);
    h.get_by_label("for 6th Annual");
}

#[test]
fn detail_shows_four_then_more() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, lines) = six_completions(&dir);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    for line in &lines[2..] {
        h.get_by_label(line);
    }
    for line in &lines[..2] {
        assert!(
            h.query_by_label(line).is_none(),
            "{line} is hidden at first"
        );
    }
    h.get_by_label("Show 2 older entries").click();
    h.run();
    // Oldest at the top, down to the latest.
    let tops: Vec<f32> = lines
        .iter()
        .map(|line| h.get_by_label(line).rect().top())
        .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    assert!(h.query_by_label("Show 2 older entries").is_none());
}

/// Every annual has its own line: six completions and one pending annual.
#[test]
fn completed_view_gives_every_annual_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = six_completions(&dir);
    button(&h, "Sections").click();
    h.run();
    let due_h = h.get_by_label("Agnes \u{b7} Cobas").rect().height();
    button(&h, "Completed").click();
    h.run();
    let h2 = h.get_by_label("Agnes \u{b7} Cobas").rect().height();
    assert!(due_h < 50.0 && h2 >= 7.0 * 20.0, "{due_h} {h2}");
}

#[test]
fn section_rows_follow_the_default_order_and_the_sort() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        d.sections[0].tests = vec![TestSystem {
            id: "t-cobas".into(),
            name: "Cobas".into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        for (id, name) in [("p-a", "Amy"), ("p-b", "Bo"), ("p-c", "Cy"), ("p-z", "Al")] {
            d.staff.push(staff(id, name, "MLT", "t-cobas"));
        }
        d.records.push(initial("p-b", "t-cobas", 300));
        // As in the workbook; Al was added in the app.
        d.sections[0].staff_order = vec!["p-c".into(), "p-a".into(), "p-b".into()];
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "Sections").click();
    h.run();
    let order = |h: &Harness<'static, TrackerApp>| {
        let mut v: Vec<(f32, &str)> = ["Amy", "Bo", "Cy", "Al"]
            .into_iter()
            .map(|n| {
                let cell = format!("{n} \u{b7} Cobas");
                (h.get_by_label(&cell).rect().top(), n)
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, n)| n).collect::<Vec<_>>()
    };
    let pick = |h: &mut Harness<'static, TrackerApp>, label: &str| {
        h.get_by_label_contains("Sort: ").click();
        h.run();
        button(h, label).click();
        h.run();
    };
    assert_eq!(order(&h), ["Cy", "Amy", "Bo", "Al"]);
    pick(&mut h, "Name A\u{2013}Z");
    assert_eq!(order(&h), ["Al", "Amy", "Bo", "Cy"]);
    pick(&mut h, "Name Z\u{2013}A");
    assert_eq!(order(&h), ["Cy", "Bo", "Amy", "Al"]);
    pick(&mut h, "Due date");
    assert_eq!(order(&h)[0], "Bo");
    // A column sorts too; picking an order undoes that.
    button(&h, "Cobas").click();
    h.run();
    pick(&mut h, "Default order");
    assert_eq!(order(&h), ["Cy", "Amy", "Bo", "Al"]);
}

#[test]
fn back_and_forward_retrace_the_pages() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    let back = |h: &mut Harness<'static, TrackerApp>| {
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowLeft);
        h.run();
    };
    // Nowhere to go yet.
    back(&mut h);
    h.get_by_label("Staff 2");
    button(&h, "Open Chemistry in Sections").click();
    h.run();
    button(&h, "Haematology").click();
    h.run();
    button(&h, "Settings").click();
    h.run();
    back(&mut h);
    h.get_by_label("No test systems"); // Haematology has none
    back(&mut h);
    h.get_by_label("Agnes \u{b7} Cobas");
    back(&mut h);
    h.get_by_label("Staff 2");
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowRight);
    h.run();
    h.get_by_label("Agnes \u{b7} Cobas");
    // The keyboard does the same.
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowRight);
    h.run();
    h.get_by_label("No test systems");
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowLeft);
    h.run();
    // Back also closes the panel it opened after.
    h.get_by_label("Agnes \u{b7} Cobas").click();
    h.run();
    h.get_by_label("Close panel");
    back(&mut h);
    assert!(h.query_by_label("Close panel").is_none());
    h.get_by_label("Agnes \u{b7} Cobas");
    // Going somewhere new drops what was ahead.
    button(&h, "Personnel").click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowRight);
    h.run();
    assert!(h.query_by_label("No test systems").is_none());
    assert!(h.query_by_label("Close panel").is_none());
}

#[test]
fn title_search_preserves_compact_mode() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 30);
    assert!(!has_button(&h, "Back") && !has_button(&h, "Forward"));
    assert!(button(&h, "All").rect().top() < 44.);
    button(&h, "Collapse sidebar").click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run();
    h.event(egui::Event::Text("zzzzzz".into()));
    h.run();
    h.get_by_label("No matches");
    let search = h
        .query_all_by_value("zzzzzz")
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput)
        .unwrap()
        .rect();
    assert!(search.bottom() <= 44.);
    assert!(search.right() <= button(&h, "Stop editing").rect().left());
    h.key_press(egui::Key::Escape);
    h.run();
    button(&h, "Expand sidebar");
}

#[test]
fn summary_section_button_opens_the_section() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Open Chemistry in Sections").click();
    h.run();
    h.get_by_label("Agnes \u{b7} Cobas");
    h.get_by_label_contains("Sort: ");
    assert!(
        h.query_by_label("Clear filters").is_none(),
        "the row underneath wasn't clicked"
    );
}

#[test]
fn history_hides_who_recorded_an_entry_until_opened() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, lines) = six_completions(&dir);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    assert!(h.query_by_label_contains("Recorded by").is_none());
    h.get_by_label(&lines[5]).click();
    h.run();
    h.get_by_label_contains("Recorded by tester on");
    // Editing actions live in the opened entry too.
    assert!(h.query_by_label_contains("  Edit").is_some());
    assert!(h.query_by_label_contains("  Delete").is_some());
    let hide = lines[5].replacen("Show", "Hide", 1);
    h.get_by_label(&hide).click();
    h.run();
    assert!(h.query_by_label_contains("Recorded by").is_none());
}

#[test]
fn editing_an_entry_opens_its_form_in_the_entry() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, lines) = six_completions(&dir);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    h.get_by_label(&lines[5]).click();
    h.run();
    h.get_by_label_contains("  Edit").click();
    h.run();
    h.get_by_label("Edit entry");
    // The form sits below the entry's own details, not at the top.
    let form_y = h.get_by_label("Edit entry").rect().top();
    let by_y = h.get_by_label_contains("Recorded by").rect().top();
    let mark_y = button(&h, "Mark complete").rect().top();
    assert!(form_y > by_y && form_y > mark_y);
}

#[test]
fn display_scale_changes_zoom() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    h.run();
    button(&h, "Settings").click();
    h.run();
    h.get_by_label("General").click();
    h.run();
    h.get_by_label("120%").click();
    h.run();
    assert!((h.ctx.zoom_factor() - 1.2).abs() < 0.001);
    h.get_by_label("100%").click();
    h.run();
    assert!((h.ctx.zoom_factor() - 1.0).abs() < 0.001);
}

#[test]
fn mark_complete_disabled_when_viewing() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        d.sections[0].tests = vec![TestSystem {
            id: "t-cobas".into(),
            name: "Cobas".into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
    })
    .unwrap();
    s.stop_editing(now_ts()).unwrap();
    assert!(!s.is_editing());
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    let button = h.get_by_role_and_label(egui::accesskit::Role::Button, "Mark complete");
    assert!(button.accesskit_node().is_disabled());
}

#[test]
fn mark_complete_adds_record() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    let before = h.state().session().data().records.len();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Mark complete")
        .click();
    h.run();
    let comment = h
        .query_all_by_role(egui::accesskit::Role::MultilineTextInput)
        .next()
        .expect("comment box");
    comment.click();
    h.run();
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput)
        .next()
        .unwrap()
        .type_text("Bench 2");
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Save")
        .click();
    h.run();
    let records = &h.state().session().data().records;
    assert_eq!(records.len(), before + 1);
    let added = records.last().unwrap();
    assert_eq!(
        (added.by.as_str(), added.stage_index, added.comment.as_str()),
        ("tester", 1, "Bench 2")
    );
    assert_eq!(added.completed_on, now_ts().date_naive());
}

fn button<'a>(h: &'a Harness<'static, TrackerApp>, label: &'a str) -> egui_kittest::Node<'a> {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label)
}

fn has_button(h: &Harness<'static, TrackerApp>, label: &str) -> bool {
    h.query_by_role_and_label(egui::accesskit::Role::Button, label)
        .is_some()
}

#[test]
fn unassign_closes_open_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    let menu = button(&h, "Unassign from test").rect();
    let close = button(&h, "Close panel").rect();
    assert!(
        menu.right() <= close.left() && menu.bottom() < button(&h, "Mark complete").rect().top()
    );
    assert!(h
        .query_all_by_label("Agnes")
        .any(|n| n.rect().right() <= menu.left() && n.rect().y_range().contains(menu.center().y)));
    button(&h, "Mark complete").click();
    h.run();
    assert!(has_button(&h, "Save"));
    h.get_by_label_contains("Unassign from test").click();
    h.run();
    button(&h, "Unassign").click();
    h.run();
    let agnes = h
        .state()
        .session()
        .data()
        .staff
        .iter()
        .find(|s| s.id == "p-agnes")
        .unwrap()
        .clone();
    assert!(!agnes.assignments.contains_key("t-cobas"));
    assert!(!has_button(&h, "Save"), "the Mark complete form is gone");
}

#[test]
fn stopping_editing_clears_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    button(&h, "Mark complete").click();
    h.run();
    assert!(has_button(&h, "Save"));
    button(&h, "Stop editing").click();
    h.run();
    assert!(!h.state().session().is_editing());
    assert!(!has_button(&h, "Save"));
}

#[test]
fn skip_stage_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    button(&h, "Skip stage").click();
    h.run();
    assert!(
        h.state().session().data().skipped.is_empty(),
        "nothing happens before confirming"
    );
    h.get_by_label("Skip Semi-annual?");
    button(&h, "Skip").click();
    h.run();
    let skipped = &h.state().session().data().skipped;
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].stage_index, 1);
    h.get_by_label("Pending - not completed");
    h.get_by_label_contains("Next due ");
    assert!(h.query_by_label("Skipped").is_none());
}

#[test]
fn clear_due_date_needs_an_override() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    button(&h, "Set due date").click();
    h.run();
    assert!(
        button(&h, "Clear").accesskit_node().is_disabled(),
        "rule-based due date: nothing to clear"
    );
    button(&h, "Set").click();
    h.run();
    assert_eq!(h.state().session().data().due_overrides.len(), 1);
    button(&h, "Set due date").click();
    h.run();
    assert!(!button(&h, "Clear").accesskit_node().is_disabled());
    button(&h, "Cancel").click();
    h.run();
    button(
        &h,
        &format!(
            "{}  Refresh dates",
            egui_phosphor::regular::ARROWS_CLOCKWISE
        ),
    )
    .click();
    h.run();
    assert_eq!(h.state().session().data().due_overrides.len(), 1);
    button(&h, "Apply date").click();
    h.run();
    assert!(h.state().session().data().due_overrides.is_empty());
    assert_eq!(h.state().session().data().records.len(), 2);
}

#[test]
fn escape_with_menu_open_keeps_panel() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    h.get_by_label_contains("Unassign from test").click();
    h.run();
    assert!(has_button(&h, "Unassign"));
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(
        h.query_by_label("Close panel").is_some(),
        "Esc closed the menu, not the panel"
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_by_label("Close panel").is_none());
}

#[test]
fn reopening_same_pair_starts_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = six_completions(&dir);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    h.get_by_label("Show 2 older entries").click();
    h.run();
    assert!(h.query_by_label("Show 2 older entries").is_none());
    h.get_by_label("Close panel").click();
    h.run();
    h.get_by_label("Agnes \u{b7} Cobas").click();
    h.run();
    h.get_by_label("Show 2 older entries");
}

#[test]
fn picking_a_section_draws_its_grid_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        d.sections[1].tests = vec![TestSystem {
            id: "t-ruby".into(),
            name: "Ruby".into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        d.staff.push(staff("p-cara", "Cara", "MLT", "t-ruby"));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "Sections").click();
    h.run();
    button(&h, "Haematology").click();
    h.step();
    assert!(
        h.query_by_label("Cara \u{b7} Ruby").is_some(),
        "grid drawn in the same frame"
    );
}

#[test]
fn wheel_over_names_scrolls_grid() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        d.sections[0].tests = vec![TestSystem {
            id: "t-cobas".into(),
            name: "Cobas".into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        for i in 0..40 {
            d.staff.push(staff(
                &format!("p-{i:02}"),
                &format!("P{i:02}"),
                "MLT",
                "t-cobas",
            ));
        }
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "Sections").click();
    h.run();
    assert!(
        h.query_by_label("P39 \u{b7} Cobas").is_none(),
        "last row starts out of view"
    );
    let first = h.get_by_label("P00 \u{b7} Cobas").rect();
    let over_names = egui::pos2(first.left() - 80.0, first.center().y);
    for _ in 0..6 {
        h.event(egui::Event::PointerMoved(over_names));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -2000.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        // Smooth scrolling keeps repainting for a few frames.
        h.run_steps(10);
    }
    assert!(
        h.query_by_label("P39 \u{b7} Cobas").is_some(),
        "the grid scrolled to the bottom"
    );
}

fn go_personnel(h: &mut Harness<'static, TrackerApp>) {
    button(h, "Personnel").click();
    h.run();
}

fn status_of(h: &Harness<'static, TrackerApp>, id: &str) -> Option<StaffStatus> {
    h.state()
        .session()
        .data()
        .staff
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.status)
}

#[test]
fn remove_staff_removes_from_summary() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Agnes");
    go_personnel(&mut h);
    assert!(!has_button(&h, "Hidden"), "no Hidden tab");
    button(&h, "Actions for Agnes").click();
    h.run();
    assert!(!has_button(&h, "Hide"), "no Hide option");
    button(&h, "Remove").click();
    h.run();
    assert_eq!(status_of(&h, "p-agnes"), Some(StaffStatus::Removed));
    button(&h, "Summary").click();
    h.run();
    assert!(
        h.query_by_label("Agnes").is_none(),
        "removed staff vanish from the summary"
    );
    h.get_by_label("Nothing is overdue.");
    h.get_by_label("Staff 1");
}

/// Ticks the `index`th checkbox on the page (row checkboxes have no text).
fn tick(h: &mut Harness<'static, TrackerApp>, index: usize) {
    h.query_all_by_role(egui::accesskit::Role::CheckBox)
        .nth(index)
        .expect("checkbox")
        .click();
    h.run();
}

#[test]
fn batch_remove_restore_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_personnel(&mut h);
    // Header checkbox first, then Agnes, Bram.
    tick(&mut h, 0);
    h.get_by_label("2 people selected");
    button(&h, "Remove").click();
    h.run();
    assert_eq!(status_of(&h, "p-agnes"), Some(StaffStatus::Removed));
    assert_eq!(status_of(&h, "p-bram"), Some(StaffStatus::Removed));
    assert!(
        h.query_by_label_contains("selected").is_none(),
        "selection cleared"
    );

    button(&h, "Removed").click();
    h.run();
    tick(&mut h, 2); // Bram
    h.get_by_label("1 person selected");
    button(&h, "Restore").click();
    h.run();
    assert_eq!(status_of(&h, "p-bram"), Some(StaffStatus::Active));

    tick(&mut h, 1); // Agnes, the only one left here
    button(&h, "Delete permanently").click();
    h.run();
    h.get_by_label("Type delete to confirm");
    assert!(button(&h, "Delete 1 person").accesskit_node().is_disabled());
    h.event(egui::Event::Text("delete".into()));
    h.run();
    button(&h, "Delete 1 person").click();
    h.run();
    assert_eq!(status_of(&h, "p-agnes"), None);
    assert_eq!(status_of(&h, "p-bram"), Some(StaffStatus::Active));
}

#[test]
fn batch_assign_section() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_personnel(&mut h);
    tick(&mut h, 1); // Agnes
    h.get_by_label_contains("Assign section").click();
    h.run();
    button(&h, "Chemistry").click();
    h.run();
    let data = h.state().session().data();
    let agnes = data.staff.iter().find(|s| s.id == "p-agnes").unwrap();
    assert_eq!(agnes.assignments.len(), 2, "both Chemistry tests");
}

#[test]
fn view_switch_sits_right_of_the_sort_and_never_stacks() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Sections").click();
    h.run();
    for width in [1280.0, 960.0, 800.0] {
        h.set_size(egui::vec2(width, 700.0));
        h.run();
        h.run();
        let sort = h.get_by_label_contains("Sort: ").rect();
        let due = button(&h, "Next due").rect();
        let done = button(&h, "Completed").rect();
        assert!((due.center().y - done.center().y).abs() < 1.0, "{width}");
        assert!(due.right() < done.left());
        if width > 1000.0 {
            assert!(due.left() > sort.right());
            assert!((due.center().y - sort.center().y).abs() < 1.0);
        }
    }
}

#[test]
fn all_sections_lists_every_section() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        let test = |id: &str, name: &str| TestSystem {
            id: id.into(),
            name: name.into(),
            order: 0,
            retired: false,
            rule_id: None,
        };
        d.sections[0].tests = vec![test("t-cobas", "Cobas")];
        d.sections[1].tests = vec![test("t-ruby", "Ruby")];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
        d.staff.push(staff("p-cara", "Cara", "MLT", "t-ruby"));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "Sections").click();
    h.run();
    assert!(
        h.query_by_label("Cara \u{b7} Ruby").is_none(),
        "one section at first"
    );
    button(&h, "All").click();
    h.run();
    h.get_by_label("Agnes \u{b7} Cobas");
    h.get_by_label("Cara \u{b7} Ruby");
    // A test system filter narrows to its column and the people in it.
    h.get_by_label_contains("Test system").click();
    h.run();
    h.get_by_label("Ruby \u{b7} Haematology").click();
    h.run();
    assert!(h.query_by_label("Agnes \u{b7} Cobas").is_none());
    assert!(h.query_by_label("Agnes \u{b7} Ruby").is_none());
    h.get_by_label("Cara \u{b7} Ruby");
}

#[test]
fn permanent_delete_requires_typed_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_personnel(&mut h);
    button(&h, "Actions for Bram").click();
    h.run();
    assert!(
        !has_button(&h, "Delete permanently"),
        "only offered for removed staff"
    );
    button(&h, "Remove").click();
    h.run();
    assert_eq!(status_of(&h, "p-bram"), Some(StaffStatus::Removed));
    button(&h, "Removed").click();
    h.run();
    button(&h, "Actions for Bram").click();
    h.run();
    button(&h, "Delete permanently").click();
    h.run();
    h.get_by_label("Type Bram to confirm");
    assert!(button(&h, "Delete").accesskit_node().is_disabled());
    h.event(egui::Event::Text("Bra".into()));
    h.run();
    assert!(
        button(&h, "Delete").accesskit_node().is_disabled(),
        "partial name does not unlock"
    );
    h.event(egui::Event::Text("m".into()));
    h.run();
    assert!(!button(&h, "Delete").accesskit_node().is_disabled());
    button(&h, "Delete").click();
    h.run();
    assert_eq!(status_of(&h, "p-bram"), None);
    assert!(h
        .state()
        .session()
        .data()
        .records
        .iter()
        .all(|r| r.staff_id != "p-bram"));
}

#[test]
fn add_staff_with_whole_section_assigned() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_personnel(&mut h);
    h.get_by_label_contains("Add staff").click();
    h.run();
    h.event(egui::Event::Text("Dana".into()));
    h.run();
    h.query_all_by_label("Assign whole section")
        .next()
        .expect("a section with tests")
        .click();
    h.run();
    button(&h, "Save").click();
    h.run();
    let data = h.state().session().data();
    let dana = data.staff.iter().find(|s| s.name == "Dana").expect("added");
    assert_eq!(dana.assignments.len(), 2, "both Chemistry tests assigned");
    assert!(dana
        .assignments
        .values()
        .all(|a| a.state == AssignState::Assigned));
    assert!(!has_button(&h, "Save"), "editor closed");
}

#[test]
fn profile_opens_detail_for_a_test() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_personnel(&mut h);
    h.get_by_label("Agnes").click();
    h.run();
    h.get_by_label("\u{2190} All staff");
    h.get_by_label("Cobas").click();
    h.run();
    h.get_by_label("Close panel");
    h.get_by_label("\u{2190} All staff").click();
    h.run();
    h.get_by_label("Bram");
}

fn open_agnes(h: &mut Harness<'static, TrackerApp>) {
    go_personnel(h);
    h.get_by_label("Agnes").click();
    h.run();
}

/// Profiles open as a table; this switches to cards.
fn show_cards(h: &mut Harness<'static, TrackerApp>) {
    h.get_by_label("Cards").click();
    h.run();
}

#[test]
fn personnel_sorts_by_join_date_then_by_the_heading_clicked() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        for (id, name, year) in [
            ("p-a", "Agnes", Some(2021)),
            ("p-b", "Bram", Some(2012)),
            ("p-c", "Cara", None),
        ] {
            let mut p = staff(id, name, "MLT", "t-cobas");
            p.joined = year.and_then(|y| chrono::NaiveDate::from_ymd_opt(y, 5, 1));
            d.staff.push(p);
        }
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    go_personnel(&mut h);
    fn listed(h: &Harness<'static, TrackerApp>) -> Vec<&'static str> {
        let mut v = ["Agnes", "Bram", "Cara"];
        v.sort_by(|a, b| {
            let top = |n| button(h, n).rect().top();
            top(*a).total_cmp(&top(*b))
        });
        v.to_vec()
    }
    assert_eq!(listed(&h), ["Bram", "Agnes", "Cara"], "earliest first");
    let mut click = |label: &str| {
        button(&h, label).click();
        h.run();
        listed(&h)
    };
    assert_eq!(click("Sort by Joined"), ["Agnes", "Bram", "Cara"]);
    assert_eq!(click("Sort by Name"), ["Agnes", "Bram", "Cara"]);
    assert_eq!(click("Sort by Name"), ["Cara", "Bram", "Agnes"]);
    button(&h, "Bram").click();
    h.run();
    h.get_by_label("\u{2190} All staff");
}

#[test]
fn profile_status_strip_counts() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_agnes(&mut h);
    h.get_by_label("Overdue 1");
    h.get_by_label("Due soon 0");
    h.get_by_label("Up to date 0");
    h.get_by_label("Not done 0");
}

#[test]
fn profile_next_up_opens_detail() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_agnes(&mut h);
    h.get_by_label_contains("Next up: Cobas").click();
    h.run();
    h.get_by_label("Close panel");
}

#[test]
fn profile_cards_show_last_done() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_agnes(&mut h);
    show_cards(&mut h);
    h.get_by_label_contains("Last done ");
}

#[test]
fn profile_cards_narrow_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    h.set_size(egui::vec2(900.0, 800.0));
    h.run();
    open_agnes(&mut h);
    show_cards(&mut h);
    h.get_by_label("Cobas");
    h.get_by_label("Overdue 1");
}

#[test]
fn profile_opens_as_table_with_its_buttons_right_above() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_agnes(&mut h);
    let head = h.get_by_label("Last done").rect();
    let next = h.get_by_label_contains("Next up:").rect();
    let table = h.get_by_label("Table").rect();
    // Table / Cards sit just above the table, on the left.
    for b in [table, h.get_by_label("Cards").rect()] {
        assert!(b.top() > next.bottom() && b.bottom() < head.top());
        assert!(b.left() - table.left() < 250.0, "on the left");
    }
    // Edit sits beside the person's name: below "All staff", above "Next up:".
    let back = h.get_by_label_contains("All staff").rect();
    let edit = h.get_by_label_contains("  Edit").rect();
    assert!(edit.top() > back.bottom() && edit.bottom() < next.top());
    assert!(edit.left() > back.left(), "to the right of the name");
    h.get_by_label("Cobas").click();
    h.run();
    h.get_by_label("Close panel");
}

#[test]
fn profile_filter_survives_view_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = agnes_two_tests(&dir);
    open_agnes(&mut h);
    h.get_by_label("Overdue 1").click();
    h.run();
    show_cards(&mut h);
    h.get_by_label("Cobas");
    assert!(h.query_by_label("Architect").is_none(), "filtered out");
}

/// Agnes on Cobas (overdue) and Architect (on track).
fn agnes_two_tests(dir: &tempfile::TempDir) -> Harness<'static, TrackerApp> {
    let mut s = session(dir, 1);
    s.mutate(now_ts(), |d, _| {
        let test = |id: &str, name: &str, order| TestSystem {
            id: id.into(),
            name: name.into(),
            order,
            retired: false,
            rule_id: None,
        };
        d.sections[0].tests = vec![test("t-cobas", "Cobas", 0), test("t-arch", "Architect", 1)];
        let mut agnes = staff("p-agnes", "Agnes", "MLT", "t-cobas");
        let since = agnes.assignments["t-cobas"].since;
        agnes.assignments.insert(
            "t-arch".into(),
            Assignment {
                state: AssignState::Assigned,
                since,
            },
        );
        d.staff.push(agnes);
        d.records.push(initial("p-agnes", "t-cobas", 365));
        d.records.push(initial("p-agnes", "t-arch", 30));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    h
}

#[test]
fn profile_view_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_agnes(&mut h);
    show_cards(&mut h);
    assert_eq!(
        h.state().prefs().profile_view,
        competency_tracker::prefs::ProfileView::Cards
    );
}

fn go_settings_tab(h: &mut Harness<'static, TrackerApp>, tab: &str) {
    button(h, "Settings").click();
    h.run();
    button(h, tab).click();
    h.run();
}

#[test]
fn refresh_annual_rule_reviews_imports_and_keeps_manual_dates() {
    use competency_tracker::model::{DueOverride, OverrideSource};
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, a| {
        let mut annual = d.rules[0].clone();
        annual.id = "annual".into();
        annual.name = "Annual only".into();
        annual.stages.remove(1);
        d.rules.push(annual);
        d.sections[0].tests.push(TestSystem {
            id: "t".into(),
            name: "Cobas".into(),
            order: 0,
            retired: false,
            rule_id: Some("annual".into()),
        });
        for (id, source, offset) in [
            ("Agnes", OverrideSource::Excel, 3),
            ("Bram", OverrideSource::Manual, 1),
            ("Cara", OverrideSource::Excel, 0),
        ] {
            d.staff.push(staff(id, id, "MLT", "t"));
            let record = initial(id, "t", 60);
            let due_on = record.completed_on + chrono::Months::new(6) + chrono::Days::new(offset);
            d.records.push(record);
            d.due_overrides.push(DueOverride {
                target_stage: None,
                staff_id: id.into(),
                test_id: "t".into(),
                due_on,
                source,
                by: a.user.clone(),
                at: a.now,
            });
        }
    })
    .unwrap();
    let mut h = harness(admin_app(s));
    h.set_size(egui::vec2(1280.0, 1400.0));
    go_settings_tab(&mut h, "Schedule");
    h.query_all_by_label("Refresh semi-annual dates")
        .last()
        .unwrap()
        .click();
    h.run();
    h.get_by_label("0 of 2 selected");
    button(&h, "Select all").click();
    h.run();
    h.get_by_label("2 of 2 selected");
    assert_eq!(h.state().session().data().due_overrides.len(), 3);
    button(&h, "Refresh selected").click();
    h.run();
    let d = h.state().session().data();
    assert_eq!(d.due_overrides.len(), 1);
    assert_eq!(d.due_overrides[0].staff_id, "Bram");
    assert_eq!(d.records.len(), 3);
    let index = competency_tracker::query::Index::build(d);
    let due = competency_tracker::schedule::next_due(
        d.rule_for_test("t"),
        &index.pair("Agnes", "t"),
        &d.settings,
    );
    assert_eq!(
        due.due_on,
        Some(d.records[0].completed_on + chrono::Months::new(12))
    );
}

#[test]
fn admin_can_save_selective_permissions_without_restricting_admins() {
    use competency_tracker::model::Permission;
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    h.set_size(egui::vec2(1280.0, 1600.0));
    go_settings_tab(&mut h, "Admins");
    button(&h, "View only").click();
    h.run();
    h.get_by_label("Mark competencies complete").click();
    h.run();
    button(&h, "Save permissions").click();
    h.run();
    let s = h.state().session();
    assert_eq!(s.data().user_permissions.len(), 1);
    for &(p, _) in Permission::ALL {
        assert!(s.can_edit(p));
    }
    button(&h, "Lock admin mode").click();
    h.run();
    assert!(!h.state().session().is_admin());
    assert!(h.query_by_label("Save permissions").is_none());
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    assert!(!button(&h, "Mark complete").accesskit_node().is_disabled());
    for label in ["Skip stage", "Set due date", "Add delay note"] {
        assert!(button(&h, label).accesskit_node().is_disabled());
    }
    assert!(!has_button(
        &h,
        &format!(
            "{}  Refresh dates",
            egui_phosphor::regular::ARROWS_CLOCKWISE
        )
    ));
    button(&h, "Cobas").click_secondary();
    h.run();
    assert!(!has_button(&h, "Edit test & manage personnel"));
    assert!(!has_button(&h, "Manage personnel"));
    assert!(!has_button(&h, "Edit test"));
    button(&h, "Stop editing").click();
    h.run();
    drop(h);
    let mut s = session(&dir, 2);
    assert!(s.can_edit(Permission::Complete));
    assert!(!s.allows(Permission::Export));
    assert!(!s.set_user_permissions(now_ts(), Default::default()));
}

#[test]
fn standard_defaults_allow_competency_work_but_block_assignments_and_staff_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Admins");
    button(&h, "Lock admin mode").click();
    h.run();
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    for label in [
        "Mark complete",
        "Set due date",
        &format!(
            "{}  Refresh dates",
            egui_phosphor::regular::ARROWS_CLOCKWISE
        ),
        "Skip stage",
        "Add delay note",
    ] {
        assert!(!button(&h, label).accesskit_node().is_disabled());
    }
    assert!(h
        .get_by_label_contains("Unassign from test")
        .accesskit_node()
        .is_disabled());
    button(&h, "Close panel").click();
    h.run();
    go_personnel(&mut h);
    assert!(h
        .get_by_label_contains("Add staff")
        .accesskit_node()
        .is_disabled());
}

#[test]
fn standard_user_needs_password_to_change_shared_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(TrackerApp::new_for_test(session(&dir, 1)));
    go_settings_tab(&mut h, "Sections & tests");
    assert!(button(&h, "Chemistry").accesskit_node().is_disabled());
    button(&h, "Admins").click();
    h.run();
    assert!(h.query_by_label("Windows login name").is_none());
    h.get_by_label("Admin password");
    button(&h, "Sections").click();
    h.run();
    button(&h, "Chemistry").click_secondary();
    h.run();
    assert!(!has_button(&h, "Edit section"));
}

#[test]
fn rename_section_reflects_in_nav() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Sections & tests");
    button(&h, "Chemistry").click();
    h.run();
    // The field starts with the whole name selected: typing replaces it.
    h.event(egui::Event::Text("Clinical Chemistry".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().session().data().sections_sorted()[0].name,
        "Clinical Chemistry"
    );
    button(&h, "Sections").click();
    h.run();
    button(&h, "Clinical Chemistry");
    assert!(
        !has_button(&h, "Chemistry"),
        "the old name is gone from the section tabs"
    );
}

#[test]
fn audit_filter_by_user() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        let entry = |by: &str, detail: &str| competency_tracker::model::AuditEntry {
            at: now_ts(),
            by: by.into(),
            action: "staff.add".into(),
            detail: detail.into(),
            refs: Default::default(),
            reverted: false,
        };
        d.audit.push(entry("jtan", "Added Bob to personnel"));
        d.audit.push(entry("mlee", "Added Cara to personnel"));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "History").click();
    h.run();
    h.get_by_label("Added Bob to personnel");
    h.get_by_label("Added Cara to personnel");
    h.get_by_label_contains("User").click();
    h.run();
    h.get_by_label("mlee").click();
    h.run();
    assert!(
        h.query_by_label("Added Bob to personnel").is_none(),
        "jtan's entry is filtered out"
    );
    h.get_by_label("Added Cara to personnel");
}

#[test]
fn history_shows_the_last_six_months_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        let entry = |days: i64, detail: &str| competency_tracker::model::AuditEntry {
            at: now_ts() - chrono::Duration::days(days),
            by: "jtan".into(),
            action: "staff.add".into(),
            detail: detail.into(),
            refs: Default::default(),
            reverted: false,
        };
        d.audit.push(entry(400, "Added Old to personnel"));
        d.audit.push(entry(10, "Added New to personnel"));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "History").click();
    h.run();
    h.get_by_label_contains("Showing the last 6 months");
    h.get_by_label("Added New to personnel");
    assert!(h.query_by_label("Added Old to personnel").is_none());
    // Opening the empty To date shows the picker without filling in a date.
    h.get_by_label("To date").click();
    h.run();
    h.get_by_label("Done");
    h.get_by_label("To date");
    h.get_by_label("Show all dates").click();
    h.run();
    h.get_by_label("Added Old to personnel");
    h.get_by_label_contains("Showing all dates");
}

const LONG_TEST: &str =
    "Cobas c311 Integrated Chemistry and Immunoassay Analyzer Module with Sample Handling Unit and ISE";

/// Agnes (overdue) on a test with a very long name; returns her pill's text.
fn seeded_long(dir: &tempfile::TempDir) -> (Harness<'static, TrackerApp>, String) {
    let mut s = session(dir, 1);
    s.mutate(now_ts(), |d, _| {
        d.sections[0].tests = vec![TestSystem {
            id: "t-cobas".into(),
            name: LONG_TEST.into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
        d.records.push(initial("p-agnes", "t-cobas", 365));
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    let done = now_ts().date_naive() - chrono::Days::new(365);
    let due = fmt_date(done.checked_add_months(chrono::Months::new(6)).unwrap());
    (h, due)
}

/// The left edge of the open detail panel (its heading is the right-most "Agnes").
fn panel_left(h: &Harness<'static, TrackerApp>) -> f32 {
    h.query_all_by_label("Agnes")
        .map(|n| n.rect().left())
        .fold(f32::MIN, f32::max)
}

#[test]
fn profile_table_fits_beside_panel() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, due) = seeded_long(&dir);
    open_agnes(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, LONG_TEST)
        .click();
    h.run();
    h.run();
    let left = panel_left(&h);
    // The panel shows the same pill; only the page's own ones count.
    let pills: Vec<_> = h
        .query_all_by_label(&due)
        .filter(|p| p.rect().left() < left)
        .collect();
    assert!(!pills.is_empty());
    for pill in pills {
        assert!(pill.rect().right() <= left, "pill under the panel");
    }
}

#[test]
fn profile_cards_fit_beside_panel() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, due) = seeded_long(&dir);
    open_agnes(&mut h);
    show_cards(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, LONG_TEST)
        .click();
    h.run();
    h.run();
    let left = panel_left(&h);
    // The panel shows the same pill; only the page's own ones count.
    let pills: Vec<_> = h
        .query_all_by_label(&due)
        .filter(|p| p.rect().left() < left)
        .collect();
    assert!(!pills.is_empty());
    for pill in pills {
        assert!(pill.rect().right() <= left, "pill under the panel");
    }
    let next = h.get_by_label_contains("Next up:");
    assert!(next.rect().right() <= left, "next-up line under the panel");
}

#[test]
fn profile_filter_resets_on_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = agnes_two_tests(&dir);
    open_agnes(&mut h);
    h.get_by_label("Overdue 1").click();
    h.run();
    assert!(h.query_by_label("Architect").is_none(), "filtered");
    h.get_by_label("\u{2190} All staff").click();
    h.run();
    h.get_by_label("Agnes").click();
    h.run();
    h.get_by_label("Architect");
}

/// History with one entry whose refs name `section_id`.
fn history_with_section(
    dir: &tempfile::TempDir,
    section_id: Option<&str>,
) -> Harness<'static, TrackerApp> {
    let mut s = session(dir, 1);
    s.mutate(now_ts(), |d, _| {
        let sec = section_id.map_or_else(|| d.sections_sorted()[0].id.clone(), str::to_owned);
        d.audit.push(competency_tracker::model::AuditEntry {
            at: now_ts(),
            by: "jtan".into(),
            action: "record.add".into(),
            detail: "Marked Cobas complete for Bob".into(),
            refs: [("section_id".to_string(), sec)].into(),
            reverted: false,
        });
    })
    .unwrap();
    let mut h = harness(TrackerApp::new_for_test(s));
    h.run();
    button(&h, "History").click();
    h.run();
    h
}

#[test]
fn history_row_shows_section_chip() {
    let dir = tempfile::tempdir().unwrap();
    let h = history_with_section(&dir, None);
    assert!(h.output().shapes.iter().any(|item| matches!(&item.shape,
        egui::Shape::Text(t) if t.galley.text()=="Marked Cobas complete for Bob"
        && t.galley.job.sections[0].format.font_id.family == egui::FontFamily::Name("history-text".into())
    )));
    h.get_by_label("Marked Cobas complete for Bob");
    h.get_by_label("Chemistry");
}

#[test]
fn history_row_deleted_section() {
    let dir = tempfile::tempdir().unwrap();
    let h = history_with_section(&dir, Some("s-gone"));
    h.get_by_label("Marked Cobas complete for Bob");
    assert!(h.query_by_label("Chemistry").is_none());
}

#[test]
fn detail_subtitle_has_section_chip() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    open_agnes(&mut h);
    assert_eq!(h.query_all_by_label("Chemistry").count(), 1, "card heading");
    h.get_by_label("Cobas").click();
    h.run();
    assert_eq!(
        h.query_all_by_label("Chemistry").count(),
        2,
        "plus the panel's chip"
    );
}

#[test]
fn confirm_all_unconfirmed() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        d.sections[0].tests = vec![TestSystem {
            id: "t-cobas".into(),
            name: "Cobas".into(),
            order: 0,
            retired: false,
            rule_id: None,
        }];
        d.staff.push(staff("p-agnes", "Agnes", "MLT", "t-cobas"));
        for i in 0..2u64 {
            let mut r = initial("p-agnes", "t-cobas", 400 - i * 200);
            r.id = format!("r-{i}");
            r.stage_index = i as u32;
            r.imported = true;
            r.unconfirmed = true;
            d.records.push(r);
        }
    })
    .unwrap();
    let mut h = harness(admin_app(s));
    h.run();
    go_settings_tab(&mut h, "Import & export");
    button(&h, "Confirm all").click();
    h.run();
    assert_eq!(
        h.state()
            .session()
            .data()
            .records
            .iter()
            .filter(|r| r.unconfirmed)
            .count(),
        2,
        "asks first"
    );
    h.get_by_label("Confirm all 2 records?");
    button(&h, "Confirm").click();
    h.run();
    assert_eq!(
        h.state()
            .session()
            .data()
            .records
            .iter()
            .filter(|r| r.unconfirmed)
            .count(),
        0
    );
}

/// Agnes (active) and Bram (removed) with two unconfirmed records each, on the
/// Import & export tab.
fn review_list(dir: &tempfile::TempDir) -> Harness<'static, TrackerApp> {
    let mut s = session(dir, 1);
    s.mutate(now_ts(), |d, _| {
        let test = |id: &str, name: &str, order| TestSystem {
            id: id.into(),
            name: name.into(),
            order,
            retired: false,
            rule_id: None,
        };
        d.sections[0].tests = vec![test("t-cobas", "Cobas", 0), test("t-arch", "Architect", 1)];
        for (id, name) in [("p-agnes", "Agnes"), ("p-bram", "Bram")] {
            let mut p = staff(id, name, "MLT", "t-cobas");
            if id == "p-bram" {
                p.status = StaffStatus::Removed;
            }
            d.staff.push(p);
            for t in ["t-cobas", "t-arch"] {
                let mut r = initial(id, t, 300);
                r.imported = true;
                r.unconfirmed = true;
                d.records.push(r);
            }
        }
    })
    .unwrap();
    let mut h = harness(admin_app(s));
    h.run();
    go_settings_tab(&mut h, "Import & export");
    h
}

fn unconfirmed(h: &Harness<'static, TrackerApp>) -> Vec<String> {
    let d = h.state().session().data();
    d.records
        .iter()
        .filter(|r| r.unconfirmed)
        .map(|r| r.id.clone())
        .collect()
}

#[test]
fn review_leaves_removed_staff_out_and_can_ignore_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    h.get_by_label("2 shown");
    assert!(h.query_by_label("Bram").is_none());
    button(&h, "Removed staff (2)").click();
    h.run();
    button(&h, "Ignore all").click();
    h.run();
    h.get_by_label("Leave all 2 records out of the review?");
    button(&h, "Ignore").click();
    h.run();
    button(&h, "Removed staff (0)");
    assert_eq!(unconfirmed(&h).len(), 4, "still unconfirmed");
    button(&h, "Ignored (2)").click();
    h.run();
    button(&h, "Put all back").click();
    h.run();
    button(&h, "Removed staff (2)");
}

#[test]
fn review_search_narrows_what_the_actions_apply_to() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    let search = |h: &Harness<'static, TrackerApp>| {
        let found = h
            .query_all_by_role(egui::accesskit::Role::TextInput)
            .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
        found.unwrap().rect().center()
    };
    let at = search(&h);
    h.hover_at(at);
    h.drag_at(at);
    h.drop_at(at);
    h.run();
    h.event(egui::Event::Text("arch init".into()));
    h.run();
    h.get_by_label("1 shown");
    button(&h, "Confirm all").click();
    h.run();
    button(&h, "Confirm").click();
    h.run();
    let left = unconfirmed(&h);
    assert_eq!(left.len(), 3);
    assert!(!left.contains(&"r-p-agnes-t-arch".to_owned()));
}

#[test]
fn review_marks_due_and_edits_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    button(&h, "Edit all\u{2026}").click();
    h.run();
    h.get_by_label("Confirm them too").click();
    h.run();
    h.get_by_label("Set the comment").click();
    h.run();
    button(&h, "Apply changes").click();
    h.run();
    assert_eq!(unconfirmed(&h).len(), 2);
    button(&h, "Removed staff (2)").click();
    h.run();
    button(&h, "Mark all as due").click();
    h.run();
    button(&h, "Mark as due").click();
    h.run();
    let d = h.state().session().data();
    assert_eq!((d.records.len(), d.due_overrides.len()), (2, 2));
    h.get_by_label("Nothing to review");
}

#[test]
fn history_goes_back_to_a_chosen_point() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    for label in ["Confirm all", "Confirm"] {
        button(&h, label).click();
        h.run();
    }
    button(&h, "Removed staff (2)").click();
    h.run();
    for label in ["Delete all", "Delete"] {
        button(&h, label).click();
        h.run();
    }
    button(&h, "History").click();
    h.run();
    let steps = h.state().session().data().undo.len();
    h.get_by_label_contains("To go further back");
    // Pointing at the confirmation offers going back to before it.
    h.get_by_label("Confirmed 2 imported records").hover();
    h.run();
    h.get_all_by_label_contains("Revert to before this")
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    h.run();
    h.get_by_label_contains("Go back to just before");
    h.get_by_label_contains("Back to before this");
    // Cancel leaves everything as it was.
    button(&h, "Cancel").click();
    h.run();
    assert!(h
        .query_by_label_contains("Go back to just before")
        .is_none());
    assert_eq!(h.state().session().data().records.len(), 2);
    h.get_by_label("Confirmed 2 imported records").hover();
    h.run();
    h.get_all_by_label_contains("Revert to before this")
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    h.run();
    button(&h, "Revert 2 changes").click();
    h.run();
    // Both reverted, the deletion first: back to four unconfirmed records.
    assert_eq!(h.state().session().data().records.len(), 4);
    assert_eq!(unconfirmed(&h).len(), 4);
    let d = h.state().session().data();
    assert_eq!(d.undo.len(), steps - 2);
    assert_eq!(
        d.audit.last().unwrap().detail,
        "Reverted 2 changes, back to before: Confirmed 2 imported records"
    );
}

#[test]
fn history_undoes_a_revert_after_asking() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    for label in ["Confirm all", "Confirm"] {
        button(&h, label).click();
        h.run();
    }
    button(&h, "History").click();
    h.run();
    assert!(
        h.query_by_label_contains("Undo revert").is_none(),
        "no revert yet"
    );
    h.get_by_label_contains("Revert latest change").click();
    h.run();
    button(&h, "Revert").click();
    h.run();
    assert_eq!(unconfirmed(&h).len(), 4);
    // Undoing asks first, and Cancel leaves it reverted.
    h.get_by_label_contains("  Undo revert").click();
    h.run();
    h.get_by_label_contains("Undo this revert?");
    button(&h, "Cancel").click();
    h.run();
    assert_eq!(unconfirmed(&h).len(), 4);
    h.get_by_label_contains("  Undo revert").click();
    h.run();
    button(&h, "Undo revert").click();
    h.run();
    assert_eq!(unconfirmed(&h).len(), 2, "the confirmation is back");
    let d = h.state().session().data();
    assert!(d.redo.is_empty());
    assert_eq!(
        d.audit.last().unwrap().detail,
        "Undid revert: Reverted: Confirmed 2 imported records"
    );
    assert!(h.query_by_label_contains("Undo revert").is_none());
}

#[test]
fn history_reverts_the_latest_change_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    for label in ["Confirm all", "Confirm"] {
        button(&h, label).click();
        h.run();
    }
    button(&h, "Removed staff (2)").click();
    h.run();
    for label in ["Delete all", "Delete"] {
        button(&h, label).click();
        h.run();
    }
    assert_eq!(h.state().session().data().records.len(), 2);
    button(&h, "History").click();
    h.run();
    let revert = |h: &mut Harness<'static, TrackerApp>| {
        h.get_by_label_contains("Revert latest change").click();
        h.run();
        button(h, "Revert").click();
        h.run();
    };
    // The deletion goes first, then the confirmation.
    revert(&mut h);
    assert_eq!(h.state().session().data().records.len(), 4);
    assert_eq!(unconfirmed(&h).len(), 2);
    revert(&mut h);
    assert_eq!(unconfirmed(&h).len(), 4);
    let d = h.state().session().data();
    assert_eq!(d.audit.iter().filter(|e| e.reverted).count(), 3);
    assert_eq!(
        d.audit.last().unwrap().detail,
        "Reverted: Confirmed 2 imported records"
    );
    // Viewing: no reverting.
    button(&h, "Stop editing").click();
    h.run();
    assert!(h.query_by_label_contains("Revert latest change").is_none());
    assert!(!h.state().session().is_admin());
}

#[test]
fn audit_report_tab_offers_both_formats_while_viewing() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Stop editing").click();
    h.run();
    go_settings_tab(&mut h, "Audit report");
    h.get_by_label("2 staff \u{b7} 2 assessments");
    for label in ["Export to Excel\u{2026}", "Export to PDF\u{2026}"] {
        let b = h.get_by_label_contains(label);
        assert!(!b.accesskit_node().is_disabled(), "{label}");
    }
    // Everything is ticked but the change log and removed staff.
    let ticked = |h: &Harness<'static, TrackerApp>, label: &str| {
        let b = h.get_by_role_and_label(egui::accesskit::Role::CheckBox, label);
        b.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    };
    let parts = ["Summary", "Matrix", "Data checks", "Schedule"];
    for p in parts {
        assert!(ticked(&h, p), "{p}");
    }
    for p in ["Change log", "Include removed staff"] {
        assert!(!ticked(&h, p), "{p}");
    }
    // The matrix shows one date, the next due, until another mode is picked.
    let picked = |h: &Harness<'static, TrackerApp>, label: &str| {
        button(h, label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
            || button(h, label).accesskit_node().is_selected() == Some(true)
    };
    assert!(picked(&h, "Next due") && !picked(&h, "Both"));
    button(&h, "Both").click();
    h.run();
    assert!(picked(&h, "Both") && !picked(&h, "Next due"));
    // The dates come with the change log; its description ticks it too.
    assert!(h.query_by_label("From date").is_none());
    h.get_by_label("Who changed what, and when").click();
    h.run();
    assert!(ticked(&h, "Change log"));
    h.get_by_label("From date");
    // Nothing ticked: nothing to export.
    for p in parts.into_iter().chain(["Change log"]) {
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, p)
            .click();
        h.run();
    }
    h.get_by_label("Tick at least one part to include.");
    let b = h.get_by_label_contains("Export to PDF");
    assert!(b.accesskit_node().is_disabled());
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Matrix")
        .click();
    h.run();
    // Narrowing to a section with nothing in it.
    h.get_by_label_contains("Section  ").click();
    h.run();
    button(&h, "Urinalysis").click();
    h.run();
    h.get_by_label("0 staff \u{b7} 0 assessments");
}

#[test]
fn settings_change_recomputes_pills() {
    let dir = tempfile::tempdir().unwrap();
    // Agnes's Semi-annual falls due 45 days from today.
    let today = now_ts().date_naive();
    let done = (today + chrono::Days::new(45))
        .checked_sub_months(chrono::Months::new(6))
        .unwrap();
    let mut h = seeded(&dir, (today - done).num_days() as u64);
    h.get_by_label("Due soon 0");
    go_settings_tab(&mut h, "General");
    let due_soon = h
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .expect("due-soon field");
    due_soon.click();
    h.run();
    h.event(egui::Event::Text("60".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    button(&h, "Save settings").click();
    h.run();
    assert_eq!(h.state().session().data().settings.due_soon_days, 60);
    button(&h, "Summary").click();
    h.run();
    h.get_by_label("Due soon 1");
}

/// The Summary page's search box (the last text input in the tree).
fn summary_search<'a>(h: &'a Harness<'static, TrackerApp>) -> egui_kittest::Node<'a> {
    h.query_all_by_role(egui::accesskit::Role::TextInput)
        .last()
        .expect("search box")
}

#[test]
fn sections_unassign_preserves_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Sections").click();
    h.run();
    button(&h, "Cobas").click_secondary();
    h.run();
    button(&h, "Edit test & manage personnel").click();
    h.run();
    h.get_by_label("Unassign").click();
    h.run();
    h.get_by_label("Assignment changes: 1");
    button(&h, "Save changes").click();
    h.run();
    let d = h.state().session().data();
    assert!(!d
        .staff("p-agnes")
        .unwrap()
        .assignments
        .contains_key("t-cobas"));
    assert_eq!(d.records.len(), 2);
}

#[test]
fn title_filters_scroll_with_vertical_wheel() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(&dir, 1);
    s.mutate(now_ts(), |d, _| {
        for (index, section) in d.sections.iter_mut().enumerate() {
            section.name = format!("Very long laboratory section number {index}");
        }
    })
    .unwrap();
    let mut h = harness(admin_app(s));
    h.run();
    let first = button(&h, "All").rect();
    h.event(egui::Event::PointerMoved(first.center()));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0., -180.),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    h.run_steps(10);
    assert!(h
        .query_by_role_and_label(egui::accesskit::Role::Button, "All")
        .is_none_or(|n| n.rect().left() < first.left()));
}

#[test]
fn sections_wrap_long_headers_even_when_sorted() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = seeded_long(&dir);
    button(&h, "Sections").click();
    h.run();
    assert!(button(&h, LONG_TEST).rect().height() > 44.);
    button(&h, LONG_TEST).click();
    h.run();
    assert!(button(&h, LONG_TEST).rect().height() > 44.);
}

#[test]
fn appearance_preserves_style_when_switching_modes() {
    use competency_tracker::prefs::Theme;
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 30);
    go_settings_tab(&mut h, "Appearance");
    for (name, theme) in [
        ("Glass", Theme::Glass),
        ("Gruvbox", Theme::Gruvbox),
        ("Stardew Valley", Theme::StardewValley),
        ("Catppuccin", Theme::Catppuccin),
        ("Claude", Theme::Light),
    ] {
        button(&h, name).click();
        h.run();
        assert_eq!(h.state().prefs().theme, theme);
        button(&h, "Switch to dark mode").click();
        h.run();
        assert_eq!(h.state().prefs().theme, theme.toggle());
        h.get_by_label("Light").click();
        h.run();
        assert_eq!(h.state().prefs().theme, theme);
    }
}

#[test]
fn gruvbox_short_sidebar_still_navigates() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 30);
    go_settings_tab(&mut h, "Appearance");
    button(&h, "Gruvbox").click();
    h.run();
    h.set_size(egui::vec2(1280., 320.));
    h.run();
    button(&h, "Summary").click();
    h.run();
    button(&h, "Settings").click();
    h.run();
    button(&h, "Gruvbox");
}

#[test]
fn tutorials_follow_the_active_page_and_can_finish() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    for page in ["Summary", "Sections", "Personnel", "History", "Settings"] {
        button(&h, page).click();
        h.run();
        let tour = button(&h, "Tutorial");
        assert!(tour.rect().bottom() > 750.);
        tour.click();
        h.run();
        h.get_by_label_contains(&format!("{page}   1 /"));
        let mut n = 0;
        while has_button(&h, "Next") && n < 12 {
            button(&h, "Next").click();
            h.run();
            n += 1;
        }
        assert!(n > 0);
        button(&h, "Finish").click();
        h.run();
        assert!(!has_button(&h, "End tour"));
    }
}

#[test]
fn dashboard_has_section_menu_on_chip_and_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    for label in ["Chemistry", "Chemistry 50% current"] {
        button(&h, label).click_secondary();
        h.run();
        button(&h, "Edit section").click();
        h.run();
        button(&h, "Cancel").click();
        h.run();
    }
}

#[test]
fn confirm_individual_imported_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    open_cell(&mut h, "Agnes \u{b7} Cobas");
    h.get_by_label_contains("Show details of Initial").click();
    h.run();
    button(&h, "Confirm entry").click();
    h.run();
    assert_eq!(unconfirmed(&h).len(), 3);
    assert!(!has_button(&h, "Confirm entry"));
    assert_eq!(
        h.state().session().data().audit.last().unwrap().action,
        "record.confirm"
    );
}

#[test]
fn audit_proof_changes_orientation_and_pages() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Audit report");
    button(&h, "Preview report").click();
    h.run();
    h.get_by_label_contains("Page 1 of");
    let paper_height = |h: &Harness<'static, TrackerApp>| {
        h.output()
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Rect(r) if r.fill == egui::Color32::WHITE && r.rect.width() > 350. => {
                    Some(r.rect.height())
                }
                _ => None,
            })
            .fold(0f32, f32::max)
    };
    let full = paper_height(&h);
    assert!(full > 500. && full < 800.);
    h.get_by_label("\u{2212}").click();
    h.run();
    assert!((paper_height(&h) - full * 0.9).abs() < 2.);
    h.get_by_label("+").click();
    h.run();
    assert!((paper_height(&h) - full).abs() < 2.);
    h.get_by_label("Fit width").click();
    h.run();
    let check_paper = |h: &Harness<'static, TrackerApp>| {
        let screen = h.ctx.content_rect();
        let visible = h
            .output()
            .shapes
            .iter()
            .filter_map(|item| {
                let egui::Shape::Rect(r) = &item.shape else {
                    return None;
                };
                (r.fill == egui::Color32::WHITE && r.rect.width() > screen.width() * 0.85)
                    .then(|| item.clip_rect.intersect(r.rect).intersect(screen).height())
            })
            .fold(0f32, f32::max);
        assert!(
            visible >= screen.height() * 0.70,
            "visible paper {visible} in {screen:?}"
        );
    };
    check_paper(&h);
    h.get_by_label("Portrait").click();
    h.run();
    check_paper(&h);
    h.set_size(egui::vec2(1024., 660.));
    h.run();
    check_paper(&h);
    button(&h, "Next page").click();
    h.run();
    h.get_by_label_contains("Page 2 of");
    button(&h, "Close preview").click();
    h.run();
    assert!(!has_button(&h, "Save PDF"));
}

#[test]
fn history_undo_only_does_not_restore_a_later_deletion() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = review_list(&dir);
    for label in [
        "Confirm all",
        "Confirm",
        "Removed staff (2)",
        "Delete all",
        "Delete",
        "History",
    ] {
        button(&h, label).click();
        h.run();
    }
    h.get_by_label("Confirmed 2 imported records").hover();
    h.run();
    button(&h, "Undo only this action").click();
    h.run();
    button(&h, "Confirm single undo").click();
    h.run();
    assert_eq!(unconfirmed(&h).len(), 2);
    assert_eq!(h.state().session().data().records.len(), 2);
    assert_eq!(
        h.state().session().data().audit.last().unwrap().action,
        "history.undo_one"
    );
}

#[test]
fn default_schedule_can_be_renamed_without_changing_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Schedule");
    let field = h
        .query_all_by_value("Global")
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput)
        .unwrap();
    field.click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("Laboratory schedule".into()));
    h.run();
    button(&h, "Save").click();
    h.run();
    let d = h.state().session().data();
    assert_eq!(d.default_rule_id, "r-global");
    assert_eq!(d.rule_for_test("t-cobas").name, "Laboratory schedule");
}

#[test]
fn delay_hint_clears_field_edges_in_all_themes() {
    for theme in ["Claude", "Glass", "Gruvbox", "Catppuccin", "Stardew Valley"] {
        let dir = tempfile::tempdir().unwrap();
        let mut h = seeded(&dir, 365);
        go_settings_tab(&mut h, "Appearance");
        button(&h, theme).click();
        h.run();
        open_cell(&mut h, "Agnes \u{b7} Cobas");
        button(&h, "Add delay note").click();
        h.run();
        for dark in [false, true] {
            if dark {
                button(&h, "Switch to dark mode").click();
                h.run();
            }
            let hint = h
                .output()
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Reason" => Some(t.pos),
                    _ => None,
                })
                .expect("visible delay hint");
            let field = h
                .output()
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Rect(r) if r.rect.contains(hint) && r.rect.width() > 100. => {
                        Some(r.rect)
                    }
                    _ => None,
                })
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap();
            let inset = hint - field.min;
            assert!(
                inset.x >= 9. && inset.y >= 6. && inset.y <= 14.,
                "{theme} {dark}: {inset:?}"
            );
        }
    }
}

#[test]
fn completed_grid_shows_upcoming_date_once_on_its_stage() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Sections").click();
    h.run();
    let due_cell = h.get_by_label("Agnes \u{b7} Cobas").rect();
    let due = h
        .output()
        .shapes
        .iter()
        .find_map(|item| match &item.shape {
            egui::Shape::Text(t) if due_cell.contains(t.pos) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .unwrap();
    button(&h, "Completed").click();
    h.run();
    let cell = h.get_by_label("Agnes \u{b7} Cobas").rect();
    let labels: Vec<_> = h
        .output()
        .shapes
        .iter()
        .filter_map(|item| match &item.shape {
            egui::Shape::Text(t) if cell.contains(t.pos) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert_eq!(labels[1], due);
    for label in labels {
        chrono::NaiveDate::parse_from_str(label, "%d %b %Y").unwrap();
    }
}

#[test]
fn permission_columns_align_and_only_standard_access_toggles() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Admins");
    for width in [1280., 840.] {
        h.set_size(egui::vec2(width, 1200.));
        h.run();
        let standard = h
            .get_by_label("Standard user: Mark competencies complete")
            .rect();
        let admin = h.get_by_label("Admin: Mark competencies complete").rect();
        let second = h.get_by_label("Admin: Edit completed records").rect();
        assert!(standard.right() < admin.left());
        assert_eq!(standard.center().y, admin.center().y);
        assert_eq!(second.center().x, admin.center().x);
        assert!(admin.right() <= width);
    }
    h.get_by_label("Admin: Mark competencies complete").click();
    h.run();
    assert!(button(&h, "Save permissions")
        .accesskit_node()
        .is_disabled());
    h.get_by_label("Standard user: Mark competencies complete")
        .click();
    h.run();
    assert!(!button(&h, "Save permissions")
        .accesskit_node()
        .is_disabled());
}

#[test]
fn tutorial_popup_stays_beside_the_spotlight() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    for width in [1280., 840.] {
        h.set_size(egui::vec2(width, 720.));
        h.run();
        for page in ["Summary", "Sections", "Personnel", "History", "Settings"] {
            button(&h, page).click();
            h.run();
            button(&h, "Tutorial").click();
            h.run();
            for _ in 0..12 {
                let end = button(&h, "End tour").rect();
                let rects = h.output().shapes.iter().filter_map(|s| match &s.shape {
                    egui::Shape::Rect(r) => Some(r),
                    _ => None,
                });
                let hole = rects
                    .clone()
                    .find(|r| r.stroke.width == 2. && r.stroke.color == egui::Color32::WHITE)
                    .unwrap()
                    .rect;
                let card = rects
                    .filter(|r| {
                        r.rect.contains_rect(end) && r.rect.width() > 300. && r.rect.width() < 420.
                    })
                    .last()
                    .unwrap()
                    .rect;
                assert!(h.ctx.content_rect().contains_rect(card), "{card:?}");
                assert!(
                    !card.intersects(hole) && card.expand(20.).intersects(hole),
                    "{page} {card:?} {hole:?}"
                );
                if !has_button(&h, "Next") {
                    break;
                }
                button(&h, "Next").click();
                h.run();
            }
            button(&h, "Finish").click();
            h.run();
        }
    }
}

#[test]
fn settings_title_tabs_and_compact_permissions() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Settings").click();
    h.run();
    for label in ["Sections & tests", "General", "Admins", "Appearance"] {
        assert!(
            button(&h, label).rect().center().y == button(&h, "Close window").rect().center().y,
            "{label} {:?} close {:?}",
            button(&h, label).rect(),
            button(&h, "Close window").rect()
        );
    }
    h.set_size(egui::vec2(840., 800.));
    h.run();
    button(&h, "More settings").click();
    h.run();
    button(&h, "Admins").click();
    h.run();
    assert!(button(&h, "Admins").rect().center().y == button(&h, "Close window").rect().center().y);
    let mut previous = 0.;
    for w in [1280., 1920.] {
        h.set_size(egui::vec2(w, 900.));
        h.run();
        let left = h.get_by_label("Mark competencies complete").rect().left();
        let right = h
            .get_by_label("Admin: Mark competencies complete")
            .rect()
            .right();
        let width = right - left;
        assert!(width < 660., "permissions width {width}");
        if previous > 0. {
            assert!((width - previous).abs() < 2.);
        }
        previous = width;
    }
}

#[test]
fn outlined_actions_keep_their_shape_and_have_a_subtle_hover() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    let fill = |h: &Harness<'static, TrackerApp>, label: &str| {
        let rect = button(h, label).rect();
        h.output()
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if r.rect.center().distance(rect.center()) < 1.
                        && (r.rect.width() - rect.width()).abs() < 2.
                        && r.corner_radius.nw >= 9
                        && r.stroke.width >= 1. =>
                {
                    Some(r.fill)
                }
                _ => None,
            })
            .expect("rounded outline around the action")
    };
    for dark in [false, true] {
        if dark {
            button(&h, "Switch to dark mode").click();
            h.run();
        }
        button(&h, "Chemistry").click_secondary();
        h.run();
        let before = fill(&h, "Edit section");
        button(&h, "Edit section").hover();
        h.run();
        let after = fill(&h, "Edit section");
        for ch in 0..3 {
            assert!(before[ch].abs_diff(after[ch]) < 18);
        }
        h.key_press(egui::Key::Escape);
        h.run();
        button(&h, "Tutorial").click();
        h.run();
        fill(&h, "End tour");
        button(&h, "End tour").click();
        h.run();
        assert!(!has_button(&h, "End tour"));
    }
}

#[test]
fn settings_active_fill_moves_with_selection_in_both_modes() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    button(&h, "Settings").click();
    h.run();
    for tab in ["General", "Schedule"] {
        button(&h, tab).click();
        h.run();
        for label in ["General", "Schedule"] {
            let rect = button(&h, label).rect();
            let filled = h.output().shapes.iter().any(|item| {
                matches!(&item.shape,
                egui::Shape::Rect(r) if r.rect.center().distance(rect.center())<1. &&
                (r.rect.width()-rect.width()).abs()<1. && r.fill.a()==255)
            });
            assert_eq!(filled, tab == label);
        }
        if tab == "General" {
            button(&h, "Switch to dark mode").click();
            h.run();
        }
    }
}

#[test]
fn admin_account_rows_stay_compact_on_tall_windows() {
    for count in [1, 3] {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session(&dir, 1);
        s.mutate(now_ts(), |d, _| {
            d.admin_accounts = (0..count).map(|i| format!("LAB\\user{i}")).collect();
        })
        .unwrap();
        let mut h = harness(admin_app(s));
        h.set_size(egui::vec2(1280., 1400.));
        go_settings_tab(&mut h, "Appearance");
        button(&h, "Stardew Valley").click();
        h.run();
        button(&h, "Admins").click();
        h.run();
        let mut prev = button(&h, "Add admin").rect().center().y;
        let edits: Vec<_> = h
            .query_all_by_label("Edit account")
            .map(|n| n.rect())
            .collect();
        assert_eq!(edits.len(), count);
        for (i, edit) in edits.iter().enumerate() {
            let name = h.get_by_label(&format!("LAB\\user{i}")).rect();
            let gap = edit.center().y - prev;
            assert!((30.0..80.0).contains(&gap), "Account row spacing: {gap}");
            assert!((name.center().y - edit.center().y).abs() < 2.);
            prev = edit.center().y;
        }
        assert!(h.get_by_label("Permissions").rect().top() - prev < 90.);
    }
}

#[test]
fn manual_admin_editor_adds_edits_removes_and_locks() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = seeded(&dir, 365);
    go_settings_tab(&mut h, "Admins");
    button(&h, "Add admin").click();
    h.run();
    for (field, value) in [("Domain", "LAB"), ("Username", "Jo")] {
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, field)
            .click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, field)
            .type_text(value);
        h.run();
    }
    button(&h, "Grant admin access").click();
    h.run();
    assert_eq!(h.state().session().data().admin_accounts, ["LAB\\Jo"]);
    button(&h, "Edit account").click();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Username")
        .click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("Ann".into()));
    h.run();
    button(&h, "Save account").click();
    h.run();
    assert_eq!(h.state().session().data().admin_accounts, ["LAB\\Ann"]);
    for label in [
        "Edit account",
        "Remove admin",
        "Remove access",
        "Lock admin mode",
    ] {
        button(&h, label).click();
        h.run();
    }
    assert!(h.state().session().data().admin_accounts.is_empty());
    assert!(!has_button(&h, "Add admin"));
}
