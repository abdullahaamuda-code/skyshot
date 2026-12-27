//! The window itself: a see-through one whose pixels all come from `paint`.

use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::paint::{Fonts, Scene, Spot, Stage, BUTTON, CARD, CLOSE, PAD};
use crate::setup;

struct App {
    scene: Scene,
    fonts: Fonts,
    born: Instant,
    working: Option<Receiver<Result<(), String>>>,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    // A message can arrive while another is being handled, and that one can wait.
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn open() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // A second copy brings the first to the front.
        if let Ok(other) = FindWindowW(w!("SkyShotSetup"), PCWSTR::null()) {
            let _ = SetForegroundWindow(other);
            return;
        }
        let module: HINSTANCE = GetModuleHandleW(None).expect("module").into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hIcon: LoadIconW(Some(module), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("SkyShotSetup"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, class.lpszClassName, w!("SkyShot Setup"), WS_POPUP | WS_MINIMIZEBOX, 0, 0, 1, 1, None, None, Some(module), None)
            .expect("window");
        let have = setup::installed();
        let scene = Scene {
            scale: GetDpiForWindow(hwnd) as f32 / 96.0,
            stage: Stage::Ready,
            kind: setup::kind(have.as_deref(), setup::VERSION),
            have: have.unwrap_or_default(),
            hot: Spot::None,
            down: false,
            focus: Spot::None,
            t: 0.0,
        };
        let (w, h) = scene.size();
        APP.with(|a| *a.borrow_mut() = Some(App { scene, fonts: Fonts::load(), born: Instant::now(), working: None }));
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut area).cast()), Default::default());
        let (x, y) = ((area.left + area.right - w as i32) / 2, (area.top + area.bottom - h as i32) / 2);
        let _ = SetWindowPos(hwnd, None, x, y, w as i32, h as i32, SWP_NOZORDER | SWP_NOACTIVATE);
        show(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        SetTimer(Some(hwnd), 1, 16, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Puts a fresh drawing on screen.
unsafe fn show(hwnd: HWND) {
    let Some(p) = with(|a| {
        a.scene.t = a.born.elapsed().as_secs_f32();
        a.scene.draw(&a.fonts)
    }) else {
        return;
    };
    let (w, h) = (p.width() as i32, p.height() as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));
    let mut bits = std::ptr::null_mut();
    if let Ok(bmp) = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
        let out = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        for (o, i) in out.chunks_exact_mut(4).zip(p.data().chunks_exact(4)) {
            o.copy_from_slice(&[i[2], i[1], i[0], i[3]]);
        }
        let old = SelectObject(dc, bmp.into());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let _ = UpdateLayeredWindow(hwnd, Some(screen), None, Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
    }
    let _ = DeleteDC(dc);
    ReleaseDC(None, screen);
}

fn point(l: LPARAM) -> (f32, f32) {
    ((l.0 & 0xffff) as i16 as f32, (l.0 >> 16 & 0xffff) as i16 as f32)
}

fn spot(a: &App, (x, y): (f32, f32)) -> Spot {
    let s = a.scene.scale;
    let over = |[l, t, w, h]: [f32; 4]| x >= l * s && y >= t * s && x < (l + w) * s && y < (t + h) * s;
    match a.scene.stage {
        Stage::Busy => Spot::None,
        _ if over(BUTTON) => Spot::Button,
        _ if over(CLOSE) => Spot::Close,
        _ => Spot::None,
    }
}

unsafe fn press(hwnd: HWND, what: Spot) {
    let stage = with(|a| a.scene.stage.clone());
    match (what, stage) {
        (_, None | Some(Stage::Busy)) | (Spot::None, _) => {}
        (Spot::Close, _) => {
            let _ = DestroyWindow(hwnd);
        }
        (Spot::Button, Some(Stage::Done)) => {
            if let Some(app) = setup::app() {
                let _ = std::process::Command::new(app).spawn();
            }
            let _ = DestroyWindow(hwnd);
        }
        (Spot::Button, _) => {
            let (tx, rx) = channel();
            std::thread::spawn(move || tx.send(setup::install()));
            with(|a| {
                a.working = Some(rx);
                a.scene.stage = Stage::Busy;
                a.scene.hot = Spot::None;
            });
            title(hwnd);
        }
    }
}

/// Screen readers can't see the drawing, so the window's title says what it shows.
unsafe fn title(hwnd: HWND) {
    if let Some((a, b, c)) = with(|a| a.scene.words()) {
        let say = if c.is_empty() { format!("{a}. {b}") } else { format!("{a}. {b} Press Enter: {c}") };
        let _ = SetWindowTextW(hwnd, &HSTRING::from(say));
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => return LRESULT(0),
        WM_SHOWWINDOW => title(hwnd),
        WM_TIMER => {
            let news = with(|a| {
                let got = a.working.as_ref().and_then(|r| r.try_recv().ok())?;
                a.working = None;
                a.scene.stage = got.map_or_else(Stage::Failed, |()| Stage::Done);
                Some(())
            });
            if news.flatten().is_some() {
                title(hwnd);
            }
            show(hwnd);
            return LRESULT(0);
        }
        // Everything that isn't a button moves the window.
        WM_NCHITTEST => {
            let mut p = POINT { x: point(lp).0 as i32, y: point(lp).1 as i32 };
            let _ = ScreenToClient(hwnd, &mut p);
            let on = with(|a| {
                let at = (p.x as f32, p.y as f32);
                let s = a.scene.scale;
                let inside = at.0 >= PAD * s && at.1 >= PAD * s && at.0 < (PAD + CARD.0) * s && at.1 < (PAD + CARD.1) * s;
                (spot(a, at), inside)
            });
            return LRESULT(match on {
                Some((Spot::None, true)) => HTCAPTION as isize,
                Some((Spot::None, false)) => HTTRANSPARENT as isize,
                _ => HTCLIENT as isize,
            });
        }
        WM_MOUSEMOVE => {
            with(|a| a.scene.hot = spot(a, point(lp)));
        }
        WM_NCMOUSEMOVE => {
            with(|a| a.scene.hot = Spot::None);
        }
        WM_LBUTTONDOWN => {
            with(|a| {
                a.scene.down = true;
                a.scene.focus = Spot::None;
            });
            SetCapture(hwnd);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let hit = with(|a| {
                let was = std::mem::take(&mut a.scene.down);
                if was { spot(a, point(lp)) } else { Spot::None }
            });
            press(hwnd, hit.unwrap_or_default());
        }
        WM_SETCURSOR => {
            let hand = with(|a| a.scene.hot != Spot::None).unwrap_or(false);
            SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_KEYDOWN => {
            let k = wp.0 as u16;
            if k == VK_ESCAPE.0 {
                press(hwnd, Spot::Close);
            } else if k == VK_TAB.0 {
                with(|a| a.scene.focus = if a.scene.focus == Spot::Button { Spot::Close } else { Spot::Button });
            } else if (k == VK_RETURN.0 || k == VK_SPACE.0) && lp.0 >> 30 & 1 == 0 {
                let on = with(|a| if a.scene.focus == Spot::Close { Spot::Close } else { Spot::Button });
                press(hwnd, on.unwrap_or_default());
            }
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            with(|a| a.scene.scale = (wp.0 & 0xffff) as f32 / 96.0);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_CLOSE => {
            press(hwnd, Spot::Close);
            return LRESULT(0);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
