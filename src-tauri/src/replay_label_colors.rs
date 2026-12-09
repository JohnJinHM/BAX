use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct ReplayLabelColors {
    #[serde(rename(serialize = "self", deserialize = "PlayerColor"))]
    own: String,
    #[serde(rename(deserialize = "TransferredUnitsColor"))]
    transferred: String,
    #[serde(rename(deserialize = "AllyColors"))]
    allies: [String; 4],
    #[serde(rename(deserialize = "EnemyColors"))]
    enemies: [String; 5],
}

#[cfg(any(windows, test))]
fn decode(bytes: &[u8]) -> Option<ReplayLabelColors> {
    // Unity 的二进制 PlayerPrefs 值可能用 NUL 结尾。
    let json = std::str::from_utf8(bytes).ok()?.trim_end_matches('\0');
    let mut colors: ReplayLabelColors = serde_json::from_str(json).ok()?;
    for color in [&mut colors.own, &mut colors.transferred]
        .into_iter()
        .chain(colors.allies.iter_mut())
        .chain(colors.enemies.iter_mut())
    {
        if color.len() != 6 || !color.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        color.make_ascii_uppercase();
        color.insert(0, '#');
    }
    Some(colors)
}

#[cfg(windows)]
pub fn read() -> Option<ReplayLabelColors> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, REG_BINARY},
    };

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\SteelBalalaikaStudio\BrokenArrow",
            KEY_QUERY_VALUE,
        )
        .ok()?;
    let value = key
        .get_raw_value("labels_colors_settings_h3487652475")
        .ok()?;
    if value.vtype != REG_BINARY {
        return None;
    }
    decode(&value.bytes)
}

#[cfg(not(windows))]
pub fn read() -> Option<ReplayLabelColors> {
    None
}

#[cfg(test)]
mod tests {
    use super::decode;

    const SAMPLE: &str = r#"{
        "PlayerColor": "66ff00",
        "TransferredUnitsColor": "DCDCDC",
        "AllyColors": ["50FF96", "00B692", "62E0FF", "004BBD"],
        "EnemyColors": ["AE3B02", "FF5D5D", "BA004A", "FF59DE", "8B00AD"]
    }"#;

    #[test]
    fn decodes_all_eleven_colors_in_game_order() {
        let colors = decode(format!("{SAMPLE}\0").as_bytes()).expect("valid game settings");
        assert_eq!(colors.own, "#66FF00");
        assert_eq!(colors.transferred, "#DCDCDC");
        assert_eq!(colors.allies, ["#50FF96", "#00B692", "#62E0FF", "#004BBD"]);
        assert_eq!(
            colors.enemies,
            ["#AE3B02", "#FF5D5D", "#BA004A", "#FF59DE", "#8B00AD"]
        );
    }

    #[test]
    fn rejects_missing_or_corrupt_settings() {
        assert!(decode(b"").is_none());
        assert!(decode(b"{}").is_none());
        assert!(decode(&[255]).is_none());
        assert!(decode(SAMPLE.replace("62E0FF", "62EOFF").as_bytes()).is_none());
        assert!(decode(SAMPLE.replace(", \"004BBD\"", "").as_bytes()).is_none());
    }
}
