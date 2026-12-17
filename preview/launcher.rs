use std::env;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{self, Command};

fn stop(message: &str) -> ! {
    eprintln!("{message}");
    let _ = Command::new("notify-send")
        .args(["Ardia Omarchy Preview", message])
        .status();
    process::exit(1)
}

fn main() {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_else(|| stop("HOME is missing.")));
    let runtime = home.join(".local/lib/ardia-omarchy-preview/0.2.51");
    if fs::read_to_string("/usr/lib/ardia/VERSION")
        .ok()
        .is_none_or(|version| version.trim() != "0.2.51")
    {
        stop("This preview requires Ardia 0.2.51. Open the regular Ardia application.");
    }
    let data = env::var_os("ARDIA_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"))
                .join("ardia-gpui")
        });
    if let Some(pid) = fs::read_to_string(data.join("ardia.lock"))
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
        && let Ok(exe) = fs::read_link(format!("/proc/{pid}/exe"))
        && exe.file_name().is_some_and(|name| name == "ardia")
        && exe != runtime.join("ardia")
    {
        stop("Quit Ardia completely, then open Ardia Omarchy Preview again.");
    }
    let error = Command::new(runtime.join("ardia-launch"))
        .args(env::args_os().skip(1))
        .exec();
    stop(&format!("Could not launch the preview. {error}"));
}
