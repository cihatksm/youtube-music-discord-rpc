#![allow(non_snake_case)]

use crate::UserEvent;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicIsize, Ordering};
use tao::event_loop::EventLoopProxy;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, HBITMAP, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{
    ITaskbarList3, SetCurrentProcessExplicitAppUserModelID, THB_FLAGS, THB_ICON, THB_TOOLTIP,
    THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, THUMBBUTTONMASK, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateIconIndirect, DefWindowProcW, DestroyIcon, GWLP_WNDPROC, HICON,
    ICONINFO, SetWindowLongPtrW, WNDPROC,
};
use windows::core::{BOOL, PCWSTR};

pub const BUTTON_PREV_ID: u32 = 100;
pub const BUTTON_PLAY_PAUSE_ID: u32 = 101;
pub const BUTTON_NEXT_ID: u32 = 102;

static ORIGINAL_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static EVENT_PROXY: OnceLock<EventLoopProxy<UserEvent>> = OnceLock::new();

const ICON_PREV: &[u8] = include_bytes!("../assets/thumbar-prev.png");
const ICON_PAUSE: &[u8] = include_bytes!("../assets/thumbar-pause.png");
const ICON_PLAY: &[u8] = include_bytes!("../assets/thumbar-play.png");
const ICON_NEXT: &[u8] = include_bytes!("../assets/thumbar-next.png");

pub fn init_app_id(app_id: &str) {
    let wide: Vec<u16> = app_id.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr()));
    }
}

unsafe extern "system" fn hook_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_COMMAND: u32 = 0x0111;
    if msg == WM_COMMAND {
        let id = (wparam.0 & 0xFFFF) as u32;
        let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
        if code == THBN_CLICKED
            && (id == BUTTON_PREV_ID || id == BUTTON_PLAY_PAUSE_ID || id == BUTTON_NEXT_ID)
        {
            if let Some(proxy) = EVENT_PROXY.get() {
                let _ = proxy.send_event(UserEvent::ThumbarClick(id));
            }
            return LRESULT(0);
        }
    }
    let original = ORIGINAL_WNDPROC.load(Ordering::SeqCst);
    unsafe {
        if original != 0 {
            let proc: WNDPROC = std::mem::transmute(original);
            CallWindowProcW(proc, hwnd, msg, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

fn png_to_hicon(bytes: &[u8]) -> Option<HICON> {
    let image = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    let w = width as i32;
    let h = height as i32;

    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0 as u32,
        biSizeImage: width * height * 4,
        ..Default::default()
    };

    unsafe {
        let hdc = GetDC(None);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let hbm_color: HBITMAP =
            match CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) => bmp,
                Err(_) => {
                    ReleaseDC(None, hdc);
                    return None;
                }
            };
        ReleaseDC(None, hdc);

        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbm_color.0));
            return None;
        }

        let raw = image.as_raw();
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
        for (index, px) in raw.chunks_exact(4).enumerate() {
            let r = px[0] as u32;
            let g = px[1] as u32;
            let b = px[2] as u32;
            let a = px[3] as u32;
            let offset = index * 4;
            dst[offset] = ((b * a) / 255) as u8;
            dst[offset + 1] = ((g * a) / 255) as u8;
            dst[offset + 2] = ((r * a) / 255) as u8;
            dst[offset + 3] = a as u8;
        }

        let hbm_mask = CreateBitmap(w, h, 1, 1, None);
        let info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(HGDIOBJ(hbm_color.0));
        let _ = DeleteObject(HGDIOBJ(hbm_mask.0));
        hicon
    }
}

fn make_button(id: u32, tooltip: &str, icon: HICON) -> THUMBBUTTON {
    let mut button = THUMBBUTTON {
        dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
        iId: id,
        iBitmap: 0,
        hIcon: icon,
        szTip: [0; 260],
        dwFlags: THBF_ENABLED,
    };
    let wide: Vec<u16> = tooltip.encode_utf16().collect();
    let count = wide.len().min(259);
    button.szTip[..count].copy_from_slice(&wide[..count]);
    button
}

pub struct ThumbarController {
    hwnd: HWND,
    taskbar: Option<ITaskbarList3>,
    added: bool,
    prev_icon: Option<HICON>,
    pause_icon: Option<HICON>,
    play_icon: Option<HICON>,
    next_icon: Option<HICON>,
}

impl ThumbarController {
    pub fn new(window: &Window, proxy: EventLoopProxy<UserEvent>) -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }

        let hwnd = HWND(window.hwnd() as *mut c_void);
        let _ = EVENT_PROXY.set(proxy);

        unsafe {
            let previous = SetWindowLongPtrW(
                hwnd,
                GWLP_WNDPROC,
                hook_wndproc as *const () as usize as isize,
            );
            if previous != 0 {
                ORIGINAL_WNDPROC.store(previous, Ordering::SeqCst);
            }
        }

        let taskbar = unsafe {
            CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                .ok()
                .and_then(|list| {
                    if list.HrInit().is_ok() {
                        Some(list)
                    } else {
                        None
                    }
                })
        };

        Self {
            hwnd,
            taskbar,
            added: false,
            prev_icon: png_to_hicon(ICON_PREV),
            pause_icon: png_to_hicon(ICON_PAUSE),
            play_icon: png_to_hicon(ICON_PLAY),
            next_icon: png_to_hicon(ICON_NEXT),
        }
    }

    pub fn update(&mut self, is_playing: bool) {
        let Some(taskbar) = &self.taskbar else {
            return;
        };
        let (Some(prev_icon), Some(next_icon)) = (self.prev_icon, self.next_icon) else {
            return;
        };
        let play_pause_icon = if is_playing {
            self.pause_icon
        } else {
            self.play_icon
        };
        let Some(play_pause_icon) = play_pause_icon else {
            return;
        };
        let play_pause_tip = if is_playing { "Duraklat" } else { "Oynat" };

        let buttons = [
            make_button(BUTTON_PREV_ID, "Önceki", prev_icon),
            make_button(BUTTON_PLAY_PAUSE_ID, play_pause_tip, play_pause_icon),
            make_button(BUTTON_NEXT_ID, "Sonraki", next_icon),
        ];

        unsafe {
            if !self.added {
                if taskbar.ThumbBarAddButtons(self.hwnd, &buttons).is_ok() {
                    self.added = true;
                }
            } else {
                let _ = taskbar.ThumbBarUpdateButtons(self.hwnd, &buttons);
            }
        }
    }
}

impl Drop for ThumbarController {
    fn drop(&mut self) {
        for icon in [
            self.prev_icon.take(),
            self.pause_icon.take(),
            self.play_icon.take(),
            self.next_icon.take(),
        ]
        .into_iter()
        .flatten()
        {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
    }
}
