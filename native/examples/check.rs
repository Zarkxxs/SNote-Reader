#[path = "../src/engine.rs"]
mod engine;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/worker.rs"]
mod worker;
include!("../src/ui.rs");
use slint::{ComponentHandle, Model};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

fn capture(ui: &Reader, name: &str) {
    if std::env::var("SLINT_BACKEND").as_deref() != Ok("winit-software") {
        return;
    }
    let mut pixels = ui.window().take_snapshot().unwrap();
    for px in pixels.make_mut_bytes().chunks_exact_mut(4) {
        px[3] = 255;
    }
    let output = std::fs::File::create(format!("{name}.png")).unwrap();
    let mut enc = png::Encoder::new(output, pixels.width(), pixels.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(pixels.as_bytes())
        .unwrap();
}

fn main() {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    assert_eq!(paths.len(), 2);
    let destination = std::env::temp_dir().join(format!("snote-check-{}", std::process::id()));
    std::fs::create_dir_all(&destination).unwrap();
    let paths: Vec<_> = paths
        .iter()
        .map(|p| std::path::absolute(p).unwrap())
        .collect();
    println!("Previews {}", destination.display());
    std::env::set_current_dir(&destination).unwrap();
    let ui = Reader::new().unwrap();
    install_icons(&ui);
    let s = Rc::new(RefCell::new(state::State::with_store(
        &ui,
        destination.join("test.json"),
    )));
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    let start = Instant::now();
    let step = std::cell::Cell::new(0);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(240),
        move || {
            let ui = weak.upgrade().unwrap();
            let mut st = s.borrow_mut();
            st.tick(&ui);
            let phase = step.get();
            let ready = ui.get_sheets().iter().any(|p| p.ready);
            println!(
                "{phase} {:?} page {}/{} w={} h={} offset={} ready={} {} {:?}",
                start.elapsed(),
                ui.get_page(),
                ui.get_total(),
                ui.get_view_w(),
                ui.get_view_h(),
                ui.get_offset_y(),
                ready,
                ui.get_message(),
                ui.get_sheets()
                    .iter()
                    .map(|p| p.label.to_string())
                    .collect::<Vec<_>>()
            );
            assert!(start.elapsed().as_secs() < 40);
            if phase != 0 && phase != 1 && phase != 8 && !ready {
                return;
            }
            match phase {
                0 => {
                    ui.set_expanded(true);
                    ui.set_download_path("D:/SNote Reader/Offline files".into());
                    ui.set_custom_downloads(true);
                    ui.set_settings_open(true);
                    capture(&ui, "settings");
                    ui.set_settings_open(false);
                    ui.set_expanded(true);
                    ui.set_signed_in(true);
                    ui.set_email("reader@example.test".into());
                    let rows = [
                        DriveRow {
                            name: "University".into(),
                            detail: "3 files".into(),
                            index: 0,
                            folder: true,
                            cached: false,
                        },
                        DriveRow {
                            name: "Lecture notes.sdocx".into(),
                            detail: "Offline copy".into(),
                            index: 1,
                            folder: false,
                            cached: true,
                        },
                    ];
                    ui.set_entries(slint::ModelRc::from(rows.as_slice()));
                    ui.set_folder_name("My library".into());
                    ui.set_cloud_status("Downloading notes.pdf   50%   1.0 MB / 2.0 MB".into());
                    ui.set_progress(0.5);
                    ui.set_edit_label("New folder".into());
                    st.open(&ui, paths[0].clone());
                }
                1 | 8 => {
                    if !ready || !ui.get_message().is_empty() {
                        return;
                    }
                }
                2 => {
                    assert_eq!(ui.get_total(), 11);
                    capture(&ui, "folder");
                    ui.set_import_files(slint::ModelRc::from(
                        &[
                            "Lecture notes.sdocx".into(),
                            "Assignment.pdf".into(),
                            "Review.sdocx".into(),
                        ][..],
                    ));
                    ui.set_destinations(slint::ModelRc::from(
                        &["".into(), "Coursework".into(), "University".into()][..],
                    ));
                    ui.set_destination("University".into());

                    ui.set_edit_label("".into());
                    ui.set_import_files(slint::ModelRc::default());
                    ui.set_expanded(false);
                    ui.set_ink_open(true);
                    assert!(ui.get_inks().row_count() > 0);
                    ui.set_ink_width(175.);
                    st.ink_action(&ui, -2);
                    st.ink_action(&ui, 0x20bb82);
                    assert_eq!(ui.get_ink_target(), 0x20bb82);

                    st.go(&ui, 6);
                }
                3 => {
                    assert_eq!(ui.get_page(), 6);
                    capture(&ui, "ink");
                    st.ink_action(&ui, -1);
                    assert_eq!(ui.get_ink_width(), 100.);
                    let first = ui.get_ink_source();
                    assert_eq!(ui.get_ink_target(), first);
                    if let Some(second) = ui.get_inks().row_data(1) {
                        ui.set_swap_mode(true);
                        st.ink_action(&ui, second.code);
                        assert_eq!(ui.get_ink_target(), second.code);
                        ui.set_ink_source(second.code);
                        st.ink_action(&ui, -4);
                        assert_eq!(ui.get_ink_target(), first);
                    }
                    ui.set_ink_open(false);
                    st.zoom(&ui, 30);
                    st.mark(&ui);
                    ui.set_bookmarks_view(true);
                    ui.set_expanded(true);
                    st.rename_bookmark(&ui, 6, "Scheduling algorithms");
                }
                4 => {
                    st.toggle(&ui);
                    ui.set_theme(2);
                    ui.set_renaming(6);
                    ui.set_draft("Scheduling algorithms".into());
                }
                5 => {
                    capture(&ui, "rename");
                    assert_eq!(ui.get_page(), 6);
                    ui.set_import_files(slint::ModelRc::from(
                        &["Lecture notes.sdocx".into(), "Assignment.pdf".into()][..],
                    ));
                    ui.set_create_folder(true);
                    ui.set_new_folder("Semester 2".into());

                    ui.set_renaming(0);
                    ui.set_import_files(slint::ModelRc::default());
                    st.style(&ui, (ui.get_mode() + 1) % 3);
                }
                6 => {
                    st.toggle(&ui);
                    st.go(&ui, 3);
                    st.mark(&ui);
                    st.rename_bookmark(&ui, 3, "Temporary");
                    st.go(&ui, 1);
                    ui.set_renaming(3);
                    st.delete_bookmark(&ui, 3);
                    assert_eq!(ui.get_page(), 1);
                    assert_eq!(ui.get_renaming(), 0);
                    assert_eq!(ui.get_markers().row_count(), 1);
                    st.flush(&ui);
                    let saved: serde_json::Value =
                        serde_json::from_slice(&std::fs::read("test.json").unwrap()).unwrap();
                    assert!(
                        saved
                            .as_object()
                            .unwrap()
                            .values()
                            .any(|entry| entry["marks"] == serde_json::json!([6])
                                && entry["names"]["6"] == "Scheduling algorithms"
                                && entry["names"].get("3").is_none())
                    );
                }
                7 => {
                    ui.set_expanded(false);
                    st.open(&ui, paths[1].clone());
                }
                9 => {
                    assert!(ui.get_pdf());
                    assert_eq!(ui.get_total(), 11);
                    capture(&ui, "pdf");
                    ui.set_expanded(true);
                    ui.set_bookmarks_view(false);
                    ui.set_cloud_status("".into());
                    ui.set_progress(-1.);
                    ui.set_theme(1);
                    st.go(&ui, 9);
                }
                10 => {
                    assert_eq!(ui.get_page(), 9);
                    if !ui.get_sheets().iter().any(|p| p.ready) {
                        return;
                    }
                    capture(&ui, "library");
                    st.mark(&ui);
                    st.rename_bookmark(&ui, 9, "Priority queues");
                    st.go(&ui, 4);
                    st.mark(&ui);
                    st.rename_bookmark(&ui, 4, "First come, first served");
                    st.go(&ui, 1);
                    st.mark(&ui);
                    st.rename_bookmark(&ui, 1, "Scheduling basics");
                    ui.set_bookmarks_view(true);
                    ui.set_theme(2);
                    st.flush(&ui);
                }
                11 => {
                    if !ui.get_sheets().iter().any(|p| p.ready) {
                        return;
                    }
                    capture(&ui, "bookmarks");
                    ui.set_bookmarks_view(false);
                    ui.set_import_files(slint::ModelRc::from(
                        &["Lecture notes.sdocx".into(), "Assignment.pdf".into()][..],
                    ));
                    ui.set_create_folder(true);
                    ui.set_new_folder("Semester 2".into());
                }
                12 => {
                    capture(&ui, "import");
                    ui.set_import_files(slint::ModelRc::default());
                    st.open(&ui, paths[0].clone());
                }
                13 => {
                    if ui.get_pdf() {
                        return;
                    }
                    assert_eq!(ui.get_page(), 1);
                    let saved = ui.get_markers().row_data(0).unwrap();
                    assert_eq!(saved.page, 6);
                    assert_eq!(saved.title.as_str(), "Scheduling algorithms");
                    st.rename_bookmark(&ui, 6, "  ");
                    assert_eq!(
                        ui.get_markers().row_data(0).unwrap().title.as_str(),
                        "Page 6"
                    );
                    println!("PASS");
                    ui.hide().unwrap();
                }
                _ => {}
            }
            step.set(phase + 1);
        },
    );
    ui.run().unwrap();
}
