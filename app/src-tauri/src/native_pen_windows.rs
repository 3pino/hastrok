//! A plain Win32 window that draws the pen's line with GDI+, without a web view: what the writing feels
//! like with the least in between. Also shows what Windows reports of the pen (source and pressure).

use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Gdi::{
            BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
            EndPaint, FillRect, GetDC, GetStockObject, ReleaseDC, ScreenToClient, SelectObject,
            HBITMAP, HDC, PAINTSTRUCT, SRCCOPY, WHITE_BRUSH,
        },
        GdiPlus::{
            DashCapRound, GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush,
            GdipDeleteGraphics, GdipDeletePen, GdipDrawLine, GdipFillEllipse,
            GdipSetPenLineCap197819, GdipSetSmoothingMode, GdiplusShutdown, GdiplusStartup,
            GdiplusStartupInput, LineCapRound, SmoothingModeAntiAlias, UnitPixel,
        },
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::{
            KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE},
            Pointer::{
                GetPointerInfo, GetPointerInfoHistory, GetPointerPenInfo, GetPointerPenInfoHistory,
                GetPointerType, POINTER_INFO, POINTER_PEN_INFO,
            },
        },
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
            GetMessageExtraInfo, GetMessageTime, GetMessageW, LoadCursorW, PostQuitMessage,
            RegisterClassExW, SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage,
            CW_USEDEFAULT, IDC_CROSS, MSG, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE,
            PT_PEN, PT_TOUCH, SW_SHOWMAXIMIZED, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
            WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_POINTERCAPTURECHANGED,
            WM_POINTERDOWN, WM_POINTERUP, WM_POINTERUPDATE, WM_SIZE, WNDCLASSEXW,
            WS_OVERLAPPEDWINDOW,
        },
    },
};

/// The color of the ink, as ARGB.
const INK: u32 = 0xFF20_2124;
/// The pointer id the mouse writes with; Windows numbers pens and fingers from small numbers.
const MOUSE: u32 = u32::MAX;
/// Asked by Windows before it reads a gesture into what the pen does; the answer turns off press and hold,
/// the tap and barrel button effects and flicks, which delay the start of a line.
const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;
const NO_PEN_GESTURES: LRESULT = 0x0000_0001 | 0x0000_0008 | 0x0000_0010 | 0x0001_0000;
const TITLE: &str = "Hastrok 試作: ネイティブの線";

static OPEN: AtomicBool = AtomicBool::new(false);

struct Writing {
    app: tauri::AppHandle,
    follow_pressure: bool,
    /// The picture of the lines, as large as the window.
    canvas: HDC,
    bitmap: HBITMAP,
    size: (i32, i32),
    scale: f32,
    /// The pen, finger or mouse that is writing, and where it was last.
    writing: Option<(u32, f32, f32)>,
    started: u32,
    points: u32,
    lines: u32,
    source: &'static str,
    pressure_min: Option<f64>,
    pressure_max: f64,
    rates: Vec<u32>,
}

/// One position of the pen.
#[derive(Clone, Copy)]
struct Sample {
    x: f32,
    y: f32,
    time: u32,
    pressure: Option<f64>,
}

thread_local! {
    static STATE: RefCell<Option<Writing>> = const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Run `f` on the state of this window's thread, unless a message arrives while it is already in use.
fn with<R>(f: impl FnOnce(&mut Writing) -> R) -> Option<R> {
    STATE.with(|state| state.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn open(app: tauri::AppHandle, follow_pressure: bool) {
    if OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    // Its own thread and message loop, apart from the app's
    std::thread::spawn(move || {
        // SAFETY: the window and everything it uses live on this thread
        unsafe { run(app, follow_pressure) };
        OPEN.store(false, Ordering::SeqCst);
    });
}

unsafe fn run(app: tauri::AppHandle, follow_pressure: bool) {
    let mut token = 0;
    let input = GdiplusStartupInput {
        GdiplusVersion: 1,
        ..zeroed()
    };
    if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
        eprintln!("failed to start GDI+");
        return;
    }
    let instance = GetModuleHandleW(null());
    let class_name = wide("HastrokNativePen");
    let mut class: WNDCLASSEXW = zeroed();
    class.cbSize = size_of::<WNDCLASSEXW>() as u32;
    class.lpfnWndProc = Some(window_proc);
    class.hInstance = instance;
    class.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
    class.lpszClassName = class_name.as_ptr();
    // Fails without harm when the class is there from an earlier window
    RegisterClassExW(&class);
    STATE.set(Some(Writing {
        app,
        follow_pressure,
        canvas: null_mut(),
        bitmap: null_mut(),
        size: (0, 0),
        scale: 1.0,
        writing: None,
        started: 0,
        points: 0,
        lines: 0,
        source: "不明",
        pressure_min: None,
        pressure_max: 0.0,
        rates: Vec::new(),
    }));
    let title = wide(&format!("{TITLE}　Esc で閉じます"));
    let window = CreateWindowExW(
        0,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1280,
        900,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if window.is_null() {
        eprintln!("failed to open the window of the native line");
    } else {
        ShowWindow(window, SW_SHOWMAXIMIZED);
        SetForegroundWindow(window);
        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    GdiplusShutdown(token);
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let pointer = (wparam & 0xFFFF) as u32;
    match message {
        WM_SIZE => resize(window),
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(window),
        WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
            // Not handed on while writing, so that Windows makes no mouse messages of it
            if !pointed(window, message, pointer) {
                return DefWindowProcW(window, message, wparam, lparam);
            }
        }
        WM_POINTERCAPTURECHANGED => end(window, pointer, None),
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => moused(window, message, lparam),
        WM_TABLET_QUERYSYSTEMGESTURESTATUS => return NO_PEN_GESTURES,
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            DestroyWindow(window);
        }
        WM_DESTROY => {
            finish();
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    0
}

unsafe fn resize(window: HWND) {
    let mut client: RECT = zeroed();
    GetClientRect(window, &mut client);
    let (width, height) = (client.right.max(1), client.bottom.max(1));
    let scale = GetDpiForWindow(window) as f32 / 96.0;
    let screen = GetDC(window);
    let canvas = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, width, height);
    SelectObject(canvas, bitmap);
    FillRect(canvas, &client, GetStockObject(WHITE_BRUSH));
    ReleaseDC(window, screen);
    with(|state| {
        if !state.canvas.is_null() {
            BitBlt(
                canvas,
                0,
                0,
                state.size.0,
                state.size.1,
                state.canvas,
                0,
                0,
                SRCCOPY,
            );
            DeleteDC(state.canvas);
            DeleteObject(state.bitmap);
        }
        state.canvas = canvas;
        state.bitmap = bitmap;
        state.size = (width, height);
        state.scale = scale;
    });
}

unsafe fn paint(window: HWND) {
    let mut paint: PAINTSTRUCT = zeroed();
    let screen = BeginPaint(window, &mut paint);
    let area = paint.rcPaint;
    with(|state| {
        BitBlt(
            screen,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            state.canvas,
            area.left,
            area.top,
            SRCCOPY,
        );
    });
    EndPaint(window, &paint);
}

fn sample(window: HWND, info: &POINTER_INFO, pressure: Option<f64>) -> Sample {
    let mut at: POINT = info.ptPixelLocation;
    // SAFETY: the window is this thread's own
    unsafe { ScreenToClient(window, &mut at) };
    Sample {
        x: at.x as f32,
        y: at.y as f32,
        time: info.dwTime,
        pressure,
    }
}

/// The positions since the last message, the oldest first: Windows merges them when the app is busy.
unsafe fn samples(window: HWND, pointer: u32) -> (&'static str, Vec<Sample>) {
    let mut kind = 0;
    GetPointerType(pointer, &mut kind);
    if kind == PT_PEN {
        let mut latest: POINTER_PEN_INFO = zeroed();
        if GetPointerPenInfo(pointer, &mut latest) == 0 {
            return ("ペン", Vec::new());
        }
        let mut count = latest.pointerInfo.historyCount.max(1);
        let mut history = vec![latest; count as usize];
        if GetPointerPenInfoHistory(pointer, &mut count, history.as_mut_ptr()) == 0 {
            history = vec![latest];
        } else {
            history.truncate(count as usize);
        }
        let eraser = latest.penFlags & (PEN_FLAG_ERASER | PEN_FLAG_INVERTED) != 0;
        let source = if eraser {
            "ペンの消しゴム" // check-typos:ignore (the eraser)
        } else {
            "ペン"
        };
        let found = history
            .iter()
            .rev()
            .map(|pen| {
                let pressure = (pen.penMask & PEN_MASK_PRESSURE != 0)
                    .then(|| f64::from(pen.pressure) / 1024.0);
                sample(window, &pen.pointerInfo, pressure)
            })
            .collect();
        (source, found)
    } else {
        let source = if kind == PT_TOUCH { "指" } else { "マウス" };
        let mut latest: POINTER_INFO = zeroed();
        if GetPointerInfo(pointer, &mut latest) == 0 {
            return (source, Vec::new());
        }
        let mut count = latest.historyCount.max(1);
        let mut history = vec![latest; count as usize];
        if GetPointerInfoHistory(pointer, &mut count, history.as_mut_ptr()) == 0 {
            history = vec![latest];
        } else {
            history.truncate(count as usize);
        }
        let found = history
            .iter()
            .rev()
            .map(|info| sample(window, info, None))
            .collect();
        (source, found)
    }
}

/// A message of a pen or a finger. False when it is not one that writes (hovering).
unsafe fn pointed(window: HWND, message: u32, pointer: u32) -> bool {
    let writing = with(|state| state.writing.map(|w| w.0)).flatten();
    if message == WM_POINTERDOWN {
        if writing.is_none() {
            let (source, found) = samples(window, pointer);
            if let Some(first) = found.last() {
                start(window, pointer, source, *first);
            }
        }
        return true;
    }
    if writing != Some(pointer) {
        return false;
    }
    let (_, found) = samples(window, pointer);
    // The pen reports no pressure as it leaves the screen: not a point of the line
    for each in found.iter().filter(|s| s.pressure != Some(0.0)) {
        add(window, pointer, *each);
    }
    if message == WM_POINTERUP {
        end(window, pointer, found.last().map(|s| s.time));
    }
    true
}

unsafe fn moused(window: HWND, message: u32, lparam: LPARAM) {
    // Windows marks the mouse messages it makes of a pen or a finger
    if GetMessageExtraInfo() as u32 & 0xFFFF_FF00 == 0xFF51_5700 {
        return;
    }
    let at = Sample {
        x: f32::from(lparam as u16 as i16),
        y: f32::from((lparam >> 16) as u16 as i16),
        time: GetMessageTime() as u32,
        pressure: None,
    };
    match message {
        WM_LBUTTONDOWN => {
            SetCapture(window);
            start(window, MOUSE, "マウス", at);
        }
        WM_MOUSEMOVE => add(window, MOUSE, at),
        _ => {
            end(window, MOUSE, Some(at.time));
            ReleaseCapture();
        }
    }
}

/// Draw one segment (a dot without `from`) onto the kept picture and show only the area it covers.
unsafe fn draw(window: HWND, state: &Writing, from: Option<(f32, f32)>, to: Sample) {
    let width = match to.pressure {
        Some(p) if state.follow_pressure => 3.0 * (0.3 + 1.4 * p.clamp(0.0, 1.0) as f32),
        _ => 3.0,
    } * state.scale;
    let mut graphics = null_mut();
    if GdipCreateFromHDC(state.canvas, &mut graphics) != 0 {
        return;
    }
    GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
    match from {
        Some((x, y)) => {
            let mut pen = null_mut();
            if GdipCreatePen1(INK, width, UnitPixel, &mut pen) == 0 {
                GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
                GdipDrawLine(graphics, pen, x, y, to.x, to.y);
                GdipDeletePen(pen);
            }
        }
        None => {
            let mut brush = null_mut();
            if GdipCreateSolidFill(INK, &mut brush) == 0 {
                let half = width / 2.0;
                GdipFillEllipse(
                    graphics,
                    brush.cast(),
                    to.x - half,
                    to.y - half,
                    width,
                    width,
                );
                GdipDeleteBrush(brush.cast());
            }
        }
    }
    GdipDeleteGraphics(graphics);
    let (x, y) = from.unwrap_or((to.x, to.y));
    let left = (x.min(to.x) - width).floor() as i32;
    let top = (y.min(to.y) - width).floor() as i32;
    let right = (x.max(to.x) + width).ceil() as i32;
    let bottom = (y.max(to.y) + width).ceil() as i32;
    let screen = GetDC(window);
    BitBlt(
        screen,
        left,
        top,
        right - left,
        bottom - top,
        state.canvas,
        left,
        top,
        SRCCOPY,
    );
    ReleaseDC(window, screen);
}

fn note(state: &mut Writing, pressure: Option<f64>) {
    if let Some(p) = pressure {
        state.pressure_min = Some(state.pressure_min.map_or(p, |min| min.min(p)));
        state.pressure_max = state.pressure_max.max(p);
    }
}

unsafe fn start(window: HWND, pointer: u32, source: &'static str, at: Sample) {
    with(|state| {
        state.writing = Some((pointer, at.x, at.y));
        state.started = at.time;
        state.points = 1;
        state.source = source;
        note(state, at.pressure);
        draw(window, state, None, at);
    });
}

unsafe fn add(window: HWND, pointer: u32, at: Sample) {
    with(|state| {
        let Some((writing, x, y)) = state.writing else {
            return;
        };
        if writing != pointer {
            return;
        }
        note(state, at.pressure);
        draw(window, state, Some((x, y)), at);
        state.writing = Some((pointer, at.x, at.y));
        state.points += 1;
    });
}

unsafe fn end(window: HWND, pointer: u32, time: Option<u32>) {
    let status = with(|state| {
        if state.writing.map(|w| w.0) != Some(pointer) {
            return None;
        }
        state.writing = None;
        state.lines += 1;
        let ms = time.map_or(0, |t| t.saturating_sub(state.started));
        if ms <= 100 {
            return None;
        }
        let rate = state.points * 1000 / ms;
        state.rates.push(rate);
        let pressure = match state.pressure_min {
            Some(min) => format!("{min:.2}〜{:.2}", state.pressure_max),
            None => "なし".to_owned(),
        };
        Some(format!(
            "{TITLE}　入力: {}　筆圧: {pressure}　受信: {rate} 回/秒　Esc で閉じます",
            state.source
        ))
    })
    .flatten();
    if let Some(status) = status {
        SetWindowTextW(window, wide(&status).as_ptr());
    }
}

/// Keep what was measured and free the picture.
fn finish() {
    let Some(state) = STATE.with(|state| state.borrow_mut().take()) else {
        return;
    };
    if !state.canvas.is_null() {
        // SAFETY: made by this window and no longer used
        unsafe {
            DeleteDC(state.canvas);
            DeleteObject(state.bitmap);
        }
    }
    if state.lines == 0 {
        return;
    }
    let entry = serde_json::json!({
        "type": "window",
        "source": state.source,
        "lines": state.lines,
        "pressureMin": state.pressure_min,
        "pressureMax": state.pressure_max,
        "rates": state.rates,
    });
    if let Err(error) = crate::perf::append(&state.app, &entry.to_string()) {
        eprintln!("failed to log the native line: {error}");
    }
}
