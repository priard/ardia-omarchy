use std::env;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

const SYSTEM: &str = "/usr/bin/ardia";
const VERSION: &str = "0.2.51";

fn stop(message: &str) -> ! {
    eprintln!("{message}");
    let _ = Command::new("notify-send")
        .args(["Ardia Omarchy Preview", message])
        .status();
    process::exit(1)
}

fn running_browser(home: &Path) -> Option<PathBuf> {
    let data = env::var_os("ARDIA_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"))
                .join("ardia-gpui")
        });
    let pid = fs::read_to_string(data.join("ardia.lock"))
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()?;
    fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .filter(|exe| exe.file_name().is_some_and(|name| name == "ardia"))
}

fn select_browser(
    regular: bool,
    version: &str,
    installed: bool,
    other_session: bool,
) -> Result<bool, &'static str> {
    let reason = if version.trim() != VERSION {
        "This preview requires Ardia 0.2.51. Open the regular Ardia application."
    } else if !installed {
        "The Ardia Omarchy Preview runtime is incomplete."
    } else if other_session {
        "Quit Ardia completely, then open Ardia Omarchy Preview again."
    } else {
        return Ok(true);
    };
    if regular { Ok(false) } else { Err(reason) }
}

fn launch(path: &Path) -> std::io::Error {
    Command::new(path).args(env::args_os().skip(1)).exec()
}

fn main() {
    // The opt-in desktop entry invokes the same executable through a named symlink.
    let regular = env::args_os().next().is_some_and(|arg| {
        Path::new(&arg)
            .file_name()
            .is_some_and(|name| name == "ardia-omarchy-browser")
    });
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_else(|| stop("HOME is missing.")));
    let runtime = home.join(".local/lib/ardia-omarchy-preview").join(VERSION);
    let version = fs::read_to_string("/usr/lib/ardia/VERSION").unwrap_or_default();
    let installed = ["ardia", "ardia-launch", "libardia_app.so"]
        .iter()
        .all(|file| runtime.join(file).is_file());
    let other_session = running_browser(&home)
        .is_some_and(|exe| runtime.join("ardia").canonicalize().as_ref().ok() != Some(&exe));

    match select_browser(regular, &version, installed, other_session) {
        Ok(true) => {
            let error = launch(&runtime.join("ardia-launch"));
            if !regular {
                stop(&format!("Could not launch the preview. {error}"));
            }
            eprintln!("Could not launch the preview. {error}");
        }
        Ok(false) => {}
        Err(reason) => stop(reason),
    }
    let error = launch(Path::new(SYSTEM));
    stop(&format!("Could not launch Ardia. {error}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_entries_use_a_matching_build_when_available() {
        for regular in [true, false] {
            assert_eq!(select_browser(regular, "0.2.51\n", true, false), Ok(true));
        }
    }

    #[test]
    fn only_the_regular_entry_falls_back_to_stock() {
        for (version, installed, busy) in [
            ("0.2.52", true, false),
            ("", true, false),
            (VERSION, false, false),
            (VERSION, true, true),
        ] {
            assert_eq!(select_browser(true, version, installed, busy), Ok(false));
            assert!(select_browser(false, version, installed, busy).is_err());
        }
    }
}
