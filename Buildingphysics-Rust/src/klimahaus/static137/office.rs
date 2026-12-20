//! Start only the compiled-in Windows adapters for ProCasaClima 1.3.7.
use anyhow::{Context, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) fn script(file: &Path) -> Result<Command> {
    let shell = PathBuf::from(std::env::var_os("SystemRoot").context("Windows")?)
        .join("System32/WindowsPowerShell/v1.0");
    let mut command = Command::new(shell.join("powershell.exe"));
    // A PowerShell 7 or IDE parent may pass a module path which cannot
    // resolve Get-FileHash in Windows PowerShell. Scope this to the child.
    command
        .env("PSModulePath", shell.join("Modules"))
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-STA", "-File"])
        .arg(file);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn windows_excel_adapters_resolve_inbox_modules_in_child_only() -> Result<()> {
        let path = Path::new("Studio Bolzano & prova/Calcolo.ps1");
        let parent = std::env::var_os("PSModulePath");
        let command = script(path)?;
        let shell = Path::new(command.get_program());
        assert!(shell.is_absolute() && shell.ends_with("v1.0/powershell.exe"));
        let modules = shell.parent().unwrap().join("Modules");
        assert_eq!(
            command.get_envs().collect::<Vec<_>>(),
            [(OsStr::new("PSModulePath"), Some(modules.as_os_str()))]
        );
        let args = command.get_args().collect::<Vec<_>>();
        assert_eq!(
            &args[args.len() - 2..],
            [OsStr::new("-File"), path.as_os_str()]
        );
        assert!(args.contains(&OsStr::new("-NoProfile")));
        assert!(args.contains(&OsStr::new("-NonInteractive")));
        assert!(args.contains(&OsStr::new("-STA")));
        assert_eq!(std::env::var_os("PSModulePath"), parent);
        Ok(())
    }
}
