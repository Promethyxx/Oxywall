//! Runs `Oxywall --rotate` through the scheduler of the system.

use crate::config::Rotation;
use anyhow::Result;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Trigger {
    Every { minutes: u64 },
    Daily { hour: u32, minute: u32 },
}

fn trigger(rotation: &Rotation) -> Trigger {
    match rotation.time_of_day() {
        Some(at) => Trigger::Daily {
            hour: at / 60,
            minute: at % 60,
        },
        None => Trigger::Every {
            minutes: cadence_minutes(rotation),
        },
    }
}

/// How often the scheduler wakes the app: a divisor of the interval, 15 minutes at most,
/// so that long intervals survive reboots. Intervals in days run at a fixed time instead.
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
    use crate::platform::wallpaper::{powershell, run};

    pub fn install(exe: &str, trigger: Trigger) -> Result<()> {
        let script = "$ErrorActionPreference = 'Stop'; \
            $action = New-ScheduledTaskAction -Execute $env:OXYWALL_EXE -Argument '--rotate'; \
            $trigger = if ($env:OXYWALL_AT) { \
                New-ScheduledTaskTrigger -Daily -At $env:OXYWALL_AT \
            } else { \
                New-ScheduledTaskTrigger -Once -At (Get-Date) \
                    -RepetitionInterval (New-TimeSpan -Minutes $env:OXYWALL_MINUTES) \
            }; \
            $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries \
                -DontStopIfGoingOnBatteries -StartWhenAvailable; \
            Register-ScheduledTask -TaskName Oxywall -Action $action -Trigger $trigger \
                -Settings $settings -Force | Out-Null";
        let (at, minutes) = match trigger {
            Trigger::Every { minutes } => (String::new(), minutes),
            Trigger::Daily { hour, minute } => (format!("{hour:02}:{minute:02}"), 0),
        };
        run(powershell(script)
            .env("OXYWALL_EXE", exe)
            .env("OXYWALL_AT", at)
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
    use crate::platform::wallpaper::run;
    use anyhow::Context;
    use std::path::PathBuf;
    use std::process::Command;

    const LABEL: &str = "io.github.promethyxx.oxywall";

    fn plist() -> Result<PathBuf> {
        let home = dirs::home_dir().context("no home folder")?;
        Ok(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    }

    /// The launchd domain of the logged in user.
    fn domain() -> Result<String> {
        let id = run(Command::new("id").arg("-u"))?;
        Ok(format!("gui/{}", id.trim()))
    }

    pub fn install(exe: &str, trigger: Trigger) -> Result<()> {
        let path = plist()?;
        remove()?;
        let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
        let schedule = match trigger {
            Trigger::Every { minutes } => {
                format!(
                    "<key>StartInterval</key><integer>{}</integer>",
                    minutes * 60
                )
            }
            Trigger::Daily { hour, minute } => format!(
                "<key>StartCalendarInterval</key><dict><key>Hour</key><integer>{hour}</integer>\
                 <key>Minute</key><integer>{minute}</integer></dict>"
            ),
        };
        let content = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{LABEL}</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>--rotate</string></array>
{schedule}
<key>RunAtLoad</key><true/>
</dict></plist>
"#
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, content)?;
        run(Command::new("launchctl")
            .arg("bootstrap")
            .arg(domain()?)
            .arg(&path))
        .map(drop)
    }

    pub fn remove() -> Result<()> {
        let path = plist()?;
        if path.exists() {
            // Fails when the agent is not loaded, which removing its file settles anyway.
            let _ = run(Command::new("launchctl")
                .arg("bootout")
                .arg(format!("{}/{LABEL}", domain()?)));
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;
    use crate::platform::wallpaper::run;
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

    pub fn install(exe: &str, trigger: Trigger) -> Result<()> {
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
        let schedule = match trigger {
            Trigger::Every { minutes } => format!("OnUnitActiveSec={minutes}min"),
            Trigger::Daily { hour, minute } => format!("OnCalendar=*-*-* {hour:02}:{minute:02}:00"),
        };
        std::fs::write(
            dir.join(TIMER),
            format!(
                "[Unit]\nDescription=Oxywall wallpaper rotation\n\n[Timer]\nOnActiveSec=5\n\
                 {schedule}\nAccuracySec=1s\n\n[Install]\nWantedBy=timers.target\n"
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
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    let exe = match std::env::var("LOCALAPPDATA") {
        Ok(local) if is_store_package(&exe) => store_alias(&local),
        _ => exe,
    };
    platform::install(&exe, trigger(rotation))
}

fn is_store_package(exe: &str) -> bool {
    exe.contains("\\WindowsApps\\")
}

/// The folder of a Store package changes with each version, its execution alias does not.
fn store_alias(local_app_data: &str) -> String {
    format!("{local_app_data}\\Microsoft\\WindowsApps\\Oxywall.exe")
}

/// Whether the app runs from a Microsoft Store package.
pub fn packaged() -> bool {
    cfg!(windows)
        && std::env::current_exe().is_ok_and(|exe| is_store_package(&exe.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Unit;

    #[test]
    fn days_change_at_a_fixed_time_midnight_by_default() {
        let mut rotation = Rotation {
            every: 1,
            unit: Unit::Days,
            ..Rotation::default()
        };
        assert_eq!(trigger(&rotation), Trigger::Daily { hour: 0, minute: 0 });
        rotation.at = 7 * 60 + 30;
        assert_eq!(
            trigger(&rotation),
            Trigger::Daily {
                hour: 7,
                minute: 30
            }
        );
        rotation.unit = Unit::Hours;
        assert_eq!(trigger(&rotation), Trigger::Every { minutes: 15 });
    }

    #[test]
    fn a_store_package_is_scheduled_through_its_alias() {
        assert!(is_store_package(
            r"C:\Program Files\WindowsApps\Promethyxx.Oxywall_2.0.0.0_x64__a\Oxywall.exe"
        ));
        assert!(!is_store_package(r"C:\Apps\Oxywall.exe"));
        assert_eq!(
            store_alias(r"C:\Users\a\AppData\Local"),
            r"C:\Users\a\AppData\Local\Microsoft\WindowsApps\Oxywall.exe"
        );
    }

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
