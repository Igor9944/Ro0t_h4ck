use crate::state::AppState;
use std::{fmt, sync::Arc};

#[derive(Debug, Clone, Default)]
pub struct TrayState {
    pub dashboard_url: String,
    pub port: u16,
    pub version: String,
    pub active_jobs: usize,
    pub active_job_labels: Vec<String>,
    pub running: bool,
}

impl TrayState {
    pub fn tooltip(&self) -> String {
        let mut text = format!("Ro0t Security Console v{}", self.version);
        if self.running {
            text.push_str(&format!(" — service actif (port {})", self.port));
        } else {
            text.push_str(" — service arrêté");
        }
        if self.active_jobs > 0 {
            text.push_str(&format!(" — {} scan(s) actif(s)", self.active_jobs));
        }
        truncate_chars(&text, 120)
    }

    pub fn status_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Ro0t Security Console v{}", self.version)];
        if self.running {
            lines.push(format!("Service actif — 127.0.0.1:{}", self.port));
        } else {
            lines.push("Service arrêté".to_owned());
        }
        if self.active_jobs == 0 {
            lines.push("Aucun scan actif".to_owned());
        } else {
            lines.push(format!("{} scan(s) actif(s)", self.active_jobs));
        }
        lines
    }

    pub fn quit_confirmation_text(&self) -> String {
        let mut text = String::new();
        if self.active_jobs == 0 {
            text.push_str("Aucun scan actif.\n\n");
        } else {
            text.push_str(&format!(
                "{} scan(s) actif(s) seront interrompu(s) :\n",
                self.active_jobs
            ));
            for label in self.active_job_labels.iter().take(8) {
                text.push_str(&format!("- {label}\n"));
            }
            if self.active_job_labels.len() > 8 {
                text.push_str(&format!(
                    "- … et {} autre(s)\n",
                    self.active_job_labels.len() - 8
                ));
            }
            text.push('\n');
        }
        text.push_str("Quitter Ro0t arrêtera le service local, l'icône de zone de notification et les scans en cours. Confirmer ?");
        text
    }
}

pub fn snapshot_state(state: &AppState) -> TrayState {
    let active = state.jobs.active_jobs().unwrap_or_default();
    let active_job_labels = active
        .iter()
        .map(|job| {
            format!(
                "{} ({}) — {}/{}",
                job.kind,
                job.status.as_str(),
                job.progress_completed,
                job.progress_total
            )
        })
        .collect::<Vec<_>>();
    TrayState {
        dashboard_url: format!(
            "http://127.0.0.1:{}/#ro0t_token={}",
            state.port, state.token
        ),
        port: state.port,
        version: state.version.clone(),
        active_jobs: active.len(),
        active_job_labels,
        running: !state.is_shutting_down(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    OpenDashboard,
    Quit,
    Refresh,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    Ready,
    OpenDashboardRequested,
    QuitRequested {
        active_jobs: usize,
        job_labels: Vec<String>,
    },
    QuitCancelled,
    Stopped,
    Error(String),
}

#[derive(Debug)]
pub enum TrayError {
    Unsupported(String),
    Initialization(String),
}

impl fmt::Display for TrayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(message) | Self::Initialization(message) => {
                formatter.write_str(message)
            }
        }
    }
}

impl std::error::Error for TrayError {}

pub type TraySnapshot = Arc<dyn Fn() -> TrayState + Send + Sync + 'static>;
pub type TrayOpenUrl = Arc<dyn Fn(&str) + Send + Sync + 'static>;

pub struct TrayHandle {
    pub events: tokio::sync::mpsc::UnboundedReceiver<TrayEvent>,
    command_tx: std::sync::mpsc::Sender<TrayCommand>,
    join: Option<std::thread::JoinHandle<()>>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    hwnd: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl TrayHandle {
    pub fn send(&self, command: TrayCommand) -> bool {
        let sent = self.command_tx.send(command).is_ok();
        platform::wake(self.hwnd.load(std::sync::atomic::Ordering::SeqCst));
        sent
    }

    pub fn close(&self) {
        let hwnd = self.hwnd.load(std::sync::atomic::Ordering::SeqCst);
        if hwnd != 0 {
            platform::close_window(hwnd);
        } else {
            let _ = self.command_tx.send(TrayCommand::Close);
        }
        platform::wake(hwnd);
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn join(mut self) {
        self.close();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        if self.hwnd.load(std::sync::atomic::Ordering::SeqCst) != 0 {
            self.close();
        }
    }
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut result: String = text.chars().take(max.saturating_sub(1)).collect();
    result.push('…');
    result
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        ffi::c_void,
        sync::{
            Mutex,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        thread,
        time::Duration,
    };

    type Hwnd = *mut c_void;

    const NIM_ADD: u32 = 0;
    const NIM_DELETE: u32 = 2;
    const NIM_MODIFY: u32 = 1;
    const NIF_MESSAGE: u32 = 0x1;
    const NIF_ICON: u32 = 0x2;
    const NIF_TIP: u32 = 0x4;
    const WM_CLOSE: u32 = 0x0010;
    const WM_DESTROY: u32 = 0x0002;
    const WM_NULL: u32 = 0x0000;
    const WM_APP: u32 = 0x8000;
    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    const WM_TRAY_QUIT_COMMAND: u32 = WM_APP + 2;
    const WM_TRAY_OPEN_COMMAND: u32 = WM_APP + 3;
    const WM_TRAY_WAKE: u32 = WM_APP + 4;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const MF_STRING: u32 = 0x0000;
    const MF_SEPARATOR: u32 = 0x0800;
    const MF_GRAYED: u32 = 0x0001;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_RETURNCMD: u32 = 0x0100;
    const MB_YESNO: u32 = 0x0004;
    const MB_ICONWARNING: u32 = 0x0030;
    const MB_DEFBUTTON2: u32 = 0x0100;
    const IDYES: i32 = 6;
    const IDI_APPLICATION: usize = 32512;
    const MENU_OPEN: i32 = 1;
    const MENU_QUIT: i32 = 2;
    const TRAY_ICON_ID: u32 = 1;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
        private: u32,
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: Hwnd,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: Guid,
        h_balloon_icon: *mut c_void,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        h_br_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: *mut c_void,
            instance: *mut c_void,
            param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(exit_code: i32);
        fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn LoadIconW(instance: *mut c_void, icon_name: *const u16) -> *mut c_void;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        fn TrackPopupMenu(
            menu: *mut c_void,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: Hwnd,
            rect: *const c_void,
        ) -> i32;
        fn CreatePopupMenu() -> *mut c_void;
        fn AppendMenuW(menu: *mut c_void, flags: u32, item: usize, text: *const u16) -> i32;
        fn DestroyMenu(menu: *mut c_void) -> i32;
        fn MessageBoxW(hwnd: Hwnd, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }

    struct TrayContext {
        snapshot: TraySnapshot,
        open_url: TrayOpenUrl,
        events: tokio::sync::mpsc::UnboundedSender<TrayEvent>,
        hwnd: Arc<AtomicUsize>,
        icon_added: AtomicBool,
    }

    static CONTEXT: Mutex<Option<Arc<TrayContext>>> = Mutex::new(None);

    fn current_context() -> Option<Arc<TrayContext>> {
        CONTEXT
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(Arc::clone))
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn fill_tip(destination: &mut [u16; 128], text: &str) {
        destination.fill(0);
        for (slot, value) in destination.iter_mut().take(127).zip(text.encode_utf16()) {
            *slot = value;
        }
    }

    fn base_notify_data(hwnd: Hwnd, icon: *mut c_void, tip: &str) -> NotifyIconDataW {
        let mut data = NotifyIconDataW {
            cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
            hwnd,
            u_id: TRAY_ICON_ID,
            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            u_callback_message: WM_TRAY_CALLBACK,
            h_icon: icon,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            },
            h_balloon_icon: std::ptr::null_mut(),
        };
        fill_tip(&mut data.sz_tip, tip);
        data
    }

    fn update_tooltip(ctx: &TrayContext, tip: &str) {
        let hwnd_value = ctx.hwnd.load(Ordering::SeqCst);
        if hwnd_value == 0 || !ctx.icon_added.load(Ordering::SeqCst) {
            return;
        }
        let hwnd = hwnd_value as Hwnd;
        let icon = unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION as *const u16) };
        let mut data = base_notify_data(hwnd, icon, tip);
        data.u_flags = NIF_TIP;
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &mut data);
        }
    }

    fn remove_icon(ctx: &TrayContext) {
        let hwnd_value = ctx.hwnd.load(Ordering::SeqCst);
        if hwnd_value == 0 || !ctx.icon_added.swap(false, Ordering::SeqCst) {
            return;
        }
        let hwnd = hwnd_value as Hwnd;
        let icon = unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION as *const u16) };
        let mut data = base_notify_data(hwnd, icon, "");
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &mut data);
        }
    }

    fn open_dashboard(ctx: &TrayContext) {
        let state = (ctx.snapshot)();
        if !state.dashboard_url.is_empty() {
            (ctx.open_url)(&state.dashboard_url);
        }
        let _ = ctx.events.send(TrayEvent::OpenDashboardRequested);
    }

    fn request_quit(ctx: &TrayContext) {
        let state = (ctx.snapshot)();
        let text = wide(&state.quit_confirmation_text());
        let caption = wide("Quitter Ro0t");
        let answer = unsafe {
            MessageBoxW(
                ctx.hwnd.load(Ordering::SeqCst) as Hwnd,
                text.as_ptr(),
                caption.as_ptr(),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        if answer == IDYES {
            let _ = ctx.events.send(TrayEvent::QuitRequested {
                active_jobs: state.active_jobs,
                job_labels: state.active_job_labels.clone(),
            });
            unsafe { PostQuitMessage(0) };
        } else {
            let _ = ctx.events.send(TrayEvent::QuitCancelled);
        }
    }

    fn show_menu(hwnd: Hwnd, ctx: &TrayContext) {
        let state = (ctx.snapshot)();
        update_tooltip(ctx, &state.tooltip());
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return;
        }
        let append = |flags: u32, item: usize, label: &str| {
            let label = wide(label);
            unsafe {
                AppendMenuW(menu, flags, item, label.as_ptr());
            }
        };
        for line in state.status_lines() {
            append(MF_STRING | MF_GRAYED, 0, &line);
        }
        append(MF_SEPARATOR, 0, "");
        append(MF_STRING, MENU_OPEN as usize, "Ouvrir le tableau de bord");
        append(MF_STRING, MENU_QUIT as usize, "Quitter Ro0t");
        let mut point = Point { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut point);
            SetForegroundWindow(hwnd);
            let command = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                point.x,
                point.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match command {
                MENU_OPEN => open_dashboard(ctx),
                MENU_QUIT => request_quit(ctx),
                _ => {}
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_TRAY_CALLBACK => {
                if let Some(ctx) = current_context() {
                    match (lparam as u32) & 0xffff {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => open_dashboard(&ctx),
                        WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd, &ctx),
                        _ => {}
                    }
                }
                0
            }
            WM_TRAY_OPEN_COMMAND => {
                if let Some(ctx) = current_context() {
                    open_dashboard(&ctx);
                }
                0
            }
            WM_TRAY_QUIT_COMMAND => {
                if let Some(ctx) = current_context() {
                    request_quit(&ctx);
                }
                0
            }
            WM_TRAY_WAKE => 0,
            WM_CLOSE => {
                if let Some(ctx) = current_context() {
                    remove_icon(&ctx);
                }
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn wake(hwnd: usize) {
        if hwnd != 0 {
            unsafe { PostMessageW(hwnd as Hwnd, WM_TRAY_WAKE, 0, 0) };
        }
    }

    pub fn close_window(hwnd: usize) {
        if hwnd != 0 {
            unsafe { PostMessageW(hwnd as Hwnd, WM_CLOSE, 0, 0) };
        }
    }

    pub fn run(
        initial_state: TrayState,
        snapshot: TraySnapshot,
        open_url: TrayOpenUrl,
    ) -> Result<TrayHandle, TrayError> {
        let (command_tx, command_rx) = std::sync::mpsc::channel::<TrayCommand>();
        let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel::<TrayEvent>();
        let (setup_tx, setup_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let closed = Arc::new(AtomicBool::new(false));
        let closed_thread = Arc::clone(&closed);
        let thread_events = event_tx.clone();
        let hwnd_slot = Arc::new(AtomicUsize::new(0));
        let thread_hwnd_slot = Arc::clone(&hwnd_slot);

        let join = thread::Builder::new()
            .name("ro0t-tray".to_owned())
            .spawn(move || {
                let ctx = Arc::new(TrayContext {
                    snapshot,
                    open_url,
                    events: event_tx,
                    hwnd: thread_hwnd_slot,
                    icon_added: AtomicBool::new(false),
                });
                if let Ok(mut guard) = CONTEXT.lock() {
                    *guard = Some(Arc::clone(&ctx));
                }
                let class_name = wide(&format!(
                    "Ro0tSecurityConsoleTrayClass{}",
                    std::process::id()
                ));
                let window_title = wide("Ro0t Security Console");
                let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
                let icon =
                    unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION as *const u16) };
                let class = WndClassW {
                    style: 0,
                    lpfn_wnd_proc: Some(wnd_proc),
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: instance,
                    h_icon: icon,
                    h_cursor: std::ptr::null_mut(),
                    h_br_background: std::ptr::null_mut(),
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: class_name.as_ptr(),
                };
                unsafe {
                    RegisterClassW(&class);
                }
                let hwnd = unsafe {
                    CreateWindowExW(
                        0,
                        class_name.as_ptr(),
                        window_title.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        instance,
                        std::ptr::null_mut(),
                    )
                };
                if hwnd.is_null() {
                    let _ = setup_tx.send(Err(
                        "création de la fenêtre de zone de notification impossible".to_owned(),
                    ));
                    let _ = thread_events.send(TrayEvent::Error(
                        "initialisation du tray impossible".to_owned(),
                    ));
                    if let Ok(mut guard) = CONTEXT.lock() {
                        *guard = None;
                    }
                    closed_thread.store(true, Ordering::SeqCst);
                    return;
                }
                ctx.hwnd.store(hwnd as usize, Ordering::SeqCst);
                let mut notify = base_notify_data(hwnd, icon, &initial_state.tooltip());
                let added = unsafe { Shell_NotifyIconW(NIM_ADD, &mut notify) };
                if added == 0 {
                    let _ = setup_tx.send(Err(
                        "ajout de l'icône de zone de notification impossible".to_owned(),
                    ));
                    let _ = thread_events.send(TrayEvent::Error(
                        "ajout de l'icône tray impossible".to_owned(),
                    ));
                    unsafe { DestroyWindow(hwnd) };
                    if let Ok(mut guard) = CONTEXT.lock() {
                        *guard = None;
                    }
                    closed_thread.store(true, Ordering::SeqCst);
                    return;
                }
                ctx.icon_added.store(true, Ordering::SeqCst);
                let _ = setup_tx.send(Ok(()));
                let _ = ctx.events.send(TrayEvent::Ready);

                let mut message = Msg {
                    hwnd: std::ptr::null_mut(),
                    message: 0,
                    wparam: 0,
                    lparam: 0,
                    time: 0,
                    pt: Point { x: 0, y: 0 },
                    private: 0,
                };
                loop {
                    while let Ok(command) = command_rx.try_recv() {
                        let message_id = match command {
                            TrayCommand::OpenDashboard => Some(WM_TRAY_OPEN_COMMAND),
                            TrayCommand::Quit => Some(WM_TRAY_QUIT_COMMAND),
                            TrayCommand::Refresh => {
                                let state = (ctx.snapshot)();
                                update_tooltip(&ctx, &state.tooltip());
                                None
                            }
                            TrayCommand::Close => Some(WM_CLOSE),
                        };
                        if let Some(message_id) = message_id {
                            unsafe { PostMessageW(hwnd, message_id, 0, 0) };
                        }
                    }
                    let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
                    if result <= 0 {
                        break;
                    }
                    unsafe {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
                remove_icon(&ctx);
                if let Ok(mut guard) = CONTEXT.lock() {
                    *guard = None;
                }
                let _ = ctx.events.send(TrayEvent::Stopped);
                closed_thread.store(false, Ordering::SeqCst);
            })
            .map_err(|error| TrayError::Initialization(format!("thread tray: {error}")))?;

        match setup_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(TrayHandle {
                events: event_rx,
                command_tx,
                join: Some(join),
                closed,
                hwnd: hwnd_slot,
            }),
            Ok(Err(message)) => {
                let _ = join.join();
                Err(TrayError::Initialization(message))
            }
            Err(_) => {
                let _ = command_tx.send(TrayCommand::Quit);
                Err(TrayError::Initialization(
                    "délai dépassé lors de l'initialisation du tray".to_owned(),
                ))
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn wake(_hwnd: usize) {}

    pub fn close_window(_hwnd: usize) {}

    pub fn run(
        _initial_state: TrayState,
        _snapshot: TraySnapshot,
        _open_url: TrayOpenUrl,
    ) -> Result<TrayHandle, TrayError> {
        Err(TrayError::Unsupported(format!(
            "icône de zone de notification non prise en charge sur {} ; le service reste supervisé au premier plan",
            std::env::consts::OS
        )))
    }
}

pub fn run_tray(
    state: TrayState,
    snapshot: TraySnapshot,
    open_url: TrayOpenUrl,
) -> Result<TrayHandle, TrayError> {
    platform::run(state, snapshot, open_url)
}

// ---------------------------------------------------------------------------
// Optional login autostart
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AutostartStatus {
    pub supported: bool,
    pub enabled: bool,
    pub mechanism: &'static str,
    pub location: String,
    pub note: String,
}

#[cfg(windows)]
fn hidden_command(program: &str, args: &[&str]) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new(program);
    command.args(args).creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(windows)]
pub fn autostart_status() -> AutostartStatus {
    let location = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_owned();
    let output = hidden_command("reg", &["query", &location, "/v", "Ro0tSecurityConsole"]).output();
    let enabled = output
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).contains("__serve"))
        .unwrap_or(false);
    AutostartStatus {
        supported: true,
        enabled,
        mechanism: "Valeur HKCU Run (session utilisateur Windows, sans élévation)",
        location,
        note: "Démarre le service local et son icône tray à l'ouverture de session. Le navigateur n'est pas ouvert automatiquement au démarrage."
            .to_owned(),
    }
}

#[cfg(windows)]
pub fn set_autostart_enabled(enabled: bool) -> Result<AutostartStatus, String> {
    let location = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        let executable = std::env::current_exe()
            .map_err(|error| format!("chemin de l'exécutable introuvable: {error}"))?
            .display()
            .to_string();
        let value = format!("\"{executable}\" __serve");
        let status = hidden_command(
            "reg",
            &[
                "add",
                location,
                "/v",
                "Ro0tSecurityConsole",
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ],
        )
        .output()
        .map_err(|error| format!("échec de reg add: {error}"))?;
        if !status.status.success() {
            return Err(format!(
                "échec de l'enregistrement du démarrage automatique: {}",
                String::from_utf8_lossy(&status.stderr).trim()
            ));
        }
    } else {
        let output = hidden_command(
            "reg",
            &["delete", location, "/v", "Ro0tSecurityConsole", "/f"],
        )
        .output()
        .map_err(|error| format!("échec de reg delete: {error}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.contains("introuvable") && !stderr.contains("unable to find") {
                return Err(format!(
                    "échec de la suppression du démarrage automatique: {}",
                    stderr.trim()
                ));
            }
        }
    }
    Ok(autostart_status())
}

#[cfg(target_os = "linux")]
pub fn autostart_status() -> AutostartStatus {
    let path = linux_autostart_path();
    let location = path.display().to_string();
    AutostartStatus {
        supported: true,
        enabled: path.exists(),
        mechanism: "Fichier XDG autostart (~/.config/autostart)",
        location,
        note: "Démarre le service local et son icône tray dans les environnements de bureau respectant XDG Autostart."
            .to_owned(),
    }
}

#[cfg(target_os = "linux")]
fn linux_autostart_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })
        .unwrap_or_else(|| std::path::PathBuf::from(".config"));
    base.join("autostart").join("ro0t-console.desktop")
}

#[cfg(target_os = "linux")]
pub fn set_autostart_enabled(enabled: bool) -> Result<AutostartStatus, String> {
    let path = linux_autostart_path();
    if enabled {
        let executable = std::env::current_exe()
            .map_err(|error| format!("chemin de l'exécutable introuvable: {error}"))?
            .display()
            .to_string();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("création du dossier autostart impossible: {error}"))?;
        }
        let escaped = executable.replace('\\', "\\\\").replace('"', "\\\"");
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=Ro0t Security Console\nComment=Service local et icône tray Ro0t\nExec=\"{escaped}\" __serve\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(&path, content)
            .map_err(|error| format!("écriture du fichier autostart impossible: {error}"))?;
    } else if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|error| format!("suppression du fichier autostart impossible: {error}"))?;
    }
    Ok(autostart_status())
}

#[cfg(target_os = "macos")]
pub fn autostart_status() -> AutostartStatus {
    match macos_autostart_path() {
        Ok(path) => {
            let location = path.display().to_string();
            AutostartStatus {
                supported: true,
                enabled: path.exists(),
                mechanism: "LaunchAgent utilisateur (~/Library/LaunchAgents)",
                location,
                note: "Démarre le service local à l'ouverture de session (source macOS préservée ; le tray natif n'est pas disponible sur macOS)."
                    .to_owned(),
            }
        }
        Err(error) => AutostartStatus {
            supported: false,
            enabled: false,
            mechanism: "LaunchAgent utilisateur indisponible",
            location: String::new(),
            note: error,
        },
    }
}

#[cfg(target_os = "macos")]
fn macos_autostart_path() -> Result<std::path::PathBuf, String> {
    std::env::var_os("HOME")
        .map(|home| {
            std::path::PathBuf::from(home)
                .join("Library")
                .join("LaunchAgents")
                .join("com.ro0t.console.plist")
        })
        .ok_or_else(|| "dossier personnel introuvable".to_owned())
}

#[cfg(target_os = "macos")]
pub fn set_autostart_enabled(enabled: bool) -> Result<AutostartStatus, String> {
    let path = macos_autostart_path()?;
    if enabled {
        let executable = std::env::current_exe()
            .map_err(|error| format!("chemin de l'exécutable introuvable: {error}"))?
            .display()
            .to_string();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("création du dossier LaunchAgents impossible: {error}"))?;
        }
        let escaped = executable
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>com.ro0t.console</string>\n  <key>ProgramArguments</key>\n  <array>\n    <string>{escaped}</string>\n    <string>__serve</string>\n  </array>\n  <key>RunAtLoad</key><true/>\n  <key>KeepAlive</key><false/>\n</dict>\n</plist>\n"
        );
        std::fs::write(&path, content)
            .map_err(|error| format!("écriture du LaunchAgent impossible: {error}"))?;
    } else if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|error| format!("suppression du LaunchAgent impossible: {error}"))?;
    }
    Ok(autostart_status())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn autostart_status() -> AutostartStatus {
    AutostartStatus {
        supported: false,
        enabled: false,
        mechanism: "indisponible sur la plateforme",
        location: String::new(),
        note: "Le démarrage automatique n'est pas pris en charge sur cette plateforme.".to_owned(),
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn set_autostart_enabled(_enabled: bool) -> Result<AutostartStatus, String> {
    Err("démarrage automatique indisponible sur cette plateforme".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_and_confirmation_include_active_jobs() {
        let state = TrayState {
            dashboard_url: "http://127.0.0.1:4310/#ro0t_token=secret".to_owned(),
            port: 4310,
            version: "0.1.6".to_owned(),
            active_jobs: 2,
            active_job_labels: vec![
                "network_scan (running) — 3/10".to_owned(),
                "tcp_scan (queued) — 0/5".to_owned(),
            ],
            running: true,
        };
        let tooltip = state.tooltip();
        assert!(tooltip.contains("v0.1.6"));
        assert!(tooltip.contains("4310"));
        assert!(tooltip.contains("2 scan(s) actif(s)"));
        let confirmation = state.quit_confirmation_text();
        assert!(confirmation.contains("2 scan(s) actif(s) seront interrompu(s)"));
        assert!(confirmation.contains("network_scan"));
        assert!(confirmation.contains("Confirmer ?"));
        assert!(
            state
                .status_lines()
                .iter()
                .any(|line| line.contains("2 scan(s) actif(s)"))
        );
    }

    #[test]
    fn idle_confirmation_is_explicit_about_no_active_scan() {
        let state = TrayState {
            version: "0.1.6".to_owned(),
            running: true,
            port: 4310,
            ..TrayState::default()
        };
        let confirmation = state.quit_confirmation_text();
        assert!(confirmation.contains("Aucun scan actif"));
        assert!(confirmation.contains("service local"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_tray_handle_registers_and_closes_cleanly() {
        let state = TrayState {
            dashboard_url: "http://127.0.0.1:1/#ro0t_token=test".to_owned(),
            port: 1,
            version: "test".to_owned(),
            active_jobs: 0,
            active_job_labels: Vec::new(),
            running: true,
        };
        let snapshot: TraySnapshot = Arc::new(TrayState::default);
        let open_url: TrayOpenUrl = Arc::new(|_| {});
        match run_tray(state, snapshot, open_url) {
            Ok(handle) => {
                handle.join();
            }
            Err(TrayError::Initialization(message)) => {
                panic!("tray initialization unexpectedly failed: {message}");
            }
            Err(TrayError::Unsupported(_)) => {}
        }
    }
}
