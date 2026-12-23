// Surface presets in linear RGB. Alpha is preserved independently of the mesh.
pub fn surface(text: &str) -> Option<(&'static str, [f32; 4])> {
    text.split(|c: char| !c.is_ascii_alphabetic())
        .rev()
        .find_map(|s| {
            Some(match s {
                "glass" | "transparent" => ("glass", [0.37, 0.78, 0.91, 0.31]),
                "metal" | "steel" | "aluminum" | "aluminium" => ("metal", [0.32, 0.39, 0.44, 1.]),
                "gold" | "brass" => ("brass", [0.84, 0.49, 0.12, 1.]),
                "oak" | "wood" | "wooden" | "timber" => ("wood", [0.46, 0.205, 0.072, 1.]),
                "leather" => ("leather", [0.28, 0.075, 0.025, 1.]),
                "cloth" | "fabric" | "linen" => ("fabric", [0.08, 0.28, 0.32, 1.]),
                "stone" | "concrete" => ("stone", [0.46, 0.48, 0.5, 1.]),
                "ceramic" | "porcelain" => ("ceramic", [0.8, 0.77, 0.65, 1.]),
                "plastic" => ("plastic", [0.24, 0.34, 0.55, 1.]),
                _ => return None,
            })
        })
}
pub fn paint(text: &str) -> Option<[f32; 3]> {
    text.split(|c: char| !c.is_ascii_alphabetic())
        .rev()
        .find_map(|s| {
            Some(match s {
                "red" => [0.78, 0.035, 0.03],
                "blue" => [0.035, 0.16, 0.78],
                "green" => [0.035, 0.49, 0.14],
                "white" => [0.92, 0.92, 0.92],
                "black" => [0.022, 0.024, 0.032],
                "yellow" => [0.95, 0.66, 0.025],
                "purple" => [0.4, 0.055, 0.68],
                "pink" => [0.88, 0.18, 0.39],
                "orange" => [0.95, 0.22, 0.025],
                "brown" => [0.32, 0.12, 0.04],
                "grey" | "gray" => [0.34, 0.35, 0.36],
                _ => return None,
            })
        })
}
