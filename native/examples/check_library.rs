//! Run with a windowing session to exercise gallery hit testing using synthetic notes.
include!("../src/ui.rs");
use slint::{
    ComponentHandle, LogicalPosition,
    platform::{PointerEventButton, WindowEvent},
};
use std::{cell::Cell, rc::Rc, time::Duration};

fn main() {
    let ui = Reader::new().unwrap();
    install_icons(&ui);
    ui.set_cards(slint::ModelRc::from(
        vec![Card {
            title: "Test note".into(),
            index: -1,
            ..Default::default()
        }]
        .as_slice(),
    ));
    let hit = Rc::new(Cell::new(false));
    let clicked = hit.clone();
    ui.on_cloud(move |cmd, n| clicked.set(cmd == "local" && n == 0));
    ui.set_theme(2);
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    let original_height = Cell::new(0.);
    let step = Cell::new(0);
    let errors = Rc::new(Cell::new(0));
    let failures = errors.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(45),
        move || {
            let ui = weak.upgrade().unwrap();
            let n = step.get();
            step.set(n + 1);
            if n < 5 {
                return;
            }
            let pos = |x, y| {
                let position = LogicalPosition::new(x, y);
                let button = PointerEventButton::Left;
                for event in [
                    WindowEvent::PointerMoved { position },
                    WindowEvent::PointerPressed { position, button },
                    WindowEvent::PointerReleased { position, button },
                ] {
                    ui.window().dispatch_event(event);
                }
            };
            if n < 65 {
                let index = (n - 5) % 3;
                pos(70., 80. + 44. * index as f32);
                if ui.get_section() != index {
                    failures.set(failures.get() + 1);
                }
                return;
            }
            if n == 65 {
                pos(320., 200.);
                ui.set_library(false);
                ui.set_file("Test note".into());
                ui.set_total(10);
                ui.set_markers(slint::ModelRc::from(
                    vec![
                        Bookmark {
                            page: 1,
                            title: "Page 1".into(),
                        },
                        Bookmark {
                            page: 2,
                            title: "Scheduling".into(),
                        },
                    ]
                    .as_slice(),
                ));
            } else if n == 70 {
                original_height.set(ui.get_view_h());
                let w = ui.window().size().width as f32 / ui.window().scale_factor();
                pos(w - 26., 26.);
            } else if n == 75 || n == 85 {
                if !ui.get_extra() || ui.get_view_h() != original_height.get() {
                    failures.set(failures.get() + 1);
                }
                let w = ui.window().size().width as f32 / ui.window().scale_factor();
                if n == 75 {
                    pos(w - 162., 49. + 14. + 152. + 43.);
                } else {
                    if ui.get_theme() != 1 {
                        failures.set(failures.get() + 1);
                    }
                    pos(70., 45.);
                }
            } else if n == 90 {
                if ui.get_extra() {
                    failures.set(failures.get() + 1);
                }

                slint::quit_event_loop().unwrap();
            }
        },
    );
    ui.run().unwrap();
    assert_eq!(errors.get(), 0, "Navigation failed");
    assert!(hit.get(), "Library tile was not activated");
}
