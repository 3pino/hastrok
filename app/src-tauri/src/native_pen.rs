//! A plain GTK window that draws the pen's line with cairo, without a web view: what the writing feels
//! like with the least in between. Also shows what GTK reports of the pen (source and pressure).

use std::{cell::RefCell, rc::Rc};

use gtk::{cairo, gdk, glib, prelude::*};

#[derive(Default)]
struct Writing {
    surface: Option<cairo::ImageSurface>,
    last: Option<(f64, f64)>,
    started: u32,
    points: u32,
    lines: u32,
    source: String,
    pressure_min: Option<f64>,
    pressure_max: f64,
    rates: Vec<u32>,
}

fn line_width(pressure: Option<f64>, follow: bool) -> f64 {
    match pressure {
        Some(p) if follow => 3.0 * (0.3 + 1.4 * p.clamp(0.0, 1.0)),
        _ => 3.0,
    }
}

/// Draw one segment onto the kept picture and repaint only the area it covers.
fn segment(area: &gtk::DrawingArea, writing: &mut Writing, to: (f64, f64), width: f64) {
    let (Some(surface), Some(from)) = (writing.surface.as_ref(), writing.last) else {
        return;
    };
    let Ok(cr) = cairo::Context::new(surface) else {
        return;
    };
    cr.set_source_rgb(0.125, 0.129, 0.141);
    cr.set_line_width(width);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.move_to(from.0, from.1);
    cr.line_to(to.0, to.1);
    let _ = cr.stroke();
    surface.flush();
    let left = (from.0.min(to.0) - width).floor() as i32;
    let top = (from.1.min(to.1) - width).floor() as i32;
    let right = (from.0.max(to.0) + width).ceil() as i32;
    let bottom = (from.1.max(to.1) + width).ceil() as i32;
    area.queue_draw_area(left, top, right - left, bottom - top);
}

fn note(writing: &mut Writing, event: &gdk::Event) -> Option<f64> {
    writing.source = event
        .source_device()
        .map(|device| match device.source() {
            gdk::InputSource::Pen => "ペン",
            gdk::InputSource::Eraser => "ペンの消しゴム", // check-typos:ignore (the eraser)
            gdk::InputSource::Mouse => "マウス",
            gdk::InputSource::Touchscreen => "指",
            _ => "その他",
        })
        .unwrap_or("不明")
        .to_owned();
    let pressure = event.axis(gdk::AxisUse::Pressure);
    if let Some(p) = pressure {
        writing.pressure_min = Some(writing.pressure_min.map_or(p, |min| min.min(p)));
        writing.pressure_max = writing.pressure_max.max(p);
    }
    pressure
}

pub fn open(app: tauri::AppHandle, follow_pressure: bool) {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Hastrok 試作: ネイティブの線");
    window.set_default_size(1280, 900);
    window.maximize();

    let label = gtk::Label::new(Some("ここに書いてください。Esc で閉じます"));
    let area = gtk::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.add_events(
        gdk::EventMask::BUTTON_PRESS_MASK
            | gdk::EventMask::BUTTON_RELEASE_MASK
            | gdk::EventMask::POINTER_MOTION_MASK,
    );
    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    column.pack_start(&label, false, false, 4);
    column.pack_start(&area, true, true, 0);
    window.add(&column);

    let writing = Rc::new(RefCell::new(Writing::default()));

    // Every motion event, not one per frame
    area.connect_realize(|area| {
        if let Some(window) = area.window() {
            window.set_event_compression(false);
        }
    });

    let state = writing.clone();
    area.connect_size_allocate(move |area, size| {
        let scale = area.scale_factor();
        let Ok(surface) = cairo::ImageSurface::create(
            cairo::Format::ARgb32,
            size.width() * scale,
            size.height() * scale,
        ) else {
            return;
        };
        surface.set_device_scale(f64::from(scale), f64::from(scale));
        let mut writing = state.borrow_mut();
        if let Ok(cr) = cairo::Context::new(&surface) {
            cr.set_source_rgb(1.0, 1.0, 1.0);
            let _ = cr.paint();
            if let Some(old) = writing.surface.as_ref() {
                let _ = cr.set_source_surface(old, 0.0, 0.0);
                let _ = cr.paint();
            }
        }
        writing.surface = Some(surface);
    });

    let state = writing.clone();
    area.connect_draw(move |_, cr| {
        if let Some(surface) = state.borrow().surface.as_ref() {
            let _ = cr.set_source_surface(surface, 0.0, 0.0);
            let _ = cr.paint();
        }
        glib::Propagation::Proceed
    });

    let state = writing.clone();
    area.connect_button_press_event(move |area, event| {
        if event.button() == 1 {
            let mut writing = state.borrow_mut();
            let pressure = note(&mut writing, event);
            writing.last = Some(event.position());
            writing.started = event.time();
            writing.points = 1;
            let width = line_width(pressure, follow_pressure);
            segment(area, &mut writing, event.position(), width);
        }
        glib::Propagation::Stop
    });

    let state = writing.clone();
    let text = label.clone();
    area.connect_motion_notify_event(move |area, event| {
        let mut writing = state.borrow_mut();
        if writing.last.is_some() {
            let pressure = note(&mut writing, event);
            let width = line_width(pressure, follow_pressure);
            segment(area, &mut writing, event.position(), width);
            writing.last = Some(event.position());
            writing.points += 1;
        }
        glib::Propagation::Stop
    });

    let state = writing.clone();
    area.connect_button_release_event(move |_, event| {
        if event.button() == 1 {
            let mut writing = state.borrow_mut();
            writing.last = None;
            writing.lines += 1;
            let ms = event.time().saturating_sub(writing.started);
            if ms > 100 {
                let rate = writing.points * 1000 / ms;
                writing.rates.push(rate);
                let pressure = match writing.pressure_min {
                    Some(min) => format!("{min:.2}〜{:.2}", writing.pressure_max),
                    None => "なし".to_owned(),
                };
                text.set_text(&format!(
                    "入力: {}　筆圧: {pressure}　受信: {rate} 回/秒　Esc で閉じます",
                    writing.source
                ));
            }
        }
        glib::Propagation::Stop
    });

    window.connect_key_press_event(|window, event| {
        if event.keyval() == gdk::keys::constants::Escape {
            window.close();
        }
        glib::Propagation::Proceed
    });

    window.connect_destroy(move |_| {
        let writing = writing.borrow();
        if writing.lines == 0 {
            return;
        }
        let entry = serde_json::json!({
            "type": "window",
            "source": writing.source,
            "lines": writing.lines,
            "pressureMin": writing.pressure_min,
            "pressureMax": writing.pressure_max,
            "rates": writing.rates,
        });
        if let Err(error) = crate::perf::append(&app, &entry.to_string()) {
            eprintln!("failed to log the native line: {error}");
        }
    });

    window.show_all();
}
