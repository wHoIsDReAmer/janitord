use std::{env, path::PathBuf, process::Command};

use anyhow::{Context, Result, bail};

#[cfg(target_os = "linux")]
use linux as service;
#[cfg(target_os = "macos")]
use macos as service;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use unsupported as service;

pub fn install(args: &[String]) -> Result<()> {
    let program = env::current_exe()?.canonicalize()?;
    let program = program
        .to_str()
        .context("janitord executable path is not valid UTF-8")?;

    let mut command = vec![program.to_owned()];
    command.extend_from_slice(args);
    service::install(&command)
}

pub fn uninstall() -> Result<()> {
    service::uninstall()
}

fn home() -> Result<PathBuf> {
    env::home_dir().context("cannot determine the home directory")
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("failed to run {program}"))?;

    if !output.status.success() {
        bail!(
            "`{program} {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{fs, path::PathBuf, process::Command};

    use anyhow::{Context, Result};

    use super::{home, run};

    const LABEL: &str = "dev.janitord";

    pub fn install(command: &[String]) -> Result<()> {
        let plist = plist_path()?;
        let log = home()?.join("Library/Logs/janitord.log");
        let log_str = log.to_str().context("log path is not valid UTF-8")?;

        fs::create_dir_all(plist.parent().context("invalid plist path")?)?;
        fs::create_dir_all(log.parent().context("invalid log path")?)?;
        fs::write(&plist, render(command, log_str))?;

        if is_loaded() {
            run("launchctl", &["bootout", &target()])?;
        }
        let plist_str = plist.to_str().context("plist path is not valid UTF-8")?;
        run("launchctl", &["bootstrap", &domain(), plist_str])?;

        println!("installed {}", plist.display());
        println!("logs: {}", log.display());
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        if is_loaded() {
            run("launchctl", &["bootout", &target()])?;
        }

        let plist = plist_path()?;
        if !plist.exists() {
            println!("not installed");
            return Ok(());
        }
        fs::remove_file(&plist)?;
        println!("removed {}", plist.display());
        Ok(())
    }

    fn plist_path() -> Result<PathBuf> {
        Ok(
            home()?
                .join("Library/LaunchAgents")
                .join(format!("{LABEL}.plist")),
        )
    }

    fn domain() -> String {
        format!("gui/{}", unsafe { libc::getuid() })
    }

    fn target() -> String {
        format!("{}/{LABEL}", domain())
    }

    fn is_loaded() -> bool {
        Command::new("launchctl")
            .args(["print", &target()])
            .output()
            .is_ok_and(|output| output.status.success())
    }

    pub(super) fn render(command: &[String], log: &str) -> String {
        let args: String = command
            .iter()
            .map(|arg| format!("        <string>{}</string>\n", escape(arg)))
            .collect();
        let log = escape(log);

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
{args}    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>ProcessType</key>
    <string>Background</string>
    <key>LowPriorityIO</key>
    <true/>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#
        )
    }

    fn escape(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&apos;"),
                c => out.push(c),
            }
        }
        out
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux {
    use std::{env, fs, path::PathBuf};

    use anyhow::{Context, Result};

    use super::{home, run};

    const UNIT: &str = "janitord.service";

    pub fn install(command: &[String]) -> Result<()> {
        let unit = unit_path()?;
        fs::create_dir_all(unit.parent().context("invalid unit path")?)?;
        fs::write(&unit, render(command))?;

        run("systemctl", &["--user", "daemon-reload"])?;
        run("systemctl", &["--user", "enable", UNIT])?;
        run("systemctl", &["--user", "restart", UNIT])?;

        println!("installed {}", unit.display());
        println!("logs: journalctl --user -u janitord");
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        let unit = unit_path()?;
        if !unit.exists() {
            println!("not installed");
            return Ok(());
        }

        run("systemctl", &["--user", "disable", "--now", UNIT])?;
        fs::remove_file(&unit)?;
        run("systemctl", &["--user", "daemon-reload"])?;

        println!("removed {}", unit.display());
        Ok(())
    }

    fn unit_path() -> Result<PathBuf> {
        let config = match env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => home()?.join(".config"),
        };
        Ok(config.join("systemd/user").join(UNIT))
    }

    pub(super) fn render(command: &[String]) -> String {
        let exec: Vec<String> = command.iter().map(|arg| quote(arg)).collect();

        format!(
            "[Unit]
Description=janitord build artifact cleaner

[Service]
ExecStart={}
Restart=on-failure
Nice=19
IOSchedulingClass=idle

[Install]
WantedBy=default.target
",
            exec.join(" ")
        )
    }

    fn quote(arg: &str) -> String {
        let mut out = String::with_capacity(arg.len() + 2);
        out.push('"');
        for c in arg.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '%' => out.push_str("%%"),
                '$' => out.push_str("$$"),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported {
    use anyhow::{Result, bail};

    pub fn install(_command: &[String]) -> Result<()> {
        bail!("installing the daemon is only supported on macOS and Linux")
    }

    pub fn uninstall() -> Result<()> {
        bail!("installing the daemon is only supported on macOS and Linux")
    }
}

#[cfg(test)]
mod tests {
    fn command() -> Vec<String> {
        [
            "/opt/jan itor/janitord",
            "daemon",
            "/src/a&b \"q\" 100%",
            "$HOME",
        ]
        .map(String::from)
        .to_vec()
    }

    #[test]
    fn systemd_exec_start_is_quoted() {
        let unit = super::linux::render(&command());
        assert!(unit.contains(
            r#"ExecStart="/opt/jan itor/janitord" "daemon" "/src/a&b \"q\" 100%%" "$$HOME""#,
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn plist_arguments_are_escaped() {
        let plist = super::macos::render(&command(), "/tmp/log");
        assert!(plist.contains("<string>/src/a&amp;b &quot;q&quot; 100%</string>"));
        assert!(plist.contains("<string>$HOME</string>"));
    }
}
