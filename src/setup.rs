// Download only when the browser is missing. The Arch package includes the CLI.
use super::*;
use std::io::{BufRead, BufReader};

const PACKAGE: &str = "ardia-bin-0.2.51-1-x86_64.pkg.tar.zst";
const SHA256: &str = "2fa97d5adaacb1837438751717dc117b431e883d52f328c64d8a2c9bdb0031f9";

fn confirm(question: &str) -> Result<()> {
    let tty = File::open("/dev/tty")
        .context("Run the installer from an interactive terminal to confirm dependencies")?;
    eprint!("{question} [y/N] ");
    let mut line = String::new();
    BufReader::new(tty).read_line(&mut line)?;
    ensure!(
        matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
        "Installation cancelled"
    );
    Ok(())
}

fn execute(cmd: &mut Command) -> Result<()> {
    let status = cmd.status()?;
    ensure!(
        status.success(),
        "{:?} exited with {status}",
        cmd.get_program()
    );
    Ok(())
}

fn install_browser() -> Result<()> {
    ensure!(
        std::env::consts::ARCH == "x86_64",
        "Automatic Ardia installation is available for x86_64 only"
    );
    ensure!(
        !Path::new("/usr/bin/ardia").exists() && !Path::new("/usr/lib/ardia").exists(),
        "Ardia appears partially installed. Repair the existing installation first."
    );
    confirm(
        "Download the official Ardia 0.2.51 Arch package (254 MB) and install it with sudo pacman -U?",
    )?;
    let tmp = tempfile::tempdir()?;
    let pkg = tmp.path().join(PACKAGE);
    execute(
        Command::new("curl")
            .args([
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--retry",
                "2",
                "-o",
            ])
            .arg(&pkg)
            .arg(format!(
                "https://github.com/ardia-browser/ardia/releases/download/v0.2.51/{PACKAGE}"
            )),
    )?;
    let checksum = output(Command::new("sha256sum").arg(&pkg))?;
    ensure!(
        checksum.split_whitespace().next() == Some(SHA256),
        "Ardia package checksum mismatch"
    );
    execute(
        Command::new("sudo")
            .args(["pacman", "-U", "--needed"])
            .arg(pkg)
            .stdin(File::open("/dev/tty")?),
    )
}

fn install_cli() -> Result<()> {
    let bundled = Path::new("/usr/lib/ardia/cli");
    let version = fs::read_to_string("/usr/lib/ardia/VERSION")?;
    let version = version.trim();
    ensure!(
        !version.is_empty()
            && version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)),
        "Invalid Ardia version"
    );
    let archive = bundled.join(format!("ardia-cli-{version}-linux-x64.tar.gz"));
    let sha = fs::read_to_string(bundled.join("ardia-cli.sha256"))?;
    ensure!(
        archive.is_file(),
        "No bundled CLI. Install the CLI from Ardia Settings."
    );
    confirm(
        "Run Ardia's bundled CLI installer? It may add its bin directory to PATH and refresh editor skills.",
    )?;
    execute(
        Command::new(bundled.join("ardia-cli-install.sh"))
            .env("ARDIA_CLI_URL", format!("file://{}", archive.display()))
            .args([
                "--version",
                version,
                "--sha256",
                sha.split_whitespace()
                    .next()
                    .context("Missing CLI checksum")?,
            ]),
    )
}

pub fn prepare(home: &Path) -> Result<()> {
    ensure!(
        output(Command::new("id").arg("-u"))? != "0",
        "Run as your desktop user, without sudo"
    );
    ensure!(
        env::var_os("ARDIA_DATA_DIR").is_none()
            && env::var_os("ARDIA_CLI_HOME").is_none()
            && env::var_os("ARDIA_CONFIG_HOME").is_none(),
        "Unset custom Ardia paths before installation"
    );
    for (name, default) in [
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
    ] {
        if let Some(value) = env::var_os(name) {
            ensure!(
                Path::new(&value) == home.join(default),
                "Only the default {name} is supported"
            );
        }
    }
    output(Command::new("systemctl").args(["--user", "show", "--property=Version"]))?;
    println!(
        "Omarchy {} · {}",
        output(Command::new("omarchy").arg("version"))?,
        render(None)?.summary
    );
    if !Path::new("/usr/lib/ardia/ardia").is_file() {
        install_browser()?;
    }
    ensure!(
        Path::new("/usr/lib/ardia/ardia").is_file(),
        "Ardia is not installed"
    );
    if !home
        .join(".local/share/ardia/cli/current/bin/ardia")
        .is_file()
    {
        install_cli()?;
    }
    Ok(())
}
