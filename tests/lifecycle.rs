// End-to-end, isolated HOME. Use Omarchy and Ardia's real CLIs, and keep the
// test out of the desktop's service manager and browser profile.
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

#[test]
#[ignore = "requires Omarchy and the official Ardia package with its CLI"]
fn isolated_install_sync_disable_and_uninstall() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let cli = Path::new(&std::env::var_os("HOME").unwrap()).join(".local/share/ardia/cli");
    let cli_parent = home.join(".local/share/ardia");
    let current = home.join(".local/state/omarchy/current");
    let bin = home.join(".local/bin");
    for dir in [&cli_parent, &current, &bin] {
        fs::create_dir_all(dir).unwrap();
    }
    symlink(cli, cli_parent.join("cli")).unwrap();
    symlink(
        "/usr/share/omarchy/themes/tokyo-night",
        current.join("theme"),
    )
    .unwrap();
    let ctl = bin.join("systemctl");
    fs::write(&ctl, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&ctl, fs::Permissions::from_mode(0o755)).unwrap();
    let run = |action: &str, expect: bool| {
        let out = Command::new(env!("CARGO_BIN_EXE_ardia-omarchy"))
            .arg(action)
            .env_clear()
            .env("HOME", home)
            .env(
                "PATH",
                format!("{}:/usr/share/omarchy/bin:/usr/bin", bin.display()),
            )
            .env("OMARCHY_PATH", "/usr/share/omarchy")
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            expect,
            "{action}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let root = home.join(".config/ardia");
    let config = root.join("config/config.json");
    let link = root.join("themes/omarchy-sync.json");
    let hook = home.join(".config/omarchy/hooks/theme-set.d/ardia-sync");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("config.json"), "{}").unwrap();
    run("install", false);
    assert_eq!(fs::read_to_string(root.join("config.json")).unwrap(), "{}");
    assert!(!hook.exists());
    fs::remove_file(root.join("config.json")).unwrap();
    run("install", true);
    run("install", true);
    run("doctor", true);
    assert!(hook.is_file() && link.is_symlink() && root.join("config.json").is_symlink());
    let dark = fs::read_to_string(&link).unwrap();
    fs::remove_file(current.join("theme")).unwrap();
    run("sync", false);
    assert_eq!(fs::read_to_string(&link).unwrap(), dark);
    symlink(
        "/usr/share/omarchy/themes/catppuccin-latte",
        current.join("theme"),
    )
    .unwrap();
    run("sync", true);
    assert_ne!(fs::read_to_string(&link).unwrap(), dark);
    run("disable", true);
    assert!(!link.is_symlink());
    run("sync", true);
    assert!(
        fs::read_to_string(&config)
            .unwrap()
            .contains("\"theme\": null")
    );
    run("enable", true);
    run("uninstall", true);
    assert!(!hook.exists() && !link.is_symlink() && !bin.join("ardia-omarchy").exists());
    assert!(config.is_file());
}
