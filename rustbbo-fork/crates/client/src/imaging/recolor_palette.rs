use assets::gamedata::Variables;
use proto::messages::StuffValues;
use room::furni::recolor_of;

const PALETTE_TO_FURNI: &str = "recolorable_bc.palette_to_furni";
const PALETTE: &str = "recolorable_bc.palette.";
const DEFAULT_PALETTE: &str = "default";
const CHANNELS: [&str; 3] = ["r", "g", "b"];

pub fn palette(variables: &Variables, class: &str) -> Vec<u32> {
    let mut name = DEFAULT_PALETTE.to_string();
    for entry in variables.get(PALETTE_TO_FURNI).unwrap_or_default().split(';') {
        let parts: Vec<&str> = entry.split('=').collect();
        if let [palette, classes] = parts.as_slice()
            && classes.split(',').any(|c| c.trim() == class)
        {
            name = palette.trim().to_string();
        }
    }
    let Some(colours) = variables.get(&format!("{PALETTE}{name}")) else { return Vec::new() };
    colours
        .split(',')
        .map(str::trim)
        .filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .filter_map(|c| u32::from_str_radix(c, 16).ok())
        .collect()
}

fn split(colour: u32) -> [String; 3] {
    [(colour >> 16) & 255, (colour >> 8) & 255, colour & 255].map(|channel| channel.to_string())
}

pub fn channels(colour: u32) -> String {
    split(colour).join(",")
}

pub fn colour_of(values: &StuffValues) -> Option<u32> {
    values.get(CHANNELS[0]).map(|_| recolor_of(values))
}

pub fn recoloured(values: &StuffValues, colour: u32) -> StuffValues {
    let mut map = match values {
        StuffValues::Map(map) => map.clone(),
        _ => Vec::new(),
    };
    map.retain(|(key, _)| !CHANNELS.contains(&key.as_str()));
    map.extend(CHANNELS.into_iter().map(str::to_string).zip(split(colour)));
    StuffValues::Map(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_replaces_the_one_of_the_values_and_keeps_the_rest() {
        let map = |entries: &[(&str, &str)]| StuffValues::Map(entries.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        assert_eq!(channels(0x5EAAF8), "94,170,248");
        let blue = map(&[("state", "1"), ("r", "94"), ("g", "170"), ("b", "248")]);
        assert_eq!(recoloured(&map(&[("r", "1"), ("state", "1"), ("g", "2"), ("b", "3")]), 0x5EAAF8), blue);
        assert_eq!((colour_of(&blue), colour_of(&StuffValues::Legacy)), (Some(0x5EAAF8), None));
        assert_eq!(recoloured(&StuffValues::Legacy, 0xFF0000), map(&[("r", "255"), ("g", "0"), ("b", "0")]));
    }

    fn variables() -> Variables {
        Variables::parse(
            "recolorable_bc.palette_to_furni=pastel=bc_a, bc_b;bright=bc_c\n\
             recolorable_bc.palette.default=FFFFFF,000000\n\
             recolorable_bc.palette.pastel=FFCCCC, CCFFCC,zz,CCCCFF\n\
             recolorable_bc.palette.bright=FF0000",
        )
    }

    #[test]
    fn classes_take_their_palette_or_the_default_one() {
        let v = variables();
        assert_eq!(palette(&v, "bc_b"), vec![0xFFCCCC, 0xCCFFCC, 0xCCCCFF]);
        assert_eq!(palette(&v, "bc_c"), vec![0xFF0000]);
        assert_eq!(palette(&v, "bc_other"), vec![0xFFFFFF, 0x000000]);
        assert_eq!(palette(&Variables::default(), "bc_a"), Vec::<u32>::new());
    }
}
