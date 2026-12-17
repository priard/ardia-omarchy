use super::*;
use serde_json::{Map, json};
use std::os::unix::fs::FileTypeExt;

fn managed_update(current: &Value, saved: Option<&Value>) -> bool {
    current.get("theme").is_some_and(Value::is_null)
        || saved.is_some_and(|s| s[0] == current["color"] && s[1] == current["theme"])
}

impl App {
    pub fn connected(&self) -> bool {
        self.data
            .join("ArdiaControl.sock")
            .metadata()
            .is_ok_and(|m| m.file_type().is_socket())
    }

    fn call(&self, method: &str, params: Value) -> Result<Value> {
        let result = self.cli(&[
            "call", method, "--timeout", self.control_timeout, "--json", "--params", &params.to_string(),
        ])
            .context("Ardia CLI control is unavailable. Check Ardia's CLI approval, then run ardia-omarchy sync.")?;
        Ok(serde_json::from_str(&result)?)
    }

    pub fn update_profiles(&self, target: Option<&Value>) -> Result<bool> {
        let path = self.state.join("profiles.json");
        let mut saved = if path.exists() {
            read_json(&path)?
        } else {
            json!({})
        };
        let records = saved.as_object_mut().context("Invalid profile state")?;
        if target.is_none() && records.is_empty() {
            return Ok(true);
        }
        if !self.connected() {
            println!("Profile changes are pending until Ardia starts.");
            return Ok(false);
        }
        let profiles = self.call("profiles.list", json!({}))?;
        let wanted = target.unwrap_or(&Value::Null);
        let mut pending = Vec::new();
        for profile in profiles.as_array().context("Expected a list of profiles")? {
            let id = profile["id"].as_str().context("Missing profile id")?;
            ensure!(
                profile["color"].is_string() && profile.get("theme").is_some(),
                "Unexpected profile format"
            );
            if !managed_update(profile, records.get(id)) {
                records.remove(id);
                continue;
            }
            if profile["theme"] != *wanted {
                pending.push(id);
            }
        }
        // Save after each accepted change so an interrupted run can be undone.
        for id in pending {
            let updated = self.call("profiles.setLook", json!({"profile":id,"theme":wanted}))?;
            ensure!(
                updated["id"] == id && updated.get("theme").is_some(),
                "Unexpected profile response"
            );
            if target.is_some() {
                records.insert(id.to_owned(), json!([updated["color"], updated["theme"]]));
            } else {
                records.remove(id);
            }
            save(&path, records)?;
        }
        if target.is_none() {
            records.clear();
        }
        save(&path, records)?;
        Ok(true)
    }
}

fn save(path: &Path, records: &Map<String, Value>) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(records)?;
    if fs::read(path).ok().as_deref() != Some(&bytes) {
        atomic(path, &bytes, 0o600, |_| Ok(()))?;
    }
    Ok(())
}

#[test]
fn respects_custom_backgrounds() {
    let initial = json!({"color":"blue","theme":null});
    let custom = json!({"color":"blue","theme":{"grain":0.1}});
    let saved = json!(["blue",{"grain":0.1}]);
    assert!(managed_update(&initial, None));
    assert!(!managed_update(&custom, None));
    assert!(managed_update(&custom, Some(&saved)));
    assert!(!managed_update(
        &custom,
        Some(&json!(["blue",{"grain":0.2}]))
    ));
    assert!(!managed_update(
        &custom,
        Some(&json!(["red",{"grain":0.1}]))
    ));
}
