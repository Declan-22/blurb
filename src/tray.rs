//! Native Windows System Tray icon & context menu (zero external crate dependencies).
//!
//! - Left-click: restores & focuses the Komma window.
//! - Right-click: dynamic native menu reflecting live idle / recording state:
//!   - Idle: "New Note & Start Recording", "New Note", "Open Komma", "Settings...", "Quit Komma"
//!   - Recording: "● Recording: <Title>" (status), "Stop Recording", "Open Komma", "Quit Komma"
//! - Live icon badge: clean Komma mark when idle; adds a crisp red recording dot when capturing.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    OpenContextMenu { x: i32, y: i32 },
    NewNote,
    NewNoteAndRecord,
    StopRecording,
    OpenSettings,
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TrayStatus {
    recording: bool,
    title: String,
}

#[derive(Default)]
struct CommandQueueState {
    pending: VecDeque<TrayCommand>,
    waker: Option<Waker>,
    closed: bool,
}

struct TrayCommandQueue {
    state: Mutex<CommandQueueState>,
}

impl TrayCommandQueue {
    fn new() -> Self {
        Self {
            state: Mutex::new(CommandQueueState::default()),
        }
    }

    fn push(&self, cmd: TrayCommand) {
        let waker = if let Ok(mut state) = self.state.lock() {
            if state.closed {
                return;
            }
            state.pending.push_back(cmd);
            state.waker.take()
        } else {
            None
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn drain(&self) -> Vec<TrayCommand> {
        let Ok(mut state) = self.state.lock() else {
            return Vec::new();
        };
        state.pending.drain(..).collect()
    }

    fn close(&self) {
        let waker = if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            state.waker.take()
        } else {
            None
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn next_batch(self: &Arc<Self>) -> NextCommandsFuture {
        NextCommandsFuture {
            queue: Arc::clone(self),
        }
    }
}

pub struct NextCommandsFuture {
    queue: Arc<TrayCommandQueue>,
}

impl Future for NextCommandsFuture {
    type Output = Option<Vec<TrayCommand>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Ok(mut state) = self.queue.state.lock() else {
            return Poll::Ready(None);
        };
        if !state.pending.is_empty() {
            let batch: Vec<TrayCommand> = state.pending.drain(..).collect();
            return Poll::Ready(Some(batch));
        }
        if state.closed {
            return Poll::Ready(None);
        }
        state.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

struct SharedTray {
    commands: Arc<TrayCommandQueue>,
    status: Mutex<TrayStatus>,
    #[cfg(target_os = "windows")]
    tray_hwnd: std::sync::atomic::AtomicIsize,
    #[cfg(target_os = "windows")]
    main_hwnd: std::sync::atomic::AtomicIsize,
}

static TRAY_GLOBAL: OnceLock<Arc<SharedTray>> = OnceLock::new();

fn shared() -> &'static Arc<SharedTray> {
    TRAY_GLOBAL.get_or_init(|| {
        Arc::new(SharedTray {
            commands: Arc::new(TrayCommandQueue::new()),
            status: Mutex::new(TrayStatus::default()),
            #[cfg(target_os = "windows")]
            tray_hwnd: std::sync::atomic::AtomicIsize::new(0),
            #[cfg(target_os = "windows")]
            main_hwnd: std::sync::atomic::AtomicIsize::new(0),
        })
    })
}

/// Start the background Windows system tray thread (idempotent).
pub fn init() {
    #[cfg(target_os = "windows")]
    win::init_tray();
}

/// Capture the current process's main Komma window handle so tray Show/Hide works reliably.
pub fn capture_main_window() {
    #[cfg(target_os = "windows")]
    win::capture_main_window();
}

/// Hide the main Komma window to the system tray (keeping the process running).
pub fn hide_main_window() {
    #[cfg(target_os = "windows")]
    win::hide_main_window();
}

/// Restore and focus the main Komma window from the system tray.
pub fn show_main_window() {
    #[cfg(target_os = "windows")]
    win::show_main_window();
}

/// Update the tray icon (red recording dot) and hover tooltip when recording state changes.
pub fn set_recording_state(recording: bool, title: &str) {
    let sh = shared();
    let trimmed = title.trim();
    let changed = if let Ok(mut st) = sh.status.lock() {
        if st.recording != recording || st.title != trimmed {
            st.recording = recording;
            st.title.clear();
            st.title.push_str(trimmed);
            true
        } else {
            false
        }
    } else {
        false
    };
    if changed {
        #[cfg(target_os = "windows")]
        win::notify_status_changed();
    }
}

/// Push a command into the tray wake queue (waking any awaiting receiver).
#[allow(dead_code)]
pub(crate) fn push_command(cmd: TrayCommand) {
    shared().commands.push(cmd);
}

/// Asynchronously wait for the next batch of tray commands, returning `None` after `shutdown()`.
pub fn next_commands() -> NextCommandsFuture {
    shared().commands.next_batch()
}

/// Drain pending tray commands on the GPUI UI thread.
#[allow(dead_code)]
pub fn drain_commands() -> Vec<TrayCommand> {
    shared().commands.drain()
}

/// Remove the system tray icon cleanly before exiting.
pub fn shutdown() {
    shared().commands.close();
    #[cfg(target_os = "windows")]
    win::shutdown_tray();
}

/// Returns true if the left or right mouse button is currently pressed while the cursor
/// is outside the given logical screen rectangle `(x, y, w, h)` (used to dismiss the custom
/// tray popup immediately on any outside click — even on the Windows taskbar or desktop).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_mouse_down_outside_rect(x: f32, y: f32, w: f32, h: f32) -> bool {
    #[cfg(target_os = "windows")]
    {
        win::is_mouse_down_outside_rect(x, y, w, h)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (x, y, w, h);
        false
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_op_in_unsafe_fn)]
mod win {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{TrayCommand, shared};

    type HWND = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HICON = *mut c_void;
    type HMENU = *mut c_void;
    type HBITMAP = *mut c_void;
    type HDC = *mut c_void;
    type HBRUSH = *mut c_void;
    type HCURSOR = *mut c_void;
    type WPARAM = usize;
    type LPARAM = isize;
    type LRESULT = isize;
    type BOOL = i32;
    type UINT = u32;
    type DWORD = u32;

    const WM_DESTROY: UINT = 0x0002;
    const WM_CLOSE: UINT = 0x0010;
    const WM_COMMAND: UINT = 0x0111;
    const WM_USER: UINT = 0x0400;
    const WM_TRAYICON: UINT = WM_USER + 1;
    const WM_TRAY_UPDATE: UINT = WM_USER + 2;
    const WM_LBUTTONUP: UINT = 0x0202;
    const WM_RBUTTONUP: UINT = 0x0205;
    const WM_CONTEXTMENU: UINT = 0x007B;

    const NIM_ADD: DWORD = 0x0000_0000;
    const NIM_MODIFY: DWORD = 0x0000_0001;
    const NIM_DELETE: DWORD = 0x0000_0002;
    const NIF_MESSAGE: UINT = 0x0000_0001;
    const NIF_ICON: UINT = 0x0000_0002;
    const NIF_TIP: UINT = 0x0000_0004;

    const IMAGE_ICON: UINT = 1;
    const LR_DEFAULTCOLOR: UINT = 0x0000_0000;

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const BI_RGB: DWORD = 0;
    const DIB_RGB_COLORS: UINT = 0;

    #[repr(C)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
        time: DWORD,
        pt: POINT,
    }

    #[repr(C)]
    struct WNDCLASSW {
        style: UINT,
        lpfn_wnd_proc: unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: HINSTANCE,
        h_icon: HICON,
        h_cursor: HCURSOR,
        hbr_background: HBRUSH,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: DWORD,
        h_wnd: HWND,
        u_id: UINT,
        u_flags: UINT,
        u_callback_message: UINT,
        h_icon: HICON,
        sz_tip: [u16; 128],
        dw_state: DWORD,
        dw_state_mask: DWORD,
        sz_info: [u16; 256],
        u_timeout_or_version: UINT,
        sz_info_title: [u16; 64],
        dw_info_flags: DWORD,
        guid_item: GUID,
        h_balloon_icon: HICON,
    }

    #[repr(C)]
    struct BITMAPV5HEADER {
        b_v5_size: DWORD,
        b_v5_width: i32,
        b_v5_height: i32,
        b_v5_planes: u16,
        b_v5_bit_count: u16,
        b_v5_compression: DWORD,
        b_v5_size_image: DWORD,
        b_v5_x_pels_per_meter: i32,
        b_v5_y_pels_per_meter: i32,
        b_v5_clr_used: DWORD,
        b_v5_clr_important: DWORD,
        b_v5_red_mask: DWORD,
        b_v5_green_mask: DWORD,
        b_v5_blue_mask: DWORD,
        b_v5_alpha_mask: DWORD,
        b_v5_cs_type: DWORD,
        b_v5_endpoints: [i32; 9],
        b_v5_gamma_red: DWORD,
        b_v5_gamma_green: DWORD,
        b_v5_gamma_blue: DWORD,
        b_v5_intent: DWORD,
        b_v5_profile_data: DWORD,
        b_v5_profile_size: DWORD,
        b_v5_reserved: DWORD,
    }

    #[repr(C)]
    struct ICONINFO {
        f_icon: BOOL,
        x_hotspot: DWORD,
        y_hotspot: DWORD,
        hbm_mask: HBITMAP,
        hbm_color: HBITMAP,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
        fn GetCurrentProcessId() -> DWORD;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(lp_wnd_class: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: DWORD,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: DWORD,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: HWND,
            h_menu: HMENU,
            h_instance: HINSTANCE,
            lp_param: *mut c_void,
        ) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, w_min: UINT, w_max: UINT) -> BOOL;
        fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
        fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
        fn PostMessageW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> BOOL;
        fn PostQuitMessage(n_exit_code: i32);
        fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
        fn GetDpiForSystem() -> UINT;
        fn GetAsyncKeyState(v_key: i32) -> i16;
        fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
        fn IsIconic(hwnd: HWND) -> BOOL;
        fn IsWindow(hwnd: HWND) -> BOOL;
        fn IsWindowVisible(hwnd: HWND) -> BOOL;
        fn GetWindowThreadProcessId(hwnd: HWND, lpdw_process_id: *mut DWORD) -> DWORD;
        fn GetWindowTextW(hwnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(HWND, LPARAM) -> BOOL,
            l_param: LPARAM,
        ) -> BOOL;
        fn LoadImageW(
            h_inst: HINSTANCE,
            name: *const u16,
            r#type: UINT,
            cx: i32,
            cy: i32,
            fu_load: UINT,
        ) -> HICON;
        fn GetIconInfo(h_icon: HICON, piconinfo: *mut ICONINFO) -> BOOL;
        fn GetDC(hwnd: HWND) -> HDC;
        fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
        fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
        fn DestroyIcon(h_icon: HICON) -> BOOL;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetDIBits(
            hdc: HDC,
            hbm: HBITMAP,
            start: UINT,
            c_lines: UINT,
            lpv_bits: *mut c_void,
            lpbmi: *mut BITMAPV5HEADER,
            usage: UINT,
        ) -> i32;
        fn CreateDIBSection(
            hdc: HDC,
            pbmi: *const BITMAPV5HEADER,
            usage: UINT,
            ppv_bits: *mut *mut c_void,
            h_section: *mut c_void,
            offset: DWORD,
        ) -> HBITMAP;
        fn CreateBitmap(
            n_width: i32,
            n_height: i32,
            n_planes: UINT,
            n_bit_count: UINT,
            lp_bits: *const c_void,
        ) -> HBITMAP;
        fn DeleteObject(ho: *mut c_void) -> BOOL;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(dw_message: DWORD, lp_data: *mut NOTIFYICONDATAW) -> BOOL;
    }

    static STARTED: AtomicBool = AtomicBool::new(false);
    static IDLE_ICON: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    static REC_ICON: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn fill_tip(buf: &mut [u16; 128], text: &str) {
        buf.fill(0);
        for (dst, ch) in buf.iter_mut().take(127).zip(text.encode_utf16()) {
            *dst = ch;
        }
    }

    fn blank_nid(hwnd: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cb_size: std::mem::size_of::<NOTIFYICONDATAW>() as DWORD,
            h_wnd: hwnd,
            u_id: 1,
            u_flags: 0,
            u_callback_message: 0,
            h_icon: null_mut(),
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: GUID {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            },
            h_balloon_icon: null_mut(),
        }
    }

    /// Load the embedded `assets/icons/komma.ico` (resource ID 1 from `build.rs`),
    /// optionally compositing a crisp red recording dot in the bottom-right corner.
    unsafe fn load_app_tray_icon(hinst: HINSTANCE, recording: bool) -> HICON {
        const SIZE: i32 = 32;
        let base_icon = LoadImageW(
            hinst,
            1usize as *const u16,
            IMAGE_ICON,
            SIZE,
            SIZE,
            LR_DEFAULTCOLOR,
        );
        if base_icon.is_null() || !recording {
            return base_icon;
        }

        // Extract 32x32 ARGB pixels from the embedded app icon and overlay a red recording dot.
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(base_icon, &mut info) == 0 || info.hbm_color.is_null() {
            return base_icon;
        }

        let mut bi: BITMAPV5HEADER = std::mem::zeroed();
        bi.b_v5_size = std::mem::size_of::<BITMAPV5HEADER>() as DWORD;
        bi.b_v5_width = SIZE;
        bi.b_v5_height = -SIZE; // top-down
        bi.b_v5_planes = 1;
        bi.b_v5_bit_count = 32;
        bi.b_v5_compression = BI_RGB;
        bi.b_v5_red_mask = 0x00FF_0000;
        bi.b_v5_green_mask = 0x0000_FF00;
        bi.b_v5_blue_mask = 0x0000_00FF;
        bi.b_v5_alpha_mask = 0xFF00_0000;

        let mut pixels = vec![0u32; (SIZE * SIZE) as usize];
        let hdc = GetDC(null_mut());
        let rows = GetDIBits(
            hdc,
            info.hbm_color,
            0,
            SIZE as UINT,
            pixels.as_mut_ptr() as *mut c_void,
            &mut bi,
            DIB_RGB_COLORS,
        );
        DeleteObject(info.hbm_color);
        if !info.hbm_mask.is_null() {
            DeleteObject(info.hbm_mask);
        }
        if rows == 0 {
            ReleaseDC(null_mut(), hdc);
            return base_icon;
        }

        let blend = |dst: u32, r: u8, g: u8, b: u8, a: f32| -> u32 {
            let a = a.clamp(0.0, 1.0);
            if a <= 0.001 {
                return dst;
            }
            let da = ((dst >> 24) & 0xff) as f32 / 255.0;
            let dr = ((dst >> 16) & 0xff) as f32;
            let dg = ((dst >> 8) & 0xff) as f32;
            let db = (dst & 0xff) as f32;
            let out_a = a + da * (1.0 - a);
            if out_a <= 0.001 {
                return 0;
            }
            let mix = |sc: f32, dc: f32| -> u32 {
                ((sc * a + dc * da * (1.0 - a)) / out_a)
                    .round()
                    .clamp(0.0, 255.0) as u32
            };
            (((out_a * 255.0).round().clamp(0.0, 255.0) as u32) << 24)
                | (mix(r as f32, dr) << 16)
                | (mix(g as f32, dg) << 8)
                | mix(b as f32, db)
        };

        for y in 0..SIZE {
            for x in 0..SIZE {
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.5;
                let dot_d = (fx - 26.5).hypot(fy - 26.5);
                if dot_d < 7.0 {
                    let idx = (y * SIZE + x) as usize;
                    let mut col = pixels[idx];
                    let ring_a = (6.2 - dot_d).clamp(0.0, 1.0);
                    col = blend(col, 0x1E, 0x1D, 0x19, ring_a);
                    let red_a = (4.7 - dot_d).clamp(0.0, 1.0);
                    col = blend(col, 0xEF, 0x44, 0x44, red_a);
                    pixels[idx] = col;
                }
            }
        }

        let mut bits_ptr: *mut c_void = null_mut();
        let hbm_color = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0);
        ReleaseDC(null_mut(), hdc);
        if hbm_color.is_null() || bits_ptr.is_null() {
            return base_icon;
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits_ptr as *mut u32, pixels.len());

        let mask_bytes = vec![0u8; ((SIZE * SIZE) / 8) as usize];
        let hbm_mask = CreateBitmap(SIZE, SIZE, 1, 1, mask_bytes.as_ptr() as *const c_void);

        let ii = ICONINFO {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let rec_icon = CreateIconIndirect(&ii);
        DeleteObject(hbm_color);
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        DestroyIcon(base_icon);
        rec_icon
    }

    fn push_command(cmd: TrayCommand) {
        super::push_command(cmd);
    }

    unsafe fn apply_tray_status(hwnd: HWND) {
        let st = shared()
            .status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let mut nid = blank_nid(hwnd);
        nid.u_flags = NIF_ICON | NIF_TIP;
        let icon_ptr = if st.recording {
            REC_ICON.load(Ordering::Relaxed) as HICON
        } else {
            IDLE_ICON.load(Ordering::Relaxed) as HICON
        };
        nid.h_icon = icon_ptr;
        let tip = if st.recording {
            if st.title.is_empty() {
                "Komma — Recording".to_string()
            } else {
                format!("Komma — Recording: {}", st.title)
            }
        } else {
            "Komma".to_string()
        };
        fill_tip(&mut nid.sz_tip, &tip);
        Shell_NotifyIconW(NIM_MODIFY, &mut nid);
    }

    unsafe fn open_custom_context_menu() {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let dpi = GetDpiForSystem();
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        push_command(TrayCommand::OpenContextMenu {
            x: (pt.x as f32 / scale).round() as i32,
            y: (pt.y as f32 / scale).round() as i32,
        });
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAYICON => {
                let ev = (l_param as u32) & 0xFFFF;
                if ev == WM_LBUTTONUP {
                    show_main_window();
                    push_command(TrayCommand::ShowWindow);
                } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                    open_custom_context_menu();
                }
                0
            }
            WM_TRAY_UPDATE => {
                apply_tray_status(hwnd);
                0
            }
            WM_COMMAND => 0,
            WM_CLOSE => {
                let mut nid = blank_nid(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &mut nid);
                PostQuitMessage(0);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }

    pub fn init_tray() {
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("komma-tray".into())
            .spawn(|| unsafe {
                let hinst = GetModuleHandleW(null());
                let cls_name = to_wide("KommaTrayHiddenWindow");
                let wc = WNDCLASSW {
                    style: 0,
                    lpfn_wnd_proc: wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: hinst,
                    h_icon: null_mut(),
                    h_cursor: null_mut(),
                    hbr_background: null_mut(),
                    lpsz_menu_name: null(),
                    lpsz_class_name: cls_name.as_ptr(),
                };
                RegisterClassW(&wc);

                let hwnd = CreateWindowExW(
                    0,
                    cls_name.as_ptr(),
                    cls_name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    hinst,
                    null_mut(),
                );
                if hwnd.is_null() {
                    return;
                }
                shared().tray_hwnd.store(hwnd as isize, Ordering::SeqCst);

                let idle_ic = load_app_tray_icon(hinst, false);
                let rec_ic = load_app_tray_icon(hinst, true);
                IDLE_ICON.store(idle_ic as isize, Ordering::SeqCst);
                REC_ICON.store(rec_ic as isize, Ordering::SeqCst);

                let mut nid = blank_nid(hwnd);
                nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                nid.u_callback_message = WM_TRAYICON;
                nid.h_icon = idle_ic;
                fill_tip(&mut nid.sz_tip, "Komma");
                Shell_NotifyIconW(NIM_ADD, &mut nid);

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let mut del = blank_nid(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &mut del);
                if !idle_ic.is_null() {
                    DestroyIcon(idle_ic);
                }
                if !rec_ic.is_null() {
                    DestroyIcon(rec_ic);
                }
            });
    }

    pub fn notify_status_changed() {
        let hwnd = shared().tray_hwnd.load(Ordering::SeqCst) as HWND;
        if !hwnd.is_null() {
            unsafe {
                PostMessageW(hwnd, WM_TRAY_UPDATE, 0, 0);
            }
        }
    }

    pub fn shutdown_tray() {
        let hwnd = shared().tray_hwnd.swap(0, Ordering::SeqCst) as HWND;
        if !hwnd.is_null() {
            unsafe {
                let mut nid = blank_nid(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &mut nid);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
    }

    unsafe extern "system" fn enum_find_main(hwnd: HWND, l_param: LPARAM) -> BOOL {
        let target_pid = l_param as DWORD;
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != target_pid {
            return 1;
        }
        let tray_h = shared().tray_hwnd.load(Ordering::Relaxed) as HWND;
        if hwnd == tray_h || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut buf = [0u16; 64];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == "Komma" {
                shared().main_hwnd.store(hwnd as isize, Ordering::SeqCst);
                return 0;
            }
        }
        1
    }

    fn resolve_main_hwnd() -> HWND {
        let existing = shared().main_hwnd.load(Ordering::SeqCst) as HWND;
        if !existing.is_null() && unsafe { IsWindow(existing) } != 0 {
            return existing;
        }
        unsafe {
            let pid = GetCurrentProcessId();
            EnumWindows(enum_find_main, pid as LPARAM);
        }
        shared().main_hwnd.load(Ordering::SeqCst) as HWND
    }

    pub fn capture_main_window() {
        let _ = resolve_main_hwnd();
    }

    pub fn hide_main_window() {
        let hwnd = resolve_main_hwnd();
        if !hwnd.is_null() {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    pub fn show_main_window() {
        let hwnd = resolve_main_hwnd();
        if !hwnd.is_null() {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn is_mouse_down_outside_rect(rx: f32, ry: f32, rw: f32, rh: f32) -> bool {
        const VK_LBUTTON: i32 = 0x01;
        const VK_RBUTTON: i32 = 0x02;
        unsafe {
            let l_down = (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0;
            let r_down = (GetAsyncKeyState(VK_RBUTTON) as u16 & 0x8000) != 0;
            if !l_down && !r_down {
                return false;
            }
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) == 0 {
                return false;
            }
            let dpi = GetDpiForSystem();
            let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
            let cx = pt.x as f32 / scale;
            let cy = pt.y as f32 / scale;
            cx < rx || cx > rx + rw || cy < ry || cy > ry + rh
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{RawWaker, RawWakerVTable, Waker};

    fn counting_waker(counter: Arc<AtomicUsize>) -> Waker {
        unsafe fn clone_fn(ptr: *const ()) -> RawWaker {
            let arc = unsafe { Arc::from_raw(ptr as *const AtomicUsize) };
            let cloned = Arc::clone(&arc);
            let _ = Arc::into_raw(arc);
            RawWaker::new(Arc::into_raw(cloned) as *const (), &VTABLE)
        }
        unsafe fn wake_fn(ptr: *const ()) {
            let arc = unsafe { Arc::from_raw(ptr as *const AtomicUsize) };
            arc.fetch_add(1, Ordering::SeqCst);
        }
        unsafe fn wake_by_ref_fn(ptr: *const ()) {
            let arc = unsafe { Arc::from_raw(ptr as *const AtomicUsize) };
            arc.fetch_add(1, Ordering::SeqCst);
            let _ = Arc::into_raw(arc);
        }
        unsafe fn drop_fn(ptr: *const ()) {
            let _ = unsafe { Arc::from_raw(ptr as *const AtomicUsize) };
        }
        static VTABLE: RawWakerVTable =
            RawWakerVTable::new(clone_fn, wake_fn, wake_by_ref_fn, drop_fn);
        unsafe { Waker::from_raw(RawWaker::new(Arc::into_raw(counter) as *const (), &VTABLE)) }
    }

    #[test]
    fn tray_command_queue_wakes_preserves_fifo_and_closes_cleanly() {
        let queue = Arc::new(TrayCommandQueue::new());
        let wakes = Arc::new(AtomicUsize::new(0));
        let waker = counting_waker(Arc::clone(&wakes));
        let mut cx = Context::from_waker(&waker);

        // 1. Empty queue returns Pending and registers waker.
        let mut fut = queue.next_batch();
        assert_eq!(Pin::new(&mut fut).poll(&mut cx), Poll::Pending);
        assert_eq!(wakes.load(Ordering::SeqCst), 0);

        // 2. Pushing commands wakes the awaiting future once and preserves FIFO order.
        queue.push(TrayCommand::ShowWindow);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        queue.push(TrayCommand::OpenContextMenu { x: 100, y: 200 });
        queue.push(TrayCommand::NewNote);
        // Waker was already taken on first push; subsequent pushes before poll don't double-wake.
        assert_eq!(wakes.load(Ordering::SeqCst), 1);

        assert_eq!(
            Pin::new(&mut fut).poll(&mut cx),
            Poll::Ready(Some(vec![
                TrayCommand::ShowWindow,
                TrayCommand::OpenContextMenu { x: 100, y: 200 },
                TrayCommand::NewNote,
            ]))
        );

        // 3. Subsequent poll on empty queue returns Pending again, and close() wakes with None.
        let mut fut2 = queue.next_batch();
        assert_eq!(Pin::new(&mut fut2).poll(&mut cx), Poll::Pending);
        queue.close();
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        assert_eq!(Pin::new(&mut fut2).poll(&mut cx), Poll::Ready(None));

        // 4. Pushes after close are ignored.
        queue.push(TrayCommand::Quit);
        let mut fut3 = queue.next_batch();
        assert_eq!(Pin::new(&mut fut3).poll(&mut cx), Poll::Ready(None));
    }

    #[test]
    fn tray_command_queue_drains_remaining_commands_before_returning_none_on_close() {
        let queue = Arc::new(TrayCommandQueue::new());
        let wakes = Arc::new(AtomicUsize::new(0));
        let waker = counting_waker(Arc::clone(&wakes));
        let mut cx = Context::from_waker(&waker);

        queue.push(TrayCommand::OpenSettings);
        queue.push(TrayCommand::Quit);
        queue.close();

        let mut fut1 = queue.next_batch();
        assert_eq!(
            Pin::new(&mut fut1).poll(&mut cx),
            Poll::Ready(Some(vec![TrayCommand::OpenSettings, TrayCommand::Quit]))
        );

        let mut fut2 = queue.next_batch();
        assert_eq!(Pin::new(&mut fut2).poll(&mut cx), Poll::Ready(None));
    }
}
