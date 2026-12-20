use crate::mark::Mark;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Region {
    pub name: String,
    pub key: String,
    pub artwork: Option<&'static [u8]>,
    bounds: [f64; 4],
    pub indices: Vec<usize>,
}

macro_rules! art {
    ($file:literal) => {
        Some(include_bytes!(concat!("../assets/", $file)) as &'static [u8])
    };
}

fn square(extent: f64) -> [f64; 4] {
    [-extent, extent, -extent, extent]
}

impl Region {
    fn new(map: &str, ocean: bool) -> Self {
        let slug = map.strip_suffix("_WP").unwrap_or(map);
        // ASA world bounds in Unreal units, [west, east, north, south].
        // See assets/SOURCES.md. The GPS grid runs south along increasing Y.
        let (name, bounds, artwork) = match slug.to_ascii_lowercase().as_str() {
            "theisland" => (
                "The Island",
                square(342900.),
                art!("The_Island_map_ASA.jpg"),
            ),
            "thecenter" => (
                "The Center",
                [-524364., 513040., -337215., 700189.],
                art!("The_Center_map_ASA.jpg"),
            ),
            "scorchedearth" => (
                "Scorched Earth",
                [-393650., 393750., -393650., 393750.],
                art!("Scorched_Earth_map_ASA.jpg"),
            ),
            "extinction" => (
                "Extinction",
                square(342900.),
                art!("Extinction_map_ASA.jpg"),
            ),
            "aberration" => (
                "Aberration",
                square(400000.),
                art!("Aberration_map_ASA.jpg"),
            ),
            "dragontopia" => ("Dragontopia", square(1900000.), art!("Dragontopia_map.png")),
            "valguero" => ("Valguero", square(408000.), art!("Valguero_map_ASA.jpg")),
            "ragnarok" => ("Ragnarok", square(655123.), art!("Ragnarok_map_ASA.jpg")),
            "lostcolony" => (
                "Lost Colony",
                square(408000.),
                art!("Lost_Colony_Map_ASA.jpg"),
            ),
            "astraeos" => ("Astraeos", square(800000.), art!("Astraeos_Map_ASA.jpg")),
            "genesis" if ocean => (
                "Genesis • Ocean",
                square(1107500.),
                art!("Genesis_Part_1_Map_ASA_Ocean.jpg"),
            ),
            "genesis" => (
                "Genesis",
                square(410000.),
                art!("Genesis_Part_1_Map_ASA.jpg"),
            ),
            _ => (slug, square(1.), None),
        };
        Self {
            name: name.to_string(),
            key: map.to_owned(),
            bounds,
            artwork,
            indices: Vec::new(),
        }
    }

    pub fn groups(marks: &[Mark]) -> Vec<Self> {
        let mut maps = BTreeMap::new();
        for (i, m) in marks.iter().enumerate() {
            let ocean = m.map.eq_ignore_ascii_case("Genesis_WP") && m.xyz[2] >= 150000.;
            maps.entry((m.map.to_ascii_lowercase(), ocean))
                .or_insert_with(|| Self::new(&m.map, ocean))
                .indices
                .push(i);
        }
        let mut regions: Vec<_> = maps.into_values().collect();
        for region in &mut regions {
            if region.artwork.is_none() {
                let mut min = [f64::MAX; 2];
                let mut max = [f64::MIN; 2];
                for &i in &region.indices {
                    for j in 0..2 {
                        min[j] = min[j].min(marks[i].xyz[j]);
                        max[j] = max[j].max(marks[i].xyz[j]);
                    }
                }
                let radius = ((max[0] - min[0]).max(max[1] - min[1]) * 0.6).max(1000.);
                let x = (max[0] + min[0]) * 0.5;
                let y = (max[1] + min[1]) * 0.5;
                region.bounds = [x - radius, x + radius, y - radius, y + radius];
            }
        }
        regions.sort_by_key(|r| r.name.to_lowercase());
        regions
    }
    pub fn position(&self, m: &Mark) -> [f64; 2] {
        let [west, east, north, south] = self.bounds;
        [
            (m.xyz[0] - west) / (east - west),
            (m.xyz[1] - north) / (south - north),
        ]
    }

    pub fn display(&self, m: &Mark) -> [String; 2] {
        if self.artwork.is_none() {
            return [format!("{:.0}", m.xyz[0]), format!("{:.0}", m.xyz[1])];
        }
        let [x, y] = self.position(m);
        [format!("{:.1}", y * 100.), format!("{:.1}", x * 100.)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_maps_decode_and_have_square_bounds() {
        for map in [
            "Dragontopia",
            "TheIsland",
            "Extinction",
            "TheCenter",
            "ScorchedEarth",
            "Genesis",
            "Aberration",
            "Valguero",
            "Ragnarok",
            "LostColony",
            "Astraeos",
            "GenesisOcean",
        ] {
            let region = if map == "GenesisOcean" {
                Region::new("Genesis_WP", true)
            } else {
                Region::new(&format!("{map}_WP"), false)
            };
            let image = image::load_from_memory(region.artwork.unwrap()).unwrap();
            assert_eq!(image.width(), 2048, "{map}");
            assert_eq!(image.height(), 2048, "{map}");
        }
    }
    #[test]
    fn projections() {
        let m=Mark::parse(r#"SavedMinimapMarks=(Name="Test",MapName="TheIsland_WP",Location=(X=162534.6,Y=-80924.4,Z=-12460))"#).unwrap();
        assert_eq!(
            Region::new("TheIsland_WP", false).display(&m),
            ["38.2", "73.7"]
        );
        assert_eq!(
            Region::new("Dragontopia_WP", false).display(&m),
            ["47.9", "54.3"]
        );
        assert_eq!(
            Region::new("Mod_WP", false).display(&m),
            ["162535", "-80924"]
        );
    }
}
