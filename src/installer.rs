#[cfg(target_os = "windows")]
mod imp {
    use crate::autostart;
    use std::fs;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\QuotaBar";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

    fn install_dir() -> Result<PathBuf, String> {
        let base = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| "No se encontró LOCALAPPDATA".to_string())?;
        Ok(PathBuf::from(base).join("QuotaBar"))
    }

    fn installed_exe() -> Result<PathBuf, String> {
        Ok(install_dir()?.join("quotabar.exe"))
    }

    fn start_menu_shortcut() -> Result<PathBuf, String> {
        let appdata = std::env::var_os("APPDATA")
            .ok_or_else(|| "No se encontró APPDATA".to_string())?;
        Ok(PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("QuotaBar.lnk"))
    }

    fn run_reg(args: &[&str]) -> Result<(), String> {
        let out = Command::new("reg")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Error ejecutando reg: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    fn stop_other_instances() {
        let my_pid = std::process::id();
        let script = format!(
            "Get-Process -Name 'quotabar' -ErrorAction SilentlyContinue | Where-Object {{ $_.Id -ne {my_pid} }} | Stop-Process -Force"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    fn create_shortcut(lnk: &Path, target: &Path, work_dir: &Path) {
        let lnk_s = lnk.display().to_string().replace('\'', "''");
        let tgt_s = target.display().to_string().replace('\'', "''");
        let wd_s = work_dir.display().to_string().replace('\'', "''");
        let ps = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{lnk_s}'); \
             $s.TargetPath = '{tgt_s}'; \
             $s.WorkingDirectory = '{wd_s}'; \
             $s.Description = 'QuotaBar - Native Windows 11 AI Quota Monitor'; \
             $s.Save()"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    pub fn install() -> Result<(), String> {
        let src = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
        let dir = install_dir()?;
        let dst = installed_exe()?;

        stop_other_instances();
        fs::create_dir_all(&dir).map_err(|e| format!("create_dir_all: {e}"))?;

        if src != dst {
            fs::copy(&src, &dst).map_err(|e| format!("No se pudo copiar el ejecutable: {e}"))?;
        }

        let size_kb = fs::metadata(&dst)
            .map(|m| (m.len() / 1024).max(1))
            .unwrap_or(2048);
        let dst_str = dst.display().to_string();
        let dir_str = dir.display().to_string();
        let uninstall_cmd = format!("\"{dst_str}\" --uninstall");
        let size_str = size_kb.to_string();

        run_reg(&["add", UNINSTALL_KEY, "/v", "DisplayName", "/t", "REG_SZ", "/d", "QuotaBar", "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", APP_VERSION, "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "Publisher", "/t", "REG_SZ", "/d", "Krlooo", "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "InstallLocation", "/t", "REG_SZ", "/d", &dir_str, "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "DisplayIcon", "/t", "REG_SZ", "/d", &dst_str, "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "UninstallString", "/t", "REG_SZ", "/d", &uninstall_cmd, "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "QuietUninstallString", "/t", "REG_SZ", "/d", &uninstall_cmd, "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "EstimatedSize", "/t", "REG_DWORD", "/d", &size_str, "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "NoModify", "/t", "REG_DWORD", "/d", "1", "/f"])?;
        run_reg(&["add", UNINSTALL_KEY, "/v", "NoRepair", "/t", "REG_DWORD", "/d", "1", "/f"])?;

        if let Ok(lnk) = start_menu_shortcut() {
            create_shortcut(&lnk, &dst, &dir);
        }

        // If autostart was already enabled, repoint it to the installed exe.
        if autostart::is_enabled() {
            let run_val = format!("\"{dst_str}\"");
            let _ = run_reg(&[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "QuotaBar",
                "/t",
                "REG_SZ",
                "/d",
                &run_val,
                "/f",
            ]);
        }

        Ok(())
    }

    pub fn uninstall() -> Result<(), String> {
        stop_other_instances();
        let _ = autostart::set_enabled(false);
        let _ = run_reg(&["delete", UNINSTALL_KEY, "/f"]);

        if let Ok(lnk) = start_menu_shortcut() {
            let _ = fs::remove_file(lnk);
        }

        if let Ok(dir) = install_dir() {
            let dir_str = dir.display().to_string();
            // Schedule self-deletion after this process exits.
            let cmd = format!("ping 127.0.0.1 -n 2 > nul & rmdir /S /Q \"{dir_str}\"");
            let _ = Command::new("cmd")
                .args(["/C", &cmd])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn install() -> Result<(), String> {
        Err("Instalador solo soportado en Windows".into())
    }
    pub fn uninstall() -> Result<(), String> {
        Err("Desinstalador solo soportado en Windows".into())
    }
}

pub use imp::{install, uninstall};
