// src-tauri/src/overlay.rs
//! Keeps the achievement overlay above fullscreen games.
//!
//! Fullscreen games commonly mark their own window as topmost, which pushes a window that was
//! only made topmost once at startup underneath them. Re-asserting `HWND_TOPMOST` right before
//! showing something puts the overlay back at the top of the topmost band, without ever
//! activating it (stealing focus would minimise an exclusive-fullscreen game).
use tauri::{window::Color, AppHandle, Manager, Runtime, WebviewWindow};

pub const OVERLAY_LABEL: &str = "achievement-overlay";

/// Shared WebView2 browser arguments. All webviews of the app share one WebView2 environment,
/// so the main window (tauri.conf.json → `additionalBrowserArgs`) must use the exact same string.
///
/// Besides wry's defaults, this disables Chromium's native window occlusion tracking and
/// background throttling: otherwise, as soon as a fullscreen game covers the overlay, the page
/// is considered hidden and `requestAnimationFrame`/timers are frozen, so notifications only
/// appear once the game is alt-tabbed.
pub const WEBVIEW_BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-background-timer-throttling --disable-backgrounding-occluded-windows --disable-renderer-backgrounding";

/// Creates the achievement overlay window if it does not already exist.
/// Safe to call repeatedly; must be invoked on the main thread on Windows.
pub fn ensure_overlay_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    if app.get_webview_window(OVERLAY_LABEL).is_some() {
        return Ok(());
    }

    let is_minimized = std::env::args().any(|a| a == "--minimized");
    let overlay_url = if cfg!(debug_assertions) && !is_minimized {
        "http://127.0.0.1:5173/overlay"
    } else {
        "/overlay"
    };

    let overlay_win = tauri::WebviewWindowBuilder::new(
        app,
        OVERLAY_LABEL,
        tauri::WebviewUrl::App(overlay_url.into()),
    )
    // Must match the main window's `additionalBrowserArgs` (shared WebView2 environment)
    .additional_browser_args(WEBVIEW_BROWSER_ARGS)
    .title("")
    .inner_size(480.0, 560.0)
    .position(30.0, 30.0)
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .background_color(Color(0, 0, 0, 0))
    .always_on_top(true)
    .skip_taskbar(true)
    // Never take focus: activating a window over an exclusive-fullscreen game minimises it
    .focused(false)
    .focusable(false)
    .visible(true)
    .build()
    .map_err(|e| e.to_string())?;

    overlay_win
        .set_ignore_cursor_events(true)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn raise_window<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_SHOWWINDOW,
        };

        match window.hwnd() {
            Ok(handle) => {
                let hwnd = HWND(handle.0 as _);
                let result = unsafe {
                    SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOACTIVATE
                            | SWP_NOOWNERZORDER
                            | SWP_SHOWWINDOW
                            | SWP_ASYNCWINDOWPOS,
                    )
                };
                if let Err(e) = result {
                    log::warn!("[overlay] SetWindowPos(HWND_TOPMOST) failed: {}", e);
                }
            }
            Err(e) => log::warn!("[overlay] Could not get overlay HWND: {}", e),
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = window.set_always_on_top(true);
    }
}

/// Brings the overlay window back to the top of the z-order without activating it.
pub fn raise<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(OVERLAY_LABEL) else {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Err(e) = ensure_overlay_window(&handle) {
                log::warn!("[overlay] Deferred overlay creation failed: {}", e);
                return;
            }
            if let Some(win) = handle.get_webview_window(OVERLAY_LABEL) {
                raise_window(&win);
            }
        });
        return;
    };

    raise_window(&window);
}

#[tauri::command]
pub fn raise_overlay(app: AppHandle) {
    raise(&app);
}
