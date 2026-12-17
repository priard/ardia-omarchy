use super::*;

const HOOK: &[u8] = include_bytes!("../ardia-sync");
const PATH_UNIT: &[u8] = include_bytes!("../ardia-omarchy.path");
const SERVICE: &[u8] = include_bytes!("../ardia-omarchy.service");
// Exact digest of the local pre-release script. Other executables are left alone.
const PROTOTYPE: &str = "4db924d1efa1dc416799a3390e410cce0506fbc3b5c9d8338201d378ba7f8651";

fn digest(file: &Path) -> Result<String> {
    let line = output(Command::new("sha256sum").arg(file))?;
    Ok(line
        .split_whitespace()
        .next()
        .context("Missing SHA-256")?
        .to_owned())
}

fn systemctl(args: &[&str]) -> Result<String> {
    output(Command::new("systemctl").arg("--user").args(args))
}

impl App {
    fn binary(&self) -> PathBuf {
        self.home.join(".local/bin/ardia-omarchy")
    }

    fn files(&self) -> [(PathBuf, &'static [u8]); 3] {
        let config = self.home.join(".config");
        [
            (config.join("omarchy/hooks/theme-set.d/ardia-sync"), HOOK),
            (config.join("systemd/user/ardia-omarchy.path"), PATH_UNIT),
            (config.join("systemd/user/ardia-omarchy.service"), SERVICE),
        ]
    }

    fn normal_paths(&self) -> Result<()> {
        ensure!(
            self.config == self.home.join(".config/ardia/config")
                && self.data == self.home.join(".local/share/ardia-gpui")
                && self.cli == self.home.join(".local/share/ardia/cli/current/bin/ardia"),
            "Installation requires the default Linux Ardia paths"
        );
        ensure!(
            Path::new("/usr/lib/ardia/ardia").is_file(),
            "Ardia is missing. Run the quick installer."
        );
        ensure!(
            output(Command::new("id").arg("-u"))? != "0",
            "Run as your desktop user"
        );
        systemctl(&["show", "--property=Version"])?;
        Ok(())
    }

    pub fn doctor(&self) -> Result<()> {
        println!("ardia-omarchy {VERSION}");
        self.normal_paths()?;
        println!(
            "Ardia {} · {}",
            fs::read_to_string("/usr/lib/ardia/VERSION")?.trim(),
            self.cli(&["--version"])?
        );
        println!(
            "Omarchy {} · {}",
            output(Command::new("omarchy").arg("version"))?,
            render(None)?.summary
        );
        println!("{}", self.cli(&["config", "check"])?);
        for (path, bytes) in self.files() {
            ensure!(
                fs::read(&path).ok().as_deref() == Some(bytes),
                "Missing or changed {}",
                path.display()
            );
        }
        for action in ["is-enabled", "is-active"] {
            systemctl(&[action, "ardia-omarchy.path"])?;
        }
        if self.active()? == NAME {
            for (file, target) in self.links() {
                ensure!(
                    file.read_link().ok() == Some(target) && file.exists(),
                    "Missing link {}",
                    file.display()
                );
            }
            ensure!(
                read_json(&self.theme_path())? == render(None)?.file,
                "Palette is stale. Run ardia-omarchy sync."
            );
            println!("Hook installed · startup watcher active · theme current");
        } else {
            println!("Hook installed · startup watcher active · sync paused");
        }
        println!(
            "Ardia control socket {}",
            if self.connected() {
                "present"
            } else {
                "offline"
            }
        );
        Ok(())
    }

    pub fn install(&self) -> Result<()> {
        self.normal_paths()?;
        let source = env::current_exe()?;
        let bin = self.binary();
        let marker = self.state.join("installed.sha256");
        let sum = digest(&source)?;
        let mut migrate = false;
        if bin.try_exists()? {
            let old = digest(&bin)?;
            migrate = old == PROTOTYPE;
            ensure!(
                old == sum || migrate || fs::read_to_string(&marker).ok() == Some(old),
                "Refusing to overwrite {}",
                bin.display()
            );
        }
        ensure!(!bin.is_symlink(), "Unexpected binary symlink");
        for (path, bytes) in self.files() {
            ensure!(
                !path.is_symlink() && (!path.try_exists()? || fs::read(&path)? == bytes),
                "Existing file has local changes: {}",
                path.display()
            );
        }
        if !self.settings().try_exists()? {
            self.cli(&["config", "init"])?;
        }
        self.cli(&["config", "check"])?;
        self.prepare_theme()?;
        if migrate {
            let backup = self.state.join("pre-release.backup");
            if !backup.exists() {
                atomic(&backup, &fs::read(&bin)?, 0o600, |_| Ok(()))?;
            }
        }
        atomic(&bin, &fs::read(source)?, 0o755, |_| Ok(()))?;
        atomic(&marker, sum.as_bytes(), 0o600, |_| Ok(()))?;
        let [(hook, _), (path, _), (service, _)] = self.files();
        atomic(&path, PATH_UNIT, 0o644, |_| Ok(()))?;
        atomic(&service, SERVICE, 0o644, |_| Ok(()))?;
        let tmp = tempfile::tempdir()?;
        let script = tmp.path().join("ardia-sync");
        fs::write(&script, HOOK)?;
        output(
            Command::new("omarchy")
                .args(["hook", "install", "theme-set"])
                .arg(script),
        )?;
        ensure!(fs::read(hook)? == HOOK, "Hook installation failed");
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "--now", "ardia-omarchy.path"])?;
        self.apply(true)?;
        self.doctor()
    }

    pub fn uninstall(&self) -> Result<()> {
        let marker = self.state.join("installed.sha256");
        ensure!(
            marker.is_file() && fs::read_to_string(&marker)? == digest(&self.binary())?,
            "Cannot verify the installed binary"
        );
        for (path, data) in self.files() {
            ensure!(
                !path.is_symlink() && (!path.try_exists()? || fs::read(&path)? == data),
                "Preserving modified file {}",
                path.display()
            );
        }
        self.disable()?;
        let records = self.state.join("profiles.json");
        ensure!(
            !records.exists() || read_json(&records)? == serde_json::json!({}),
            "Start Ardia to restore profile backgrounds, then rerun uninstall"
        );
        systemctl(&["disable", "--now", "ardia-omarchy.path"])?;
        for (path, _) in self.files() {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        systemctl(&["daemon-reload"])?;
        if self.theme_path().is_file() && self.active()? != NAME {
            let backup = self.state.join("last-theme.json");
            atomic(&backup, &fs::read(self.theme_path())?, 0o600, |_| Ok(()))?;
            fs::remove_file(self.theme_path())?;
        }
        fs::remove_file(self.binary())?;
        fs::remove_file(marker)?;
        println!(
            "Removed integration. Backups retained in {}",
            self.state.display()
        );
        Ok(())
    }
}
