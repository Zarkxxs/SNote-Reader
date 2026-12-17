//! Run against a sample SDOCX with visible ink on page one.
#[path = "../src/engine.rs"]
mod engine;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/worker.rs"]
mod worker;
include!("../src/ui.rs");
use slint::{
    ComponentHandle, LogicalPosition, Model,
    platform::{PointerEventButton, WindowEvent},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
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
    let ui = Reader::new().unwrap();
    install_icons(&ui);
    let path = std::env::args_os().nth(1).expect("Supply an SDOCX file");
    let store = std::env::temp_dir().join(format!("ink-check-{}.json", std::process::id()));
    let app = Rc::new(RefCell::new(state::State::with_store(&ui, store)));
    app.borrow_mut().open(&ui, path.into());
    let weak = ui.as_weak();
    let a = app.clone();
    ui.on_ink_action(move |code| a.borrow_mut().ink_action(&weak.unwrap(), code));
    ui.set_expanded(false);
    ui.set_continuous(false);
    let weak = ui.as_weak();
    let phase = Rc::new(Cell::new(0));
    let step = phase.clone();
    let timer = slint::Timer::default();
    let ticks = Cell::new(0);
    let baseline = RefCell::new(Vec::new());
    let thick = RefCell::new(Vec::new());
    let max_x = Cell::new(0.);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let ui = weak.unwrap();
            app.borrow_mut().tick(&ui);
            ticks.set(ticks.get() + 1);
            if ticks.get() > 300 {
                slint::quit_event_loop().unwrap();
                return;
            }
            if ui.get_total() == 0 {
                return;
            }
            if !ui.get_ink_open() {
                ui.set_ink_open(true);
                ui.set_zoom(80);
                return;
            }
            let Some(sheet) = ui.get_sheets().row_data(0) else {
                return;
            };
            if !sheet.ready || ticks.get() < 15 {
                return;
            }
            let pixels = sheet.pixels.to_rgba8_premultiplied().unwrap();
            let data = pixels.as_bytes();
            let drag = |x: f32| {
                let position = LogicalPosition::new(x, 107.);
                let button = PointerEventButton::Left;
                for event in [
                    WindowEvent::PointerMoved { position },
                    WindowEvent::PointerPressed { position, button },
                    WindowEvent::PointerMoved {
                        position: LogicalPosition::new(x + 300., 107.),
                    },
                    WindowEvent::PointerReleased {
                        position: LogicalPosition::new(x + 300., 107.),
                        button,
                    },
                ] {
                    ui.window().dispatch_event(event);
                }
            };
            let click = |x: f32, y: f32| {
                let position = LogicalPosition::new(
                    ui.window().size().width as f32 / ui.window().scale_factor() - 372. + x,
                    67. + y,
                );
                let button = PointerEventButton::Left;
                for event in [
                    WindowEvent::PointerMoved { position },
                    WindowEvent::PointerPressed { position, button },
                    WindowEvent::PointerReleased { position, button },
                ] {
                    ui.window().dispatch_event(event);
                }
            };
            match step.get() {
                0 => {
                    if std::env::var_os("INK_CAPTURE").is_some() { capture(&ui,"ink-before"); }
                    *baseline.borrow_mut() = data.to_vec();
                    let right =
                        (ui.window().size().width as f32 / ui.window().scale_factor()) as i32;
                    for x in (right - 330..right - 100).step_by(20) {
                        drag(x as f32);
                        if ui.get_ink_width() == 250. {
                            max_x.set(x as f32);
                            break;
                        }
                    }
                    println!("First maximum: {} at {}", ui.get_ink_width(), max_x.get());
                    step.set(1);
                }
                1 if data != baseline.borrow().as_slice() && ui.get_ink_width() == 250. => {
                    *thick.borrow_mut() = data.to_vec();
                    ui.invoke_ink_action(-1);
                    println!("Reset: {}", ui.get_ink_width());
                    step.set(2);
                }
                2 if data == baseline.borrow().as_slice() && ui.get_ink_width() == 100. => {
                    drag(max_x.get());
                    println!("Same position after reset: {}", ui.get_ink_width());
                    step.set(3);
                }
                3 if data == thick.borrow().as_slice() && ui.get_ink_width() == 250. => {
                    println!("Rendered pixels match at both widths");
                    step.set(4);
                    let picker = ui.global::<InkColors>();
                    assert_eq!(picker.invoke_parse("#ab67FE".into()), 0xab67fe);
                    assert_eq!(picker.invoke_parse("foobar".into()), -1);
                    if std::env::var_os("INK_CAPTURE").is_some() {
                        capture(&ui, "ink-menu");
                    }
                    click(240., 228.);
                }
                4 => {
                    if std::env::var_os("INK_CAPTURE").is_some() {
                        capture(&ui, "ink-picker");
                    }
                    click(100., 218.);
                    click(212., 100.);
                    assert_eq!(ui.get_ink_target(), ui.get_ink_source());
                    click(240., 336.);
                    step.set(5);
                }
                5 => {
                    assert_ne!(ui.get_ink_target(), ui.get_ink_source());
                    assert_eq!(ui.get_ink_width(), 250.);
                    let custom = ui.get_ink_target();
                    ui.set_swap_mode(true);
                    ui.invoke_ink_action(-4);
                    assert!(ui.get_targets().iter().any(|swatch| swatch.code == custom));
                    ui.invoke_ink_action(-3);
                    assert_eq!(ui.get_ink_target(), ui.get_ink_source());
                    println!("Custom color applied, available to swap, and restored");
                    step.set(6);
                    slint::quit_event_loop().unwrap();
                }
                _ => {}
            }
        },
    );
    ui.run().unwrap();
    assert_eq!(phase.get(), 6);
}
