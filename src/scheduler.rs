//! Runs `Oxywall --rotate` through the scheduler of the system.

use crate::config::Rotation;
use anyhow::Result;

/// How often the scheduler wakes the app: a divisor of the interval, 15 minutes at most,
/// so that long intervals survive reboots.
fn cadence_minutes(rotation: &Rotation) -> u64 {
    let (mut a, mut b) = (rotation.seconds() / 60, 15);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use crate::wallpaper::{powershell, run};

    pub fn install(exe: &str, minutes: u64) -> Result<()> {
        let script = "$ErrorActionPreference = 'Stop'; \
            $action = New-ScheduledTaskAction -Execute $env:OXYWALL_EXE -Argument '--rotate'; \
            $trigger = New-ScheduledTaskTrigger -Once -At (Get-Date) \
                -RepetitionInterval (New-TimeSpan -Minutes $env:OXYWALL_MINUTES); \
            $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries \
                -DontStopIfGoingOnBatteries -StartWhenAvailable; \
            Register-ScheduledTask -TaskName Oxywall -Action $action -Trigger $trigger \
                -Settings $settings -Force | Out-Null";
        run(powershell(script)
            .env("OXYWALL_EXE", exe)
            .env("OXYWALL_MINUTES", minutes.to_string()))
        .map(drop)
    }

    pub fn remove() -> Result<()> {
        let script = "$ErrorActionPreference = 'Stop'; \
            Get-ScheduledTask | Where-Object TaskName -eq Oxywall | \
            Unregister-ScheduledTask -Confirm:$false";
        run(&mut powershell(script)).map(drop)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use crate::wallpaper::run;
    use anyhow::Context;
    use std::path::PathBuf;
    use std::process::Command;

    const LABEL: &str = "io.github.promethyxx.oxywall";

    fn plist() -> Result<PathBuf> {
        let home = dirs::home_dir().context("no home folder")?;
        Ok(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    }

    pub fn install(exe: &str, minutes: u64) -> Result<()> {
        let path = plist()?;
        remove()?;
        let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
        let content = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{LABEL}</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>--rotate</string></array>
<key>StartInterval</key><integer>{}</integer>
<key>RunAtLoad</key><true/>
</dict></plist>
"#,
            minutes * 60
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, content)?;
        run(Command::new("launchctl").arg("load").arg(&path)).map(drop)
    }

    pub fn remove() -> Result<()> {
        let path = plist()?;
        if path.exists() {
            run(Command::new("launchctl").arg("unload").arg(&path))?;
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;
    use crate::wallpaper::run;
    use anyhow::Context;
    use std::path::PathBuf;
    use std::process::Command;

    const TIMER: &str = "oxywall-rotate.timer";

    fn units() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("no configuration folder")?
            .join("systemd/user"))
    }

    fn systemctl(args: &[&str]) -> Result<()> {
        run(Command::new("systemctl").arg("--user").args(args)).map(drop)
    }

    pub fn install(exe: &str, minutes: u64) -> Result<()> {
        let dir = units()?;
        std::fs::create_dir_all(&dir)?;
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let exe = exe
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%");
        std::fs::write(
            dir.join("oxywall-rotate.service"),
            format!(
                "[Unit]\nDescription=Oxywall wallpaper rotation\n\n[Service]\nType=oneshot\n\
                 Environment=\"XDG_CURRENT_DESKTOP={desktop}\"\nExecStart=\"{exe}\" --rotate\n"
            ),
        )?;
        std::fs::write(
            dir.join(TIMER),
            format!(
                "[Unit]\nDescription=Oxywall wallpaper rotation\n\n[Timer]\nOnActiveSec=5\n\
                 OnUnitActiveSec={minutes}min\nAccuracySec=1s\n\n[Install]\nWantedBy=timers.target\n"
            ),
        )?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", TIMER])?;
        systemctl(&["restart", TIMER])
    }

    pub fn remove() -> Result<()> {
        if units()?.join(TIMER).exists() {
            systemctl(&["disable", "--now", TIMER])?;
            std::fs::remove_file(units()?.join(TIMER))?;
            std::fs::remove_file(units()?.join("oxywall-rotate.service"))?;
        }
        Ok(())
    }
}

/// Creates, updates or removes the scheduled task to match the settings.
pub fn apply(rotation: &Rotation) -> Result<()> {
    if !rotation.enabled {
        return platform::remove();
    }
    let exe = std::env::current_exe()?;
    platform::install(&exe.to_string_lossy(), cadence_minutes(rotation))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Unit;

    #[test]
    fn the_cadence_divides_the_interval() {
        let cadence = |every, unit| {
            cadence_minutes(&Rotation {
                every,
                unit,
                ..Rotation::default()
            })
        };
        assert_eq!(cadence(1, Unit::Minutes), 1);
        assert_eq!(cadence(10, Unit::Minutes), 5);
        assert_eq!(cadence(7, Unit::Minutes), 1);
        assert_eq!(cadence(2, Unit::Hours), 15);
        assert_eq!(cadence(7, Unit::Days), 15);
    }
}
