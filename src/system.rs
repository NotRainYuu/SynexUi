//! The few things only the operating system knows. Here is all the unsafe code of the library.

#[cfg(windows)]
pub(crate) mod tray;

/// Open a web address, which was checked before, with the program the user chose for it.
pub(crate) fn open_url(url: String) {
    // It may take a moment, and waits for other programs.
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
            let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
            let (verb, url) = (wide("open"), wide(&url));
            let none = std::ptr::null();
            // SAFETY: both texts end with a zero and live until the call returns.
            let done = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), url.as_ptr(), none, none, SW_SHOWNORMAL) };
            if done as usize <= 32 {
                log::warn!("could not open the browser");
            }
        }
        #[cfg(not(windows))]
        {
            let program = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
            if let Err(e) = std::process::Command::new(program).arg(&url).status() {
                log::warn!("could not open the browser: {e}");
            }
        }
    });
}

/// The user has turned off animations in the settings of the system. Read on Windows only so
/// far; elsewhere use [`Ui::set_reduced_motion`](crate::Ui::set_reduced_motion).
pub(crate) fn reduced_motion() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on: windows_sys::core::BOOL = 1;
        // SAFETY: this action writes one BOOL, which `on` has room for.
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        ok != 0 && on == 0
    }
    #[cfg(not(windows))]
    false
}

/// The number that says what this version of Windows can do.
#[cfg(windows)]
pub(crate) fn windows_build() -> u32 {
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    // SAFETY: the function fills in the structure it is given.
    unsafe { windows_sys::Wdk::System::SystemServices::RtlGetVersion(&mut v) };
    v.dwBuildNumber
}

/// The window is on another virtual desktop: it is neither hidden nor minimised, but nobody can
/// see it. Known on Windows only.
pub(crate) fn is_elsewhere(window: &winit::window::Window) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) else { return false };
        let mut cloaked = 0u32;
        // SAFETY: the window lives as long as `window`, and this attribute is a DWORD, which `cloaked` has room for.
        let done = unsafe { DwmGetWindowAttribute(h.hwnd.get() as _, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), size_of::<u32>() as u32) };
        done == 0 && cloaked != 0
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        false
    }
}

/// Seconds east of UTC right now, summer time included.
#[cfg(windows)]
pub(crate) fn utc_offset() -> Option<i32> {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION};
    let mut z = TIME_ZONE_INFORMATION::default();
    // SAFETY: the function fills in the structure it is given.
    let season = unsafe { GetTimeZoneInformation(&mut z) };
    let extra = match season {
        TIME_ZONE_ID_INVALID => return None,
        2 => z.DaylightBias,
        1 => z.StandardBias,
        _ => 0,
    };
    // Minutes to add to local time to get UTC.
    let minutes = z.Bias + extra;
    (minutes.abs() <= 1440).then_some(-minutes * 60)
}
