use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime, WindowEvent};

use crate::vault::VaultState;

pub static EXIT_REQUESTED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Schedule {
    generation: u64,
    deadline: Option<Instant>,
}

/// One long-lived worker thread (condvar wait) instead of a thread per activity.
/// Zero polling, zero CPU while idle, no thread churn on repeated activity.
pub struct AutoLockScheduler {
    inner: Arc<(Mutex<Schedule>, Condvar)>,
    started: AtomicBool,
    app_handle: Arc<OnceLock<AppHandle>>,
}

impl Default for AutoLockScheduler {
    fn default() -> Self {
        Self {
            inner: Arc::new((Mutex::new(Schedule::default()), Condvar::new())),
            started: AtomicBool::new(false),
            app_handle: Arc::new(OnceLock::new()),
        }
    }
}

impl AutoLockScheduler {
    pub fn cancel(&self) {
        let (lock, cvar) = &*self.inner;
        let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
        s.generation = s.generation.wrapping_add(1);
        s.deadline = None;
        cvar.notify_all();
    }

    pub fn arm(&self, app: AppHandle) {
        let Some(state) = app.try_state::<Arc<VaultState>>() else { return; };
        let minutes = state.get_auto_lock_minutes();
        if minutes == 0 || !state.is_unlocked() {
            self.cancel();
            return;
        }
        let remaining = state.auto_lock_remaining().unwrap_or_default();
        let _ = self.app_handle.set(app);
        let deadline = Instant::now() + remaining;
        {
            let (lock, cvar) = &*self.inner;
            let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
            s.generation = s.generation.wrapping_add(1);
            s.deadline = Some(deadline);
            cvar.notify_all();
        }
        if !self.started.swap(true, Ordering::SeqCst) {
            let inner = Arc::clone(&self.inner);
            let app_handle = Arc::clone(&self.app_handle);
            std::thread::Builder::new()
                .name("pass-autolock".into())
                .spawn(move || {
                    let (lock, cvar) = &*inner;
                    loop {
                        let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(deadline) = s.deadline else {
                            s = cvar.wait(s).unwrap_or_else(|e| e.into_inner());
                            continue;
                        };
                        let now = Instant::now();
                        if deadline > now {
                            let (guard, _) = cvar
                                .wait_timeout(s, deadline - now)
                                .unwrap_or_else(|e| e.into_inner());
                            s = guard;
                            continue;
                        }
                        // Deadline reached: clear schedule before touching state.
                        s.deadline = None;
                        s.generation = s.generation.wrapping_add(1);
                        drop(s);
                        if let Some(app) = app_handle.get() {
                            if let Some(state) = app.try_state::<Arc<VaultState>>() {
                                if state.is_unlocked() {
                                    if state.should_auto_lock_now() {
                                        lock_vault(app);
                                    } else if let Some(scheduler) = app.try_state::<AutoLockScheduler>() {
                                        // A concurrent activity event may have refreshed the deadline.
                                        // Re-arm from the actual last-activity timestamp, never leave
                                        // the scheduler permanently disarmed.
                                        scheduler.arm(app.clone());
                                    }
                                }
                            }
                        }
                    }
                })
                .expect("failed to spawn autolock worker");
        }
    }
}

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "Open PASS").build(app)?;
    let lock = MenuItemBuilder::with_id("lock", "Lock Vault").build(app)?;
    let exit = MenuItemBuilder::with_id("exit", "Exit PASS").build(app)?;
    let menu = MenuBuilder::new(app).items(&[&open, &lock, &exit]).build()?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("PASS")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            "lock" => lock_vault(app),
            "exit" => exit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    // Keep the TrayIcon alive for the entire app lifetime; dropping it removes the icon.
    let tray = builder.build(app)?;
    app.manage(tray);
    Ok(())
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn lock_vault<R: Runtime>(app: &AppHandle<R>) {
    if let Some(scheduler) = app.try_state::<AutoLockScheduler>() {
        scheduler.cancel();
    }
    if let Some(state) = app.try_state::<Arc<VaultState>>() {
        state.lock();
    }
    let _ = app.emit("vault-locked", ());
}

pub fn exit_app<R: Runtime>(app: &AppHandle<R>) {
    EXIT_REQUESTED.store(true, Ordering::SeqCst);
    lock_vault(app);
    app.exit(0);
}

pub fn handle_window_event<R: Runtime>(window: &tauri::Window<R>, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if !EXIT_REQUESTED.load(Ordering::SeqCst) {
            api.prevent_close();
            let _ = window.hide();
            // Closing to tray is a background transition, not permission to keep
            // decrypted account data and the vault key resident.
            lock_vault(window.app_handle());
        }
    }
}

pub fn setup_single_instance<R: Runtime>(app: &AppHandle<R>, _args: Vec<String>, _cwd: String) {
    show_main_window(app);
}

