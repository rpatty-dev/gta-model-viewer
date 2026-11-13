//! GTA V vehicle paint palette (carcols colour indices) and finishes.
//!
//! RGB values were sampled from the in-game swatch renders published at
//! docs.fivem.net/docs/game-references/vehicle-references/vehicle-colors and scaled so white
//! reads as white. They are close approximations of the carcols albedo, not the raw values.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    Metallic,
    Matte,
    Metal,
    Chrome,
}

#[derive(Clone, Copy, Debug)]
pub struct Colour {
    pub id: u16,
    pub name: &'static str,
    pub rgb: [u8; 3],
    pub finish: Finish,
}

impl Colour {
    /// Untinted layer: Sollumz's preview default (texture shown as authored).
    pub const NEUTRAL: Colour =
        Colour { id: u16::MAX, name: "Default", rgb: [255, 255, 255], finish: Finish::Metallic };

    pub fn by_id(id: u16) -> &'static Colour {
        if id == u16::MAX {
            return &Self::NEUTRAL;
        }
        COLOURS.iter().find(|c| c.id == id).unwrap_or(&COLOURS[0])
    }
}

use Finish::*;

pub const COLOURS: &[Colour] = &[
    Colour { id: 0, name: "Black", rgb: [38, 42, 41], finish: Metallic },
    Colour { id: 1, name: "Graphite", rgb: [42, 44, 43], finish: Metallic },
    Colour { id: 2, name: "Black Steel", rgb: [57, 62, 66], finish: Metallic },
    Colour { id: 3, name: "Dark Steel", rgb: [67, 74, 78], finish: Metallic },
    Colour { id: 4, name: "Silver", rgb: [115, 124, 135], finish: Metallic },
    Colour { id: 5, name: "Bluish Silver", rgb: [142, 154, 166], finish: Metallic },
    Colour { id: 6, name: "Rolled Steel", rgb: [105, 115, 122], finish: Metallic },
    Colour { id: 7, name: "Shadow Silver", rgb: [75, 88, 103], finish: Metallic },
    Colour { id: 8, name: "Stone Silver", rgb: [76, 81, 81], finish: Metallic },
    Colour { id: 9, name: "Midnight Silver", rgb: [58, 66, 69], finish: Metallic },
    Colour { id: 10, name: "Cast Iron Silver", rgb: [62, 72, 76], finish: Metallic },
    Colour { id: 11, name: "Anthracite Black", rgb: [51, 54, 52], finish: Metallic },
    Colour { id: 12, name: "Black", rgb: [25, 25, 25], finish: Matte },
    Colour { id: 13, name: "Gray", rgb: [31, 35, 33], finish: Matte },
    Colour { id: 14, name: "Light Gray", rgb: [60, 67, 70], finish: Matte },
    Colour { id: 15, name: "Colour 15", rgb: [44, 47, 45], finish: Metallic },
    Colour { id: 16, name: "Colour 16", rgb: [48, 51, 50], finish: Metallic },
    Colour { id: 17, name: "Colour 17", rgb: [57, 62, 64], finish: Metallic },
    Colour { id: 18, name: "Colour 18", rgb: [109, 118, 129], finish: Metallic },
    Colour { id: 19, name: "Colour 19", rgb: [60, 69, 74], finish: Metallic },
    Colour { id: 20, name: "Colour 20", rgb: [72, 86, 100], finish: Metallic },
    Colour { id: 21, name: "Colour 21", rgb: [37, 41, 43], finish: Metallic },
    Colour { id: 22, name: "Colour 22", rgb: [51, 54, 55], finish: Metallic },
    Colour { id: 23, name: "Colour 23", rgb: [110, 118, 123], finish: Metallic },
    Colour { id: 24, name: "Colour 24", rgb: [151, 162, 179], finish: Metallic },
    Colour { id: 25, name: "Colour 25", rgb: [123, 137, 163], finish: Metallic },
    Colour { id: 26, name: "Colour 26", rgb: [75, 92, 111], finish: Metallic },
    Colour { id: 27, name: "Red", rgb: [128, 49, 48], finish: Metallic },
    Colour { id: 28, name: "Torino Red", rgb: [159, 52, 50], finish: Metallic },
    Colour { id: 29, name: "Formula Red", rgb: [131, 50, 50], finish: Metallic },
    Colour { id: 30, name: "Blaze Red", rgb: [119, 54, 50], finish: Metallic },
    Colour { id: 31, name: "Grace Red", rgb: [98, 51, 51], finish: Metallic },
    Colour { id: 32, name: "Garnet Red", rgb: [94, 52, 52], finish: Metallic },
    Colour { id: 33, name: "Sunset Red", rgb: [80, 51, 48], finish: Metallic },
    Colour { id: 34, name: "Cabernet Red", rgb: [64, 49, 51], finish: Metallic },
    Colour { id: 35, name: "Candy Red", rgb: [122, 49, 55], finish: Metallic },
    Colour { id: 36, name: "Sunrise Orange", rgb: [150, 70, 49], finish: Metallic },
    Colour { id: 37, name: "Colour 37", rgb: [132, 109, 75], finish: Metallic },
    Colour { id: 38, name: "Orange", rgb: [199, 100, 48], finish: Metallic },
    Colour { id: 39, name: "Red", rgb: [138, 24, 25], finish: Matte },
    Colour { id: 40, name: "Dark Red", rgb: [68, 25, 23], finish: Matte },
    Colour { id: 41, name: "Orange", rgb: [185, 81, 24], finish: Matte },
    Colour { id: 42, name: "Yellow", rgb: [216, 150, 23], finish: Matte },
    Colour { id: 43, name: "Colour 43", rgb: [105, 45, 43], finish: Metallic },
    Colour { id: 44, name: "Colour 44", rgb: [161, 45, 44], finish: Metallic },
    Colour { id: 45, name: "Colour 45", rgb: [98, 54, 49], finish: Metallic },
    Colour { id: 46, name: "Colour 46", rgb: [109, 57, 57], finish: Metallic },
    Colour { id: 47, name: "Colour 47", rgb: [136, 87, 72], finish: Metallic },
    Colour { id: 48, name: "Colour 48", rgb: [50, 36, 36], finish: Metallic },
    Colour { id: 49, name: "Dark Green", rgb: [45, 55, 49], finish: Metallic },
    Colour { id: 50, name: "Racing Green", rgb: [47, 58, 51], finish: Metallic },
    Colour { id: 51, name: "Sea Green", rgb: [47, 64, 62], finish: Metallic },
    Colour { id: 52, name: "Olive Green", rgb: [58, 69, 62], finish: Metallic },
    Colour { id: 53, name: "Bright Green", rgb: [45, 85, 49], finish: Metallic },
    Colour { id: 54, name: "Gasoline Green", rgb: [48, 94, 100], finish: Metallic },
    Colour { id: 55, name: "Lime Green", rgb: [80, 159, 24], finish: Matte },
    Colour { id: 56, name: "Colour 56", rgb: [47, 60, 54], finish: Metallic },
    Colour { id: 57, name: "Colour 57", rgb: [43, 80, 51], finish: Metallic },
    Colour { id: 58, name: "Colour 58", rgb: [42, 57, 47], finish: Metallic },
    Colour { id: 59, name: "Colour 59", rgb: [58, 75, 58], finish: Metallic },
    Colour { id: 60, name: "Colour 60", rgb: [85, 116, 113], finish: Metallic },
    Colour { id: 61, name: "Galaxy Blue", rgb: [47, 52, 56], finish: Metallic },
    Colour { id: 62, name: "Dark Blue", rgb: [45, 54, 73], finish: Metallic },
    Colour { id: 63, name: "Saxon Blue", rgb: [56, 76, 111], finish: Metallic },
    Colour { id: 64, name: "Blue", rgb: [47, 60, 120], finish: Metallic },
    Colour { id: 65, name: "Mariner Blue", rgb: [81, 106, 153], finish: Metallic },
    Colour { id: 66, name: "Harbor Blue", rgb: [64, 75, 89], finish: Metallic },
    Colour { id: 67, name: "Diamond Blue", rgb: [166, 196, 227], finish: Metallic },
    Colour { id: 68, name: "Surf Blue", rgb: [85, 126, 155], finish: Metallic },
    Colour { id: 69, name: "Nautical Blue", rgb: [56, 78, 95], finish: Metallic },
    Colour { id: 70, name: "Ultra Blue", rgb: [45, 113, 215], finish: Metallic },
    Colour { id: 71, name: "Schafter Purple", rgb: [55, 58, 76], finish: Metallic },
    Colour { id: 72, name: "Spinnaker Purple", rgb: [54, 56, 73], finish: Metallic },
    Colour { id: 73, name: "Racing Blue", rgb: [50, 78, 141], finish: Metallic },
    Colour { id: 74, name: "Light Blue", rgb: [79, 118, 163], finish: Metallic },
    Colour { id: 75, name: "Colour 75", rgb: [44, 51, 74], finish: Metallic },
    Colour { id: 76, name: "Colour 76", rgb: [47, 50, 62], finish: Metallic },
    Colour { id: 77, name: "Colour 77", rgb: [49, 69, 111], finish: Metallic },
    Colour { id: 78, name: "Colour 78", rgb: [72, 97, 116], finish: Metallic },
    Colour { id: 79, name: "Colour 79", rgb: [49, 64, 131], finish: Metallic },
    Colour { id: 80, name: "Colour 80", rgb: [58, 85, 190], finish: Metallic },
    Colour { id: 81, name: "Colour 81", rgb: [55, 58, 190], finish: Metallic },
    Colour { id: 82, name: "Dark Blue", rgb: [23, 31, 63], finish: Matte },
    Colour { id: 83, name: "Blue", rgb: [30, 45, 146], finish: Matte },
    Colour { id: 84, name: "Midnight Blue", rgb: [23, 43, 69], finish: Matte },
    Colour { id: 85, name: "Colour 85", rgb: [58, 75, 110], finish: Metallic },
    Colour { id: 86, name: "Colour 86", rgb: [63, 80, 120], finish: Metallic },
    Colour { id: 87, name: "Colour 87", rgb: [75, 126, 177], finish: Metallic },
    Colour { id: 88, name: "Yellow", rgb: [229, 162, 51], finish: Metallic },
    Colour { id: 89, name: "Race Yellow", rgb: [212, 186, 47], finish: Metallic },
    Colour { id: 90, name: "Bronze", rgb: [97, 81, 60], finish: Metallic },
    Colour { id: 91, name: "Dew Yellow", rgb: [174, 188, 68], finish: Metallic },
    Colour { id: 92, name: "Lime Green", rgb: [106, 169, 47], finish: Metallic },
    Colour { id: 93, name: "Colour 93", rgb: [109, 110, 106], finish: Metallic },
    Colour { id: 94, name: "Feltzer Brown", rgb: [67, 60, 50], finish: Metallic },
    Colour { id: 95, name: "Creeen Brown", rgb: [64, 64, 57], finish: Metallic },
    Colour { id: 96, name: "Chocolate Brown", rgb: [51, 51, 49], finish: Metallic },
    Colour { id: 97, name: "Maple Brown", rgb: [75, 64, 54], finish: Metallic },
    Colour { id: 98, name: "Saddle Brown", rgb: [84, 78, 66], finish: Metallic },
    Colour { id: 99, name: "Straw Brown", rgb: [116, 112, 97], finish: Metallic },
    Colour { id: 100, name: "Moss Brown", rgb: [76, 84, 73], finish: Metallic },
    Colour { id: 101, name: "Bison Brown", rgb: [62, 58, 57], finish: Metallic },
    Colour { id: 102, name: "Woodbeech Brown", rgb: [110, 107, 84], finish: Metallic },
    Colour { id: 103, name: "Beechwood Brown", rgb: [62, 55, 50], finish: Metallic },
    Colour { id: 104, name: "Sienna Brown", rgb: [81, 57, 48], finish: Metallic },
    Colour { id: 105, name: "Sandy Brown", rgb: [131, 126, 101], finish: Metallic },
    Colour { id: 106, name: "Bleached Brown", rgb: [169, 167, 146], finish: Metallic },
    Colour { id: 107, name: "Cream", rgb: [205, 205, 188], finish: Metallic },
    Colour { id: 108, name: "Colour 108", rgb: [56, 54, 47], finish: Metallic },
    Colour { id: 109, name: "Colour 109", rgb: [82, 75, 58], finish: Metallic },
    Colour { id: 110, name: "Colour 110", rgb: [123, 116, 100], finish: Metallic },
    Colour { id: 111, name: "Ice White", rgb: [222, 230, 235], finish: Metallic },
    Colour { id: 112, name: "Frost White", rgb: [187, 199, 215], finish: Metallic },
    Colour { id: 113, name: "Colour 113", rgb: [113, 117, 111], finish: Metallic },
    Colour { id: 114, name: "Colour 114", rgb: [54, 51, 47], finish: Metallic },
    Colour { id: 115, name: "Colour 115", rgb: [43, 43, 43], finish: Metallic },
    Colour { id: 116, name: "Colour 116", rgb: [75, 76, 68], finish: Metallic },
    Colour { id: 117, name: "Brushed Steel", rgb: [117, 128, 130], finish: Metal },
    Colour { id: 118, name: "Brushed Black Steel", rgb: [105, 113, 111], finish: Metal },
    Colour { id: 119, name: "Brushed Aluminum", rgb: [136, 148, 155], finish: Metal },
    Colour { id: 120, name: "Chrome", rgb: [194, 203, 200], finish: Chrome },
    Colour { id: 121, name: "Colour 121", rgb: [184, 191, 196], finish: Metallic },
    Colour { id: 122, name: "Colour 122", rgb: [168, 177, 181], finish: Metallic },
    Colour { id: 123, name: "Colour 123", rgb: [190, 125, 45], finish: Metallic },
    Colour { id: 124, name: "Colour 124", rgb: [199, 116, 72], finish: Metallic },
    Colour { id: 125, name: "Colour 125", rgb: [93, 148, 89], finish: Metallic },
    Colour { id: 126, name: "Colour 126", rgb: [193, 155, 56], finish: Metallic },
    Colour { id: 127, name: "Colour 127", rgb: [67, 148, 191], finish: Metallic },
    Colour { id: 128, name: "Green", rgb: [49, 64, 51], finish: Matte },
    Colour { id: 129, name: "Colour 129", rgb: [125, 118, 110], finish: Metallic },
    Colour { id: 130, name: "Colour 130", rgb: [204, 135, 74], finish: Metallic },
    Colour { id: 131, name: "Ice White", rgb: [211, 219, 224], finish: Matte },
    Colour { id: 132, name: "Colour 132", rgb: [223, 230, 235], finish: Metallic },
    Colour { id: 134, name: "Colour 134", rgb: [231, 239, 243], finish: Metallic },
    Colour { id: 135, name: "Hot Pink", rgb: [188, 52, 120], finish: Metallic },
    Colour { id: 136, name: "Salmon Pink", rgb: [230, 174, 180], finish: Metallic },
    Colour { id: 137, name: "Pfsiter Pink", rgb: [162, 75, 116], finish: Metallic },
    Colour { id: 138, name: "Bright Orange", rgb: [200, 131, 51], finish: Metallic },
    Colour { id: 139, name: "Colour 139", rgb: [124, 204, 98], finish: Metallic },
    Colour { id: 140, name: "Colour 140", rgb: [45, 194, 239], finish: Metallic },
    Colour { id: 141, name: "Midnight Blue", rgb: [37, 39, 41], finish: Metallic },
    Colour { id: 142, name: "Midnight Purple", rgb: [37, 39, 41], finish: Metallic },
    Colour { id: 143, name: "Wine Red", rgb: [37, 39, 39], finish: Metallic },
    Colour { id: 145, name: "Bright Purple", rgb: [74, 50, 97], finish: Metallic },
    Colour { id: 146, name: "Colour 146", rgb: [47, 50, 52], finish: Metallic },
    Colour { id: 147, name: "Carbon Black", rgb: [38, 42, 41], finish: Metallic },
    Colour { id: 148, name: "Schafter Purple", rgb: [62, 25, 88], finish: Matte },
    Colour { id: 149, name: "Midnight Purple", rgb: [24, 24, 26], finish: Matte },
    Colour { id: 150, name: "Lava Red", rgb: [130, 50, 49], finish: Metallic },
    Colour { id: 151, name: "Frost Green", rgb: [31, 38, 32], finish: Matte },
    Colour { id: 152, name: "Olive Darb", rgb: [63, 68, 54], finish: Matte },
    Colour { id: 153, name: "Colour 153", rgb: [73, 72, 63], finish: Metallic },
    Colour { id: 154, name: "Desert Tan", rgb: [130, 128, 112], finish: Matte },
    Colour { id: 155, name: "Dark Earth", rgb: [55, 64, 60], finish: Matte },
    Colour { id: 156, name: "Default Alloy", rgb: [85, 92, 100], finish: Metallic },
    Colour { id: 157, name: "Colour 157", rgb: [126, 173, 205], finish: Metallic },
    Colour { id: 158, name: "Pure Gold", rgb: [125, 125, 112], finish: Metal },
    Colour { id: 159, name: "Brushed Gold", rgb: [112, 110, 93], finish: Metal },
    Colour { id: 160, name: "Colour 160", rgb: [230, 218, 141], finish: Metallic },
];

#[cfg(test)]
mod tests {
    #[test]
    fn palette_is_unique_and_named() {
        let mut ids: Vec<u16> = super::COLOURS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), super::COLOURS.len());
        assert_eq!(super::Colour::by_id(120).finish, super::Finish::Chrome);
        assert!(super::COLOURS.iter().all(|c| !c.name.is_empty()));
    }
}

#[cfg(test)]
mod lookup_tests {
    #[test]
    fn black_is_id_zero() {
        assert_eq!(super::Colour::by_id(0).name, "Black");
    }
}
