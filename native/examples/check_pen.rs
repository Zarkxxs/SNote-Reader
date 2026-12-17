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

fn main() {
    let ui = Reader::new().unwrap();
    install_icons(&ui);
    let path = std::env::args_os().nth(1).expect("Supply an SDOCX file");
    let store = std::env::temp_dir().join(format!("ink-check-{}.json", std::process::id()));
    let app = Rc::new(RefCell::new(state::State::with_store(&ui, store)));
    let work = store_dir();
    let original = work.join("sample.sdocx");
    std::fs::copy(path, &original).unwrap();
    app.borrow_mut().open(&ui, original.clone());
    let weak = ui.as_weak();
    let a = app.clone();

    ui.on_stroke(move |p, x, y, e| a.borrow_mut().stroke(&weak.unwrap(), p, x, y, e));
    ui.set_expanded(false);
    ui.set_continuous(false);
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    let t = Cell::new(0);
    let ok = Rc::new(Cell::new(false));
    let done = ok.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(60),
        move || {
            let ui = weak.unwrap();
            app.borrow_mut().tick(&ui);
            t.set(t.get() + 1);
            if t.get() > 400 {
                slint::quit_event_loop().unwrap();
                return;
            }
            if !ui.get_sheets().row_data(0).is_some_and(|s| s.ready) {
                if ui.get_drawing()&&t.get()<6 {t.set(0);}
                return;
            }
            if !ui.get_drawing() {
                assert!(!ui.get_pen_dirty());
                app.borrow_mut().pen_command(&ui,if std::env::var_os("COPY_TEST").is_some(){2}else{1});
                assert!(ui.get_drawing(),"{}",ui.get_pen_error());
                t.set(0);
                return;
            }
            let position = LogicalPosition::new(300. + t.get() as f32 * 12., 265.);
            let button = PointerEventButton::Left;
            match t.get() {
                3 if std::env::var_os("MOVE_TEST").is_some()=>{
                    let mut a=app.borrow_mut();
                    a.pen_command(&ui,10);
                    a.stroke(&ui,0,0.4,0.55,0);
                    a.stroke(&ui,0,0.1,0.25,1);
                    a.stroke(&ui,0,0.1,0.25,2);
                    assert!(ui.get_pen_undo());
                    a.pen_command(&ui,0);
                    assert!(!ui.get_pen_dirty());
                    a.pen_command(&ui,10);
                    a.stroke(&ui,0,0.4,0.55,0);
                    a.stroke(&ui,0,0.3,0.25,2);
                    assert!(ui.get_photo_selected());
                    a.stroke(&ui,0,0.65,0.377,0);
                    a.stroke(&ui,0,0.4,0.2885,2);
                    a.pen_command(&ui,11);
                    assert!(!ui.get_photo_selected());
                    a.pen_command(&ui,0);
                    a.pen_command(&ui,8);
                }
                5 => {
                    if std::env::var_os("PEN_CAPTURE").is_some(){
                     let snap=ui.window().take_snapshot().unwrap();
                     let h=(101.*ui.window().scale_factor()) as u32;
                     let mut enc=png::Encoder::new(std::fs::File::create("editor-tools.png").unwrap(),snap.width(),h);
                     enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);
                     enc.write_header().unwrap().write_image_data(&snap.as_bytes()[..(h*snap.width()*4) as usize]).unwrap();
                    }
                    ui.window()
                        .dispatch_event(WindowEvent::PointerMoved { position });
                    ui.window()
                        .dispatch_event(WindowEvent::PointerPressed { position, button });
                }
                6..=15 => ui
                    .window()
                    .dispatch_event(WindowEvent::PointerMoved { position }),
                16 => ui
                    .window()
                    .dispatch_event(WindowEvent::PointerReleased { position, button }),
                18 => {
                    assert!(ui.get_pen_dirty());
                    assert!(
                        ui.get_sheets()
                            .row_data(0)
                            .unwrap()
                            .handwriting
                            .size()
                            .width
                            > 0
                    );
                    ui.set_erasing(true);
                    let position = LogicalPosition::new(420., 265.);
                    for event in [
                        WindowEvent::PointerMoved { position },
                        WindowEvent::PointerPressed { position, button },
                        WindowEvent::PointerReleased { position, button },
                    ] {
                        ui.window().dispatch_event(event);
                    }
                    assert!(ui.get_pen_undo());
                    app.borrow_mut().pen_command(&ui, 0);
                    assert!(ui.get_pen_dirty());
                    println!("Erased and restored stroke");
                    ui.set_erasing(false);
                    ui.set_lasso(true);
                    for (x,y,e) in [(0.,0.,0),(1.,0.,1),(1.,1.,1),(0.,1.,1),(0.,0.,2)]{app.borrow_mut().stroke(&ui,0,x,y,e);}
                    assert!(ui.get_selected_count()>1);
                    app.borrow_mut().tick(&ui);
                    let selected=ui.get_sheets().row_data(0).unwrap().handwriting.to_rgba8().unwrap();
                    assert!(selected.as_slice().iter().any(|p|p.b>210 && p.r<65 && p.g<140 && p.a>190),"No dashed selection rendered");
                    ui.set_pen_color(0x12ab45);
                    app.borrow_mut().pen_command(&ui,6);
                    app.borrow_mut().tick(&ui);
                    assert_eq!(ui.get_selected_count(),0);
                    let cleared=ui.get_sheets().row_data(0).unwrap().handwriting.to_rgba8().unwrap();
                    assert!(!cleared.as_slice().iter().any(|p|p.b>210 && p.r<65 && p.g<140 && p.a>190));
                    println!("Selection border appeared and cleared");
                    ui.set_ink_width(150.);
                    app.borrow_mut().ink_action(&ui,-2);
                }
                n if n>35 && ui.get_autosave()=="Saved"=>{
                    let copy=std::env::var_os("COPY_TEST").is_some();
                    let edited=if copy{work.join("sample modified.sdocx")}else{original.clone()};
                    let saved=sdocx::parse(&edited).unwrap();
                    if std::env::var_os("MOVE_TEST").is_some(){
                        let p=&saved.pages[0];
                        let (_,rect,_)=p.objects.iter().find_map(|o|engine::ink_metrics::photo(&saved,o,p.width as f32,p.height as f32)).unwrap();
                        assert!((rect[0]-0.15).abs()<0.001 && (rect[1]-0.2).abs()<0.001 && (rect[2]-0.4).abs()<0.001);
                        println!("Moved, resized, deleted and restored reopened image with autosave");
                    }
                    let check=saved.pages[0].strokes().into_iter().last().unwrap();
                    let expected=ui.get_pen_size() as f32*1.5*saved.pages[0].width as f32/1000.;
                    assert!((check.pen_width-expected).abs()<0.001);
                    println!("Saved width verified at 150%");
                    let c=check.color.as_ref().unwrap();
                    assert_eq!((c.r,c.g,c.b),(0x12,0xab,0x45));
                    println!("Automatic save and lasso recolor verified");
                    app.borrow_mut().pen_command(&ui, 0);
                    app.borrow_mut().pen_command(&ui, 4);
                    assert!(!ui.get_pen_dirty(), "{}", ui.get_pen_error());
                    assert!(!work.join("sample.sdocx.ink.json").exists());
                    let doc = sdocx::parse(&edited).unwrap();
                    let last = doc.pages[0].strokes().into_iter().last().unwrap();
                    println!("Native stroke points: {}", last.points.len());
                    assert!(last.points.len() >= 11);
                    assert_eq!(!copy,
                        std::fs::read_dir(&work)
                            .unwrap()
                            .flatten()
                            .any(|e| e.path().extension().is_some_and(|ext| ext == "bak"))
                    );
                    done.set(true);
                    slint::quit_event_loop().unwrap();
                }
                _ => {}
            }
        },
    );
    ui.run().unwrap();
    assert!(ok.get());
}
fn store_dir() -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("pen-test-{}", std::process::id()));
    std::fs::create_dir(&p).unwrap();
    p
}
