#![recursion_limit = "512"]
mod install;
mod palette;
mod profiles;
mod setup;

use anyhow::{Context, Result, bail, ensure};
use palette::Theme;
use serde_json::Value;
use std::env;
use std::fs::{self, File, Permissions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "omarchy-sync";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "Sync Ardia with the current Omarchy palette.

  ardia-omarchy install              Install the user hook and enable sync
  ardia-omarchy doctor               Check the local setup
  ardia-omarchy sync                 Apply colors if the theme is active
  ardia-omarchy preview [FILE]       Print theme JSON without changing anything
  ardia-omarchy enable               Select the generated theme
  ardia-omarchy disable              Restore stock colors and pause sync
  ardia-omarchy uninstall            Remove the integration
  ardia-omarchy --version            Print the installed version";

fn output(cmd: &mut Command) -> Result<String> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let result = cmd
        .output()
        .with_context(|| format!("Cannot run {program}"))?;
    ensure!(
        result.status.success(),
        "{program} failed ({})\n{}{}",
        result.status,
        String::from_utf8_lossy(&result.stderr).trim(),
        String::from_utf8_lossy(&result.stdout).trim()
    );
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}

fn read_json(path: &Path) -> Result<Value> {
    serde_json::from_slice(
        &fs::read(path).with_context(|| format!("Cannot read {}", path.display()))?,
    )
    .with_context(|| format!("Invalid JSON in {}", path.display()))
}

fn json_bytes(value: &Value) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn atomic(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    validate: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    ensure!(
        !path.is_symlink(),
        "Refusing to overwrite link {}",
        path.display()
    );
    let dir = path.parent().context("Missing parent directory")?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".ardia-")
        .suffix(".json")
        .tempfile_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file()
        .set_permissions(Permissions::from_mode(mode))?;
    validate(temp.path())?;
    temp.persist(path)?;
    Ok(())
}

fn render(file: Option<&str>) -> Result<Theme> {
    let mut command = Command::new("omarchy");
    command.args(["theme", "color"]);
    if let Some(path) = file {
        command.args(["--file", path]);
    }
    palette::generate(&output(command.arg("--all"))?)
}

struct App {
    home: PathBuf,
    cli: PathBuf,
    state: PathBuf,
    config: PathBuf,
    data: PathBuf,
    control_timeout: &'static str,
}

impl App {
    fn new(home: PathBuf) -> Result<Self> {
        let cli = env::var_os("ARDIA_CLI_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share/ardia/cli"))
            .join("current/bin/ardia");
        ensure!(
            cli.is_file(),
            "Missing Ardia CLI. Use the quick installer or install the CLI from Ardia."
        );
        let config = PathBuf::from(output(Command::new(&cli).args(["config", "path"]))?);
        ensure!(
            config.is_absolute(),
            "Ardia returned an invalid config path"
        );
        let data = env::var_os("ARDIA_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share/ardia-gpui"));
        let state = home.join(".local/state/ardia-omarchy");
        Ok(Self {
            home,
            cli,
            state,
            config,
            data,
            control_timeout: "4",
        })
    }

    fn cli(&self, args: &[&str]) -> Result<String> {
        output(Command::new(&self.cli).args(args))
    }

    fn settings(&self) -> PathBuf {
        self.config.join("config.json")
    }
    fn theme_path(&self) -> PathBuf {
        self.config.join("themes/omarchy-sync.json")
    }
    fn active(&self) -> Result<Value> {
        let cfg = read_json(&self.settings())?;
        ensure!(cfg.is_object(), "Expected an Ardia configuration object");
        Ok(cfg["theme"].clone())
    }

    // GPUI 0.2.51 watches the parent of the CLI config directory.
    // Named data directories already use a single location.
    fn links(&self) -> Vec<(PathBuf, PathBuf)> {
        if env::var_os("ARDIA_DATA_DIR").is_some() || !self.config.ends_with("ardia/config") {
            return vec![];
        }
        let root = self.config.parent().unwrap();
        vec![
            (
                root.join("themes/omarchy-sync.json"),
                "../config/themes/omarchy-sync.json".into(),
            ),
            (root.join("config.json"), "config/config.json".into()),
        ]
    }

    fn check_enable(&self) -> Result<()> {
        let active = self.active()?;
        ensure!(
            active.is_null() || active == NAME,
            "Another Ardia theme is active. Select 'ardia theme use none' first."
        );
        ensure!(
            !self.settings().is_symlink(),
            "Refusing to edit a symlinked config.json"
        );
        ensure!(
            !self.theme_path().is_symlink()
                && (!self.theme_path().exists() || self.state.join("config.before.json").is_file()),
            "Existing omarchy-sync.json is not managed by this installation"
        );
        for (path, target) in self.links() {
            if path.read_link().ok() == Some(target) {
                continue;
            }
            ensure!(
                !path.try_exists()? && !path.is_symlink() && !path.parent().unwrap().is_symlink(),
                "Cannot create compatibility link at {} without replacing user files",
                path.display()
            );
        }
        Ok(())
    }

    fn write_theme(&self, theme: &Theme) -> Result<()> {
        let path = self.theme_path();
        let data = json_bytes(&theme.file)?;
        if fs::read(&path).ok().as_deref() != Some(&data) {
            atomic(&path, &data, 0o600, |file| {
                output(Command::new(&self.cli).args(["theme", "check"]).arg(file))?;
                Ok(())
            })?;
        }
        Ok(())
    }

    fn prepare_theme(&self) -> Result<Theme> {
        self.check_enable()?;
        let theme = render(None)?;
        let backup = self.state.join("config.before.json");
        if !backup.try_exists()? {
            atomic(&backup, &fs::read(self.settings())?, 0o600, |_| Ok(()))?;
        }
        self.write_theme(&theme)?;
        Ok(theme)
    }

    fn apply(&self, enable: bool) -> Result<()> {
        if !enable && self.active()? != NAME {
            self.update_profiles(None)?;
            println!("Sync paused. Run ardia-omarchy enable to resume.");
            return Ok(());
        }
        let theme = self.prepare_theme()?;
        if enable {
            for (path, target) in self.links() {
                if !path.is_symlink() {
                    fs::create_dir_all(path.parent().unwrap())?;
                    symlink(target, path)?;
                }
            }
            if self.active()? != NAME {
                self.cli(&["theme", "use", NAME])?;
            }
        }
        println!("Ardia · {}", theme.summary);
        self.update_profiles(Some(&theme.profile))?;
        Ok(())
    }

    fn disable(&self) -> Result<()> {
        if self.active()? == NAME {
            self.cli(&["theme", "use", "none"])?;
        }
        self.update_profiles(None)?;
        if self.active()?.is_null() && self.state.join("config.before.json").exists() {
            for (path, target) in self.links().into_iter().rev() {
                if path.read_link().ok() == Some(target) {
                    fs::remove_file(path)?;
                }
            }
        }
        println!("Theme sync disabled.");
        Ok(())
    }
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let action = args.next().unwrap_or_else(|| "sync".into());
    let file = args.next();
    ensure!(
        args.next().is_none() && (action == "preview" || file.is_none()),
        "{HELP}"
    );
    match action.as_str() {
        "--help" | "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        "--version" | "-V" => {
            println!("ardia-omarchy {VERSION}");
            return Ok(());
        }
        "preview" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&render(file.as_deref())?.file)?
            );
            return Ok(());
        }
        "startup" => std::thread::sleep(std::time::Duration::from_secs(1)),
        "sync" | "doctor" | "install" | "enable" | "disable" | "uninstall" => (),
        _ => bail!("{HELP}"),
    }
    let home = PathBuf::from(env::var_os("HOME").context("Missing HOME")?);
    ensure!(home.is_absolute(), "Expected an absolute HOME path");
    if action == "install" {
        setup::prepare(&home)?;
    }
    let mut app = App::new(home)?;
    if matches!(action.as_str(), "install" | "enable" | "startup") {
        // The first browser-control request may open Ardia's 60-second consent dialog.
        app.control_timeout = "65";
    }
    if action == "doctor" {
        return app.doctor();
    }
    fs::create_dir_all(&app.state)?;
    fs::set_permissions(&app.state, Permissions::from_mode(0o700))?;
    let lock = File::options()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(app.state.join("sync.lock"))?;
    lock.lock()?;
    match action.as_str() {
        "install" => app.install(),
        "uninstall" => app.uninstall(),
        "disable" => app.disable(),
        _ => app.apply(action == "enable"),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ardia-omarchy: {e:#}");
        std::process::exit(1);
    }
}
