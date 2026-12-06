#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemTheme {
    pub taskbar_light: bool,
    pub apps_light: bool,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::SystemTheme;

    const HKEY_CURRENT_USER: isize = -2147483647; // 0x80000001
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut u32,
            pcb_data: *mut u32,
        ) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_dword(sub_key: &[u16], value_name: &str) -> Option<u32> {
        let val = wide(value_name);
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub_key.as_ptr(),
                val.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data,
                &mut size,
            )
        };
        if status == 0 { Some(data) } else { None }
    }

    pub fn detect() -> SystemTheme {
        let sub_key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let taskbar_light = read_dword(&sub_key, "SystemUsesLightTheme")
            .map(|v| v != 0)
            .unwrap_or(false);
        let apps_light = read_dword(&sub_key, "AppsUseLightTheme")
            .map(|v| v != 0)
            .unwrap_or(taskbar_light);
        SystemTheme {
            taskbar_light,
            apps_light,
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::SystemTheme;

    pub fn detect() -> SystemTheme {
        SystemTheme::default()
    }
}

pub use imp::detect;
