use std::path::Path;

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// 记录窗口属性。`frame` 为窗口，`scene` 为画面名，`dark` 为预期主题，`size` 为预期尺寸，`centered` 为是否检查居中，`directory` 为报告目录。
pub(super) fn record(
    frame: &eframe::Frame,
    scene: &str,
    dark: bool,
    size: [f32; 2],
    centered: bool,
    directory: &Path,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_USE_IMMERSIVE_DARK_MODE, DwmGetWindowAttribute,
        };
        use windows_sys::Win32::{
            Foundation::RECT,
            Graphics::Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            },
            UI::{
                HiDpi::GetDpiForWindow,
                WindowsAndMessaging::{GetClientRect, GetWindowRect},
            },
        };
        let handle = frame.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("Expected a Win32 window".into());
        };
        let mut native_dark = 0_i32;
        // 窗口句柄属于当前帧，输出缓冲为一个 i32。
        let status = unsafe {
            DwmGetWindowAttribute(
                handle.hwnd.get() as _,
                DWMWA_USE_IMMERSIVE_DARK_MODE as _,
                (&mut native_dark as *mut i32).cast(),
                size_of::<i32>() as _,
            )
        };
        if status < 0 {
            return Err(format!("DWM query failed: {status:#x}"));
        }
        let hwnd = handle.hwnd.get() as _;
        let mut outer = RECT::default();
        let mut client = RECT::default();
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        // RECT 与 MONITORINFO 缓冲已初始化，句柄仍属于当前窗口。
        let bounds_ok = unsafe {
            GetWindowRect(hwnd, &mut outer) != 0
                && GetClientRect(hwnd, &mut client) != 0
                && GetMonitorInfoW(
                    MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                ) != 0
        };
        if !bounds_ok {
            return Err(std::io::Error::last_os_error().to_string());
        }
        // 查询当前窗口的 DPI，不修改系统缩放设置。
        let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
        let actual_size = [
            (client.right - client.left) as f32 / scale,
            (client.bottom - client.top) as f32 / scale,
        ];
        let size_matches =
            (actual_size[0] - size[0]).abs() <= 2.0 && (actual_size[1] - size[1]).abs() <= 2.0;
        let center_offset = [
            ((outer.left + outer.right) - (monitor.rcMonitor.left + monitor.rcMonitor.right)) / 2,
            ((outer.top + outer.bottom) - (monitor.rcMonitor.top + monitor.rcMonitor.bottom)) / 2,
        ];
        let center_matches = !centered || center_offset.iter().all(|offset| offset.abs() <= 2);
        let work_area_matches = outer.left >= monitor.rcWork.left
            && outer.top >= monitor.rcWork.top
            && outer.right <= monitor.rcWork.right
            && outer.bottom <= monitor.rcWork.bottom;
        let theme_matches = (native_dark != 0) == dark;
        let report = serde_json::json!({
            "scene": scene,
            "expected_dark": dark,
            "native_dark": native_dark != 0,
            "theme_matches": theme_matches,
            "expected_size": size,
            "actual_size": actual_size,
            "size_matches": size_matches,
            "center_checked": centered,
            "center_offset_pixels": center_offset,
            "center_matches": center_matches,
            "work_area_matches": work_area_matches,
            "matches": theme_matches && size_matches && center_matches && (!centered || work_area_matches)
        });
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        std::fs::write(
            directory.join(format!("{scene}-native.json")),
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        println!(
            "Native window {scene}: expected_dark={dark}, actual_dark={}, theme={theme_matches}, size={size_matches}, center={center_matches}",
            native_dark != 0,
        );
    }
    #[cfg(not(windows))]
    let _ = (frame, scene, dark, size, centered, directory);
    Ok(())
}
