use std::collections::HashMap;
use std::path::Path;

use crate::Platform;

pub const SELECTED_CORE_FILE: &str = "Config/selected_core.txt";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Core {
    #[default]
    Mgba,
    Gpsp,
    Gambatte,
    #[cfg(feature = "nds")]
    Dsperate,
    #[cfg(feature = "pokedaisy")]
    Pokedaisy,
}

impl Core {
    #[cfg(not(any(feature = "nds", feature = "pokedaisy")))]
    pub const ALL: [Core; 3] = [Core::Mgba, Core::Gpsp, Core::Gambatte];
    #[cfg(all(feature = "nds", not(feature = "pokedaisy")))]
    pub const ALL: [Core; 4] = [Core::Mgba, Core::Gpsp, Core::Gambatte, Core::Dsperate];
    #[cfg(all(feature = "pokedaisy", not(feature = "nds")))]
    pub const ALL: [Core; 4] = [Core::Mgba, Core::Gpsp, Core::Gambatte, Core::Pokedaisy];
    #[cfg(all(feature = "nds", feature = "pokedaisy"))]
    pub const ALL: [Core; 5] = [
        Core::Mgba,
        Core::Gpsp,
        Core::Gambatte,
        Core::Dsperate,
        Core::Pokedaisy,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Core::Mgba => "mgba",
            Core::Gpsp => "gpsp",
            Core::Gambatte => "gambatte",
            #[cfg(feature = "nds")]
            Core::Dsperate => "dsperate",
            #[cfg(feature = "pokedaisy")]
            Core::Pokedaisy => "pokedaisy",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            Core::Mgba => "mGBA",
            Core::Gpsp => "gpSP",
            Core::Gambatte => "Gambatte",
            #[cfg(feature = "nds")]
            Core::Dsperate => "DSperate",
            #[cfg(feature = "pokedaisy")]
            Core::Pokedaisy => "PokeDaisy",
        }
    }

    pub fn parse(s: &str) -> Option<Core> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mgba" => Some(Core::Mgba),
            "gpsp" => Some(Core::Gpsp),
            "gambatte" => Some(Core::Gambatte),
            #[cfg(feature = "nds")]
            "dsperate" => Some(Core::Dsperate),
            #[cfg(feature = "pokedaisy")]
            "pokedaisy" => Some(Core::Pokedaisy),
            _ => None,
        }
    }

    pub fn runs(self, platform: Platform) -> bool {
        match self {
            #[cfg(feature = "nds")]
            _ if platform == Platform::Nds => self == Core::Dsperate,
            Core::Mgba => true,
            Core::Gpsp => platform.hardware() == Platform::Gba,
            Core::Gambatte => matches!(platform, Platform::Gb | Platform::Gbc),
            #[cfg(feature = "nds")]
            Core::Dsperate => false,
            #[cfg(feature = "pokedaisy")]
            Core::Pokedaisy => platform != Platform::Gbav,
        }
    }

    pub fn pair_for(platform: Platform, code: &str, seat: Core) -> [Core; 2] {
        #[cfg(feature = "pokedaisy")]
        if pokedaisy_plays(platform, code) {
            let [first, second] = Core::pair(platform);
            let other = if seat == second { second } else { first };
            return [other, Core::Pokedaisy];
        }
        let _ = (code, seat);
        Core::pair(platform)
    }

    pub fn pair(platform: Platform) -> [Core; 2] {
        match platform {
            Platform::Gba | Platform::Gbav => [Core::Mgba, Core::Gpsp],
            Platform::Gb | Platform::Gbc => [Core::Mgba, Core::Gambatte],
            #[cfg(feature = "nds")]
            Platform::Nds => [Core::Dsperate, Core::Dsperate],
        }
    }
}

#[cfg(feature = "pokedaisy")]
const POKEDAISY_CODES: [&str; 5] = ["AXV", "AXP", "BPR", "BPG", "BPE"];

#[cfg(feature = "pokedaisy")]
const POKEDAISY_TITLES: [&str; 6] = [
    "POKEMON RED",
    "POKEMON BLU",
    "POKEMON YEL",
    "POKEMON_GLD",
    "POKEMON_SLV",
    "PM_CRYSTAL",
];

#[cfg(feature = "pokedaisy")]
pub fn pokedaisy_plays(platform: Platform, code: &str) -> bool {
    match platform {
        Platform::Gba => code.len() == 4 && POKEDAISY_CODES.iter().any(|c| code.starts_with(c)),
        Platform::Gb | Platform::Gbc => POKEDAISY_TITLES.contains(&code),
        _ => false,
    }
}

pub fn read_selected_cores(root: &Path) -> HashMap<String, Core> {
    crate::ini::read(root, SELECTED_CORE_FILE)
        .into_iter()
        .filter_map(|(stem, name)| Core::parse(&name).map(|core| (stem, core)))
        .collect()
}

pub fn core_for_platform(root: &Path, stem: &str, platform: Platform, gb_core: Core) -> Core {
    let mut lines = crate::ini::read(root, SELECTED_CORE_FILE);
    lines
        .remove(&core_key(platform, stem))
        .or_else(|| lines.remove(stem))
        .as_deref()
        .and_then(Core::parse)
        .filter(|core| core.runs(platform))
        .unwrap_or_else(|| match platform {
            Platform::Gb | Platform::Gbc if gb_core.runs(platform) => gb_core,
            #[cfg(feature = "nds")]
            Platform::Nds => Core::Dsperate,
            _ => Core::Mgba,
        })
}

pub fn write_selected_core(
    root: &Path,
    platform: Platform,
    stem: &str,
    core: Core,
) -> std::io::Result<()> {
    crate::ini::edit(root, SELECTED_CORE_FILE, |text| {
        let bare = crate::ini::set(&text, stem, None)?;
        crate::ini::set(&bare, &core_key(platform, stem), Some(core.as_str()))
    })
}

fn core_key(platform: Platform, stem: &str) -> String {
    format!("{}/{stem}", platform.dir_name())
}
