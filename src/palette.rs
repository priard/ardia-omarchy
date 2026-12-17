use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Color([u8; 3]);

const BLACK: Color = Color([0; 3]);
const WHITE: Color = Color([255; 3]);

impl Color {
    fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
        Some(Self([r, g, b]))
    }

    fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    fn alpha(self, a: u8) -> String {
        format!("{}{a:02x}", self.hex())
    }

    fn mix(self, other: Self, amount: f64) -> Self {
        Self(std::array::from_fn(|i| {
            let from = f64::from(self.0[i]);
            (from + (f64::from(other.0[i]) - from) * amount).round() as u8
        }))
    }

    fn luminance(self) -> f64 {
        let [r, g, b] = self.0.map(|byte| {
            let x = f64::from(byte) / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(self, other: Self) -> f64 {
        let a = self.luminance() + 0.05;
        let b = other.luminance() + 0.05;
        a.max(b) / a.min(b)
    }

    // Move only as far toward the high-contrast endpoint as necessary.
    fn legible(self, surfaces: &[Self], toward: Self) -> Self {
        (0..=50)
            .map(|i| self.mix(toward, f64::from(i) / 50.0))
            .find(|ink| surfaces.iter().all(|&s| ink.contrast(s) >= 4.5))
            .unwrap_or(toward)
    }

    fn on(self, other: Self) -> Self {
        let toward = if other.contrast(BLACK) > other.contrast(WHITE) {
            BLACK
        } else {
            WHITE
        };
        self.legible(&[other], toward)
    }
}

pub struct Theme {
    pub file: Value,
    pub profile: Value,
    pub summary: String,
}

pub fn generate(raw: &str) -> Result<Theme> {
    let values: HashMap<_, _> = raw.lines().filter_map(|s| s.split_once('\t')).collect();
    let get = |key: &str| values.get(key).and_then(|v| Color::parse(v));
    let mode = *values.get("mode").context("Missing Omarchy mode")?;
    ensure!(matches!(mode, "light" | "dark"), "Invalid Omarchy mode");
    let bg = get("background").context("Missing or invalid background")?;
    let base = get("foreground").context("Missing or invalid foreground")?;
    let accent = get("accent").context("Missing or invalid accent")?;
    let opposite = if mode == "dark" { "light" } else { "dark" };
    // A profile may use the desktop mode while Settings follows a different
    // system appearance. Preserve the accent in both without forcing either.
    let alternate = if opposite == "light" {
        base.mix(WHITE, 0.70)
    } else {
        base.mix(BLACK, 0.65)
    };
    let roles = role_set(&values, mode, bg, base, accent, true)?;
    let fallback = role_set(&values, opposite, alternate, bg, accent, false)?;
    let (a, b) = (accent.hex(), bg.hex());
    let [r, g, blue] = bg.0.map(|v| f64::from(v) / 255.0);
    Ok(Theme {
        summary: format!("{mode} · background {b} · accent {a}"),
        file: json!({"$schema":"../theme.schema.json", (mode): roles, (opposite): fallback}),
        profile: json!({
            "stops":[{"color":{"r":r,"g":g,"b":blue,"a":1},"x":0.5,"y":0.5}],
            "intensity":1,"grain":0,"texture":"grain","translucency":1,"mode":mode
        }),
    })
}

fn role_set(
    values: &HashMap<&str, &str>,
    mode: &str,
    bg: Color,
    base: Color,
    accent: Color,
    primary: bool,
) -> Result<Value> {
    let get = |key: &str| values.get(key).and_then(|v| Color::parse(v));
    let shade = |key: &str| if primary { get(key) } else { None };
    let (ink, floor, canvas, rail) = if mode == "dark" {
        (WHITE, BLACK, Color([30; 3]), Color([40; 3]))
    } else {
        (BLACK, WHITE, Color([242; 3]), Color([235; 3]))
    };
    ensure!(
        ink.contrast(bg) >= 4.5,
        "Omarchy mode and background disagree"
    );
    let panel = match shade("lighter_background") {
        Some(shade) => bg.mix(shade, 0.35),
        None => bg.mix(base, 0.06),
    }
    .legible(&[ink], floor);
    let mut selected = shade("selection").unwrap_or(bg.mix(accent, 0.22));
    if selected.contrast(base) < 4.5 {
        selected = bg.mix(selected, 0.22);
    }
    selected = selected.legible(&[ink], floor);
    // 0.2.51 still uses fixed Settings window and rail fills. Include them
    // when choosing shared text colors, as well as our opaque group fill.
    let surfaces = [bg, panel, selected, canvas, rail];
    let fg = base.legible(&surfaces, ink);
    let secondary = shade("dark_foreground")
        .unwrap_or(bg.mix(fg, 0.70))
        .legible(&surfaces, ink);
    let on = if bg.contrast(accent) >= fg.contrast(accent) {
        bg
    } else {
        fg
    }
    .on(accent);
    let mut border = values
        .get("hyprland_active_border")
        .into_iter()
        .flat_map(|s| s.split_ascii_whitespace())
        .filter_map(|v| {
            let hex = v
                .strip_prefix("rgba(")
                .or_else(|| v.strip_prefix("rgb("))?
                .strip_suffix(')')?;
            if !matches!(hex.len(), 6 | 8) {
                return None;
            }
            Color::parse(&format!("#{}", hex.get(..6)?))
        });
    let top = border.next().unwrap_or(accent);
    let bottom = border.next().unwrap_or(top);
    let (p, b, text, dim, a, highlight) = (
        panel.hex(),
        bg.hex(),
        fg.hex(),
        secondary.hex(),
        accent.hex(),
        selected.hex(),
    );
    let roles = json!({
        "card": b, "cardEdge": fg.alpha(34), "divider": fg.alpha(42),
        "textPrimary": text, "textTab": text, "textSecondary": dim, "textTertiary": dim,
        "icon": fg.alpha(225), "iconDisabled": fg.alpha(96), "mark": a,
        "tabHover": fg.alpha(24), "tabPressed": accent.alpha(50),
        "tabSelected": highlight, "tabSelectedText": text,
        "tabSelectedBorder": [top.alpha(190), bottom.alpha(190)],
        "tabSelectedShadow": accent.alpha(38), "tabSelectedShadowRadius": 7,
        "pinnedResting": fg.alpha(16), "pinnedRestingStroke": fg.alpha(36),
        "pinnedSelectedFill": highlight, "pinnedSelectedRim": b,
        "pinnedSelectedOutline": a, "toolbarHover": fg.alpha(24),
        "toolbarPressed": accent.alpha(48), "urlPill": fg.alpha(18),
        "panel": p, "panelBorder": fg.alpha(51), "scrim": "#00000059",
        "rowSelected": highlight, "rowHover": fg.alpha(20),
        "commandBarSelected": highlight, "commandBarHover": fg.alpha(20),
        "selection": highlight, "placeholder": dim, "chipBorder": fg.alpha(56),
        "chipText": text, "goButton": a, "goButtonHover": accent.mix(fg,0.10).legible(&[on],accent).hex(),
        "goButtonPressed": accent.mix(bg,0.12).legible(&[on],accent).hex(), "goButtonIdle": accent.alpha(33),
        "ntpBarSolid": p, "ntpBarBorder": accent.alpha(88), "accent": a,
        "faviconTile": fg.alpha(34), "dropZoneFill": accent.alpha(33),
        "popoverFill": p, "popoverTint": bg.alpha(221), "popoverBorder": fg.alpha(41),
        "popoverRowPressed": highlight, "promptFill": fg.alpha(18),
        "promptFillHover": fg.alpha(32), "promptFillPressed": fg.alpha(48),
        "toggleOff": fg.alpha(51), "tooltipFill": p, "tooltipRing": fg.alpha(51),
        "tooltipText": text, "onPrimary": on.hex(), "ringRadioFill": fg.alpha(20),
        "ringRadioBorder": fg.alpha(85), "ringRadioOn": a, "hudCloseFill": fg.alpha(20),
        "hudCloseHover": fg.alpha(51), "hudCloseBorder": fg.alpha(36), "hudCloseGlyph": text,
        "groupFill": p, "groupBorder": fg.alpha(45), "control": fg.alpha(20),
        "controlHover": fg.alpha(36), "controlPressed": fg.alpha(51), "controlBorder": fg.alpha(34),
        "field": b, "fieldBorder": fg.alpha(51), "switchOff": fg.alpha(51),
        "knobBorder": bg.alpha(102), "formAccent": a,
        "formAccentPressed": accent.mix(bg,0.15).legible(&[on],accent).hex(), "onAccent": on.hex(),
        "destructive": get("red").unwrap_or(accent).legible(&[panel,canvas],ink).hex(),
        "warning": get("yellow").unwrap_or(accent).legible(&[panel,canvas],ink).hex(),
        "success": get("green").unwrap_or(accent).legible(&[panel,canvas],ink).hex(),
        "searchFlash": accent.alpha(72), "badgeFill": accent.alpha(38), "chipFill": fg.alpha(20),
        "progressTrack": fg.alpha(68), "toastFill": p
    });
    Ok(roles)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DARK: &str = "mode\tdark\nbackground\t#091a2b\nforeground\t#dae5e7\naccent\t#ffb471\nhyprland_active_border\trgba(ff895dff) rgba(ffce87ff) 45deg";
    const LIGHT: &str = "mode\tlight\nbackground\t#eff1f5\nforeground\t#4c4f69\naccent\t#1e66f5";

    fn check(theme: &Theme) {
        for mode in ["light", "dark"] {
            let roles = &theme.file[mode];
            let color = |k: &str| Color::parse(roles[k].as_str().unwrap()).unwrap();
            assert_eq!(roles.as_object().unwrap().len(), 85);
            for (text, fill) in [
                ("textPrimary", "panel"),
                ("textSecondary", "panel"),
                ("textTab", "card"),
                ("onAccent", "formAccent"),
                ("onAccent", "formAccentPressed"),
                ("onPrimary", "goButtonHover"),
                ("onPrimary", "goButtonPressed"),
                ("onPrimary", "goButton"),
                ("tabSelectedText", "tabSelected"),
                ("textPrimary", "commandBarSelected"),
                ("textSecondary", "commandBarSelected"),
                ("textPrimary", "groupFill"),
                ("textSecondary", "groupFill"),
                ("placeholder", "field"),
                ("tooltipText", "tooltipFill"),
                ("chipText", "popoverFill"),
                ("warning", "panel"),
                ("destructive", "panel"),
                ("success", "panel"),
            ] {
                assert!(
                    color(text).contrast(color(fill)) >= 4.5,
                    "{text} on {fill}: {}",
                    theme.summary
                );
            }
            let canvas = if mode == "dark" {
                Color([30; 3])
            } else {
                Color([242; 3])
            };
            assert!(color("textPrimary").contrast(canvas) >= 4.5);
            assert!(color("textSecondary").contrast(canvas) >= 4.5);
        }
    }

    #[test]
    fn both_modes_and_border() {
        let dark = generate(DARK).unwrap();
        check(&dark);
        check(&generate(LIGHT).unwrap());
        assert_eq!(
            dark.file["dark"]["tabSelectedBorder"],
            json!(["#ff895dbe", "#ffce87be"])
        );
        assert_eq!(dark.file["dark"]["accent"], "#ffb471");
        assert_eq!(dark.file["dark"]["groupFill"], dark.file["dark"]["panel"]);
    }

    #[test]
    fn low_contrast_and_missing_roles() {
        check(
            &generate(&format!(
                "{DARK}\nselection\t#dae5e7\ndark_foreground\t#181818"
            ))
            .unwrap(),
        );
        check(&generate(&format!("{LIGHT}\nforeground\t#eeeeee\naccent\t#ffffaa")).unwrap());
        assert!(generate("mode\tlight").is_err());
        assert!(generate(&DARK.replace("#091a2b", "#00abcd11")).is_err());
        assert!(generate(&DARK.replace("dark", "light")).is_err());
    }

    #[test]
    #[ignore = "requires local Omarchy and Ardia installations"]
    fn installed_palettes() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let file = tmp.path().join("test.json");
        let mut count = 0;
        for dir in [
            std::path::PathBuf::from("/usr/share/omarchy/themes"),
            std::path::PathBuf::from(std::env::var("HOME")?).join(".config/omarchy/themes"),
        ] {
            if !dir.is_dir() {
                continue;
            }
            for entry in std::fs::read_dir(dir)? {
                let path = entry?.path().join("colors.toml");
                if !path.is_file() {
                    continue;
                }
                let theme =
                    crate::render(path.to_str()).with_context(|| path.display().to_string())?;
                check(&theme);
                std::fs::write(&file, crate::json_bytes(&theme.file)?)?;
                crate::output(
                    std::process::Command::new("ardia")
                        .args(["theme", "check"])
                        .arg(&file),
                )?;
                count += 1;
            }
        }
        ensure!(count > 0, "No palettes found");
        println!("Validated {count} local palettes");
        Ok(())
    }
}
