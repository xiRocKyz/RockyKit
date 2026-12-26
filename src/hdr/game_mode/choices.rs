use super::{HdrChoice, Settings, Workbench, channel, hardware};
use crate::GameSetting;
use ::windows::Win32::UI::Input::XboxController::*;
use slint::{Model, ModelRc, SharedString, VecModel};

const BUTTONS: &[(&str, u16)] = &[
    ("Back", XINPUT_GAMEPAD_BACK.0),
    ("Start", XINPUT_GAMEPAD_START.0),
    ("Y", XINPUT_GAMEPAD_Y.0),
    ("X", XINPUT_GAMEPAD_X.0),
    ("A", XINPUT_GAMEPAD_A.0),
    ("B", XINPUT_GAMEPAD_B.0),
    ("LB", XINPUT_GAMEPAD_LEFT_SHOULDER.0),
    ("RB", XINPUT_GAMEPAD_RIGHT_SHOULDER.0),
    ("LS", XINPUT_GAMEPAD_LEFT_THUMB.0),
    ("RS", XINPUT_GAMEPAD_RIGHT_THUMB.0),
    ("Up", XINPUT_GAMEPAD_DPAD_UP.0),
    ("Down", XINPUT_GAMEPAD_DPAD_DOWN.0),
    ("Left", XINPUT_GAMEPAD_DPAD_LEFT.0),
    ("Right", XINPUT_GAMEPAD_DPAD_RIGHT.0),
];
pub(super) const PAD: [(&str, &str); 2] = [
    ("pad-hdr", "Toggle primary HDR"),
    ("pad-pause", "Pause or resume Auto HDR"),
];

pub(super) fn chord(key: &str) -> Option<u16> {
    let mask = match key {
        "pad-hdr" => XINPUT_GAMEPAD_BACK.0 | XINPUT_GAMEPAD_Y.0,
        "pad-pause" => XINPUT_GAMEPAD_BACK.0 | XINPUT_GAMEPAD_X.0,
        _ => {
            let (k, n) = key.split_once(':')?;
            if !PAD.iter().any(|p| p.0 == k) {
                return None;
            }
            n.parse::<u16>().ok()?
        }
    };
    let all = BUTTONS.iter().fold(0, |v, b| v | b.1);
    (mask.count_ones() == 2
        && mask & !all == 0
        && mask != XINPUT_GAMEPAD_DPAD_LEFT.0 | XINPUT_GAMEPAD_DPAD_RIGHT.0
        && mask != XINPUT_GAMEPAD_DPAD_UP.0 | XINPUT_GAMEPAD_DPAD_DOWN.0)
        .then_some(mask)
}

pub(super) fn speed(key: &str) -> Option<u32> {
    if key == "speed" {
        return Some(10);
    }
    key.strip_prefix("speed:")?
        .parse()
        .ok()
        .filter(|n| (1..=20).contains(n))
}
pub(super) fn valid(a: &str) -> bool {
    match channel(a) {
        "pad-hdr" | "pad-pause" => chord(a).is_some(),
        "speed" => speed(a).is_some(),
        "mouse" => matches!(a, "mouse" | "mouse:on"),
        "power" => hardware::power(a).is_some(),
        "monitor" => a.starts_with("monitor:") && a.len() > 8 && a.len() < 512 && !a.contains('\0'),
        _ => false,
    }
}
pub(super) fn muted(a: &str) -> bool {
    matches!(
        a,
        "pad-hdr:off" | "pad-pause:off" | "speed:off" | "power:off" | "mouse:off" | "monitor:off"
    )
}
fn selected<'a>(actions: &'a [String], key: &str) -> Option<&'a str> {
    actions
        .iter()
        .find(|s| channel(s) == key)
        .map(String::as_str)
}
fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
fn setting(
    key: &str,
    title: &str,
    items: Vec<(String, String)>,
    actions: &[String],
    global: Option<&[String]>,
) -> GameSetting {
    let label = |id: &str| {
        items
            .iter()
            .find(|(s, _)| s == id)
            .map_or("Unavailable", |v| v.1.as_str())
    };
    let mut keys = Vec::new();
    let mut names = Vec::new();
    if let Some(global) = global {
        keys.push(SharedString::default());
        names.push(
            format!(
                "Global · {}",
                selected(global, key).map_or("Keep current", label)
            )
            .into(),
        );
    }
    keys.push(if global.is_some() {
        format!("{key}:off").into()
    } else {
        SharedString::default()
    });
    names.push("Keep current".into());
    let current = selected(actions, key).unwrap_or("");
    if !current.is_empty() && !muted(current) && !items.iter().any(|v| v.0 == current) {
        keys.push(current.into());
        names.push("Unavailable".into());
    }
    for (id, name) in items {
        keys.push(id.into());
        names.push(name.into());
    }
    let index = keys.iter().position(|x| x == current).unwrap_or_default() as i32;
    GameSetting {
        id: key.into(),
        name: title.into(),
        options: model(names),
        ids: model(keys),
        index,
    }
}
pub(super) fn refresh(ui: &Workbench, actions: &[String], global: Option<&[String]>) {
    if ui.get_game_hardware().row_count() == 0 {
        ui.set_game_hardware(model(hardware::choices()));
    }
    let hw = ui.get_game_hardware();
    let hardware = |key: &str| {
        hw.iter()
            .filter(|v| channel(&v.id) == key)
            .map(|v| (v.id.to_string(), v.name.to_string()))
            .collect::<Vec<_>>()
    };
    ui.set_game_settings(model(vec![
        setting(
            "speed",
            "Pointer speed",
            (1..=20)
                .map(|n| {
                    (
                        if n == 10 {
                            "speed".into()
                        } else {
                            format!("speed:{n}")
                        },
                        format!("{n} / 20"),
                    )
                })
                .collect(),
            actions,
            global,
        ),
        setting(
            "mouse",
            "Pointer acceleration",
            vec![
                ("mouse".into(), "Off".into()),
                ("mouse:on".into(), "On".into()),
            ],
            actions,
            global,
        ),
        setting("power", "Power plan", hardware("power"), actions, global),
        setting(
            "monitor",
            "Preferred monitor",
            hardware("monitor"),
            actions,
            global,
        ),
    ]));
    let mut assignments = Vec::new();
    for (id, title) in PAD {
        let local = selected(actions, id);
        let inherited = local.is_none() && global.is_some();
        let key = local.or_else(|| global.and_then(|g| selected(g, id)));
        let mut label = key.and_then(chord).map_or_else(
            || "Off".to_string(),
            |mask| {
                BUTTONS
                    .iter()
                    .filter_map(|(name, b)| (*b & mask != 0).then_some(*name))
                    .collect::<Vec<_>>()
                    .join(" + ")
            },
        );
        if inherited {
            label.insert_str(0, "Global · ")
        }
        assignments.push(HdrChoice {
            id: id.into(),
            name: title.into(),
            selected: local.is_some(),
            executable: label.into(),
        });
    }
    ui.set_game_pad(model(assignments));
    ui.set_game_buttons(model(
        BUTTONS
            .iter()
            .map(|(name, _)| SharedString::from(*name))
            .collect(),
    ));
}
pub(super) fn edit(
    ui: &Workbench,
    prefs: &mut Settings,
    pos: Option<usize>,
    action: &str,
    value: &str,
) -> Result<(), &'static str> {
    let inherit = pos.is_some_and(|i| prefs.profiles[i].inherit);
    let (key, next) = match action {
        "hdr-guard-setting" => {
            let (k, idx) = value.split_once('|').ok_or("Select a setting.")?;
            let setting = ui
                .get_game_settings()
                .iter()
                .find(|s| s.id == k)
                .ok_or("Select a setting.")?;
            let key = idx
                .parse::<usize>()
                .ok()
                .and_then(|i| setting.ids.row_data(i))
                .ok_or("Select an available option.")?;
            if !key.is_empty() && (channel(&key) != k || !(valid(&key) || inherit && muted(&key))) {
                return Err("Choose an available option.");
            }
            (k, key.to_string())
        }
        "hdr-guard-pad-reset" if PAD.iter().any(|p| p.0 == value) => {
            let actions = pos.map_or(&prefs.actions, |i| &prefs.profiles[i].actions);
            let clear = selected(actions, value).is_some();
            (
                value,
                if inherit && !clear {
                    format!("{value}:off")
                } else {
                    String::new()
                },
            )
        }
        "hdr-guard-pad" => {
            let mut parts = value.split('|').map(|p| p.parse::<usize>().ok());
            let (Some(Some(idx)), Some(Some(first)), Some(Some(second)), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err("Select a controller action and two buttons.");
            };
            let Some(&(key, _)) = PAD.get(idx) else {
                return Err("Choose a controller action.");
            };
            let mask = BUTTONS.get(first).ok_or("Select a button.")?.1
                | BUTTONS.get(second).ok_or("Select a button.")?.1;
            let next = format!("{key}:{mask}");
            if chord(&next).is_none() {
                return Err("Choose two different buttons you can press together.");
            }
            let other = PAD[1 - idx].0;
            let actions = pos.map_or(&prefs.actions, |i| &prefs.profiles[i].actions);
            if selected(actions, other)
                .or_else(|| inherit.then(|| selected(&prefs.actions, other)).flatten())
                .and_then(chord)
                == Some(mask)
            {
                return Err("That button pair is already assigned to another action.");
            }
            (key, next)
        }
        _ => return Err("Unsupported game setting."),
    };
    let actions = if let Some(i) = pos {
        &mut prefs.profiles[i].actions
    } else {
        &mut prefs.actions
    };
    actions.retain(|a| channel(a) != key);
    if !next.is_empty() {
        actions.push(next)
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_bounded_values() {
        assert_eq!(speed("speed"), Some(10));
        assert_eq!(speed("speed:20"), Some(20));
        assert_eq!(chord("pad-hdr"), chord("pad-hdr:32800"));
        assert_eq!(chord("pad-pause"), chord("pad-pause:16416"));
        for v in [
            "speed:0",
            "speed:21",
            "pad-hdr:3",
            "pad-hdr:12",
            "pad-hdr:16384",
            "pad-pause:32769a",
            "mouse:7",
            "monitor:",
        ] {
            assert!(!valid(v), "{v}")
        }
    }
}
