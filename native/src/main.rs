#![cfg_attr(windows, windows_subsystem = "windows")]
mod auth;
mod catalog;
mod cloud;
mod drive;
mod engine;
mod state;
mod worker;
include!("ui.rs");

use slint::ComponentHandle;
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};

fn main() {
    if let Err(error) = run() {
        rfd::MessageDialog::new()
            .set_title("SNote Reader")
            .set_description(error.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

fn run() -> engine::Result<()> {
    let ui = Reader::new()?;
    install_icons(&ui);
    let app = Rc::new(RefCell::new(state::State::new(&ui)));
    if let Some(path) = std::env::args_os().nth(1) {
        app.borrow_mut().open(&ui, PathBuf::from(path));
    }
    let weak = ui.as_weak();
    let owner = app.clone();
    ui.on_choose(move || {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Samsung Notes and PDF", &["sdocx", "pdf"])
            .pick_file()
        {
            if let Some(window) = weak.upgrade() {
                owner.borrow_mut().open(&window, path);
            }
        }
    });
    macro_rules! connect {
        ($event:ident,$method:ident $(,$param:ident)?)=>{
            {
                let weak=ui.as_weak();
                let owner=app.clone();
                ui.$event(move|$($param)?|if let Some(window)=weak.upgrade(){owner.borrow_mut().$method(&window $(,$param)?);});
            }
        }
    }
    connect!(on_pen_command, pen_command, action);
    let weak = ui.as_weak();
    let owner = app.clone();
    ui.on_stroke(move |page, x, y, event| {
        if let Some(window) = weak.upgrade() {
            owner.borrow_mut().stroke(&window, page, x, y, event);
        }
    });
    let weak = ui.as_weak();
    let edit_owner=app.clone();
    ui.window().on_close_requested(move || {
        if weak.upgrade().is_some_and(|ui|!edit_owner.try_borrow_mut().is_ok_and(|mut s|s.flush_edits(&ui))){
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        slint::CloseRequestResponse::HideWindow
    });
    connect!(on_go, go, page);
    connect!(on_zoom_by, zoom, delta);
    connect!(on_toggle, toggle);
    connect!(on_mark, mark);
    connect!(on_delete_bookmark, delete_bookmark, page);
    let weak = ui.as_weak();
    let owner = app.clone();
    ui.on_rename_bookmark(move |page, title| {
        if let Some(window) = weak.upgrade() {
            owner
                .borrow_mut()
                .rename_bookmark(&window, page, title.as_str());
        }
    });
    connect!(on_ink_action, ink_action, code);
    connect!(on_style_page, style, mode);
    let drive = Rc::new(RefCell::new(cloud::Cloud::new(&ui)));
    let actions = drive.clone();
    let weak = ui.as_weak();
    let state = app.clone();
    ui.on_cloud(move |action, index| {
        if let Some(ui) = weak.upgrade() {
            actions
                .borrow_mut()
                .command(&ui, &mut state.borrow_mut(), action.as_str(), index);
        }
    });
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let owner = app.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(24),
        move || {
            if let Some(window) = weak.upgrade() {
                if let Ok(mut app) = owner.try_borrow_mut() {
                    drive.borrow_mut().tick(&window, &mut app);
                    app.tick(&window);
                }
            }
        },
    );
    ui.run()?;
    app.borrow_mut().flush(&ui);
    Ok(())
}
