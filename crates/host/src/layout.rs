// Parametric interiors. Coordinates are millimetres with Z up and the floor at Z = 0.
use super::*;

fn length(token: &str) -> Option<f64> {
    match token {
        "one" => Some(1.),
        "two" => Some(2.),
        "three" => Some(3.),
        "four" => Some(4.),
        "five" => Some(5.),
        "six" => Some(6.),
        "seven" => Some(7.),
        "eight" => Some(8.),
        "nine" => Some(9.),
        "ten" => Some(10.),
        _ => token.parse().ok(),
    }
}
fn unit(s: &str) -> Option<f64> {
    match s {
        "mm" | "millimeters" | "millimetres" => Some(1.),
        "cm" => Some(10.),
        "m" | "meters" | "metres" | "meter" | "metre" => Some(1000.),
        "ft" | "feet" => Some(304.8),
        _ => None,
    }
}
fn extent(s: &str) -> Result<[f64; 2], String> {
    let mut spaced = String::new();
    let mut digit = false;
    for c in s.chars() {
        if digit && c.is_alphabetic() {
            spaced.push(' ')
        }
        if c == '×' || (c == 'x' && digit) {
            spaced.push_str(" x ")
        } else {
            spaced.push(c)
        }
        digit = c.is_ascii_digit()
    }
    let tokens: Vec<_> = spaced
        .split_whitespace()
        .map(|s| s.trim_end_matches([',', '.']))
        .collect();
    let mut dimensions = [5000., 4000.];
    for (i, word) in tokens.iter().enumerate() {
        if !matches!(*word, "by" | "x") || i == 0 || i + 1 >= tokens.len() {
            continue;
        }
        let left = unit(tokens[i - 1]);
        if left.is_some() && i < 2 {
            continue;
        }
        let Some(a) = length(tokens[i - 1 - usize::from(left.is_some())]) else {
            continue;
        };
        let Some(b) = length(tokens[i + 1]) else {
            continue;
        };
        let right = tokens.get(i + 2).and_then(|s| unit(s));
        let default = if a > 100. && b > 100. { 1. } else { 1000. };
        dimensions = [
            a * left.or(right).unwrap_or(default),
            b * right.or(left).unwrap_or(default),
        ];
    }
    if dimensions
        .iter()
        .any(|x| !x.is_finite() || *x < 1400. || *x > 50000.)
    {
        return Err("Room sides must be between 1.4 and 50 metres".into());
    }
    Ok(dimensions)
}

impl<F: FnMut(&str, &Turn) -> Result<(), String>> Assembly<'_, F> {
    fn interior(
        &mut self,
        name: &str,
        size: [f64; 3],
        center: [f64; 3],
        finish: &str,
        parent: &str,
    ) -> Result<String, String> {
        let kind = if name == "vase" || name.starts_with("petal") || name.contains("cushion") {
            "ellipsoid"
        } else if name.contains("stem") || name == "vase_neck" {
            "cylinder"
        } else {
            "box"
        };
        let id = self.part(
            name,
            kind,
            size,
            center,
            &format!("{finish} {}", name.replace('_', " ")),
            [0.46, 0.5, 0.52, 1.],
        )?;
        if !parent.is_empty() {
            let layer = self.turn.staged.scene.objects.get_mut(&id).unwrap();
            layer.prerequisites.push(parent.into());
            layer.spatial_binding = Some(format!("Placed relative to {parent}"));
            layer.owner = if matches!(name, "sofa_seat" | "vase") {
                id.clone()
            } else {
                parent.to_string()
            };
            layer.parent = Some(parent.into());
        }
        Ok(id)
    }
    pub(super) fn furnish(&mut self, text: &str, shell: bool) -> Result<(), String> {
        self.furnishing = true;
        let (x, y, floor) = if shell {
            let [x, y] = extent(text)?;
            let floor = self.interior("floor", [x, y, 100.], [0., 0., -50.], "oak", "")?;
            let windows = text.contains("window");
            let two = ["two", "both", "2 side", "2 window", "opposite", "windows"]
                .iter()
                .any(|s| text.contains(s));
            for (side, vertical, sign) in [
                ("north", false, 1.),
                ("east", true, 1.),
                ("south", false, -1.),
                ("west", true, -1.),
            ] {
                let span = if vertical { y } else { x };
                let depth = if vertical { x } else { y };
                let mut panel = |name: String,
                                 length: f64,
                                 offset: f64,
                                 z: f64,
                                 h: f64,
                                 finish: &str|
                 -> Result<(), String> {
                    let thickness = if finish == "glass" { 18. } else { 100. };
                    let fixed = sign * (depth / 2. + 50.);
                    let (size, pos) = if vertical {
                        ([thickness, length, h], [fixed, offset, z])
                    } else {
                        ([length, thickness, h], [offset, fixed, z])
                    };
                    self.interior(&name, size, pos, finish, &floor)?;
                    Ok(())
                };
                let glazed = windows
                    && (side == "north"
                        || two
                            && side
                                == if text.contains("opposite") {
                                    "south"
                                } else {
                                    "east"
                                });
                if !glazed {
                    panel(
                        format!("wall_{side}"),
                        span,
                        0.,
                        1350.,
                        2700.,
                        "white stone",
                    )?;
                    continue;
                }
                let opening = (span * 0.45).min(2100.);
                let wing = (span - opening) / 2.;
                for (n, dir) in [("left", -1.), ("right", 1.)] {
                    panel(
                        format!("wall_{side}_{n}"),
                        wing,
                        dir * (opening + wing) / 2.,
                        1350.,
                        2700.,
                        "white stone",
                    )?;
                }
                panel(
                    format!("sill_{side}"),
                    opening,
                    0.,
                    425.,
                    850.,
                    "white stone",
                )?;
                panel(
                    format!("lintel_{side}"),
                    opening,
                    0.,
                    2475.,
                    450.,
                    "white stone",
                )?;
                panel(format!("window_{side}"), opening, 0., 1550., 1400., "glass")?;
            }
            (x, y, floor)
        } else {
            let l = self
                .turn
                .staged
                .scene
                .objects
                .get("floor")
                .ok_or("Choose a room")?;
            (
                l.geometry.size_mm[0],
                l.geometry.size_mm[1],
                "floor".to_string(),
            )
        };
        if text.contains("sofa") || text.contains("couch") {
            let w = (if text.contains("small") {
                1350_f64
            } else if text.contains("large") {
                2350.
            } else {
                1800.
            })
            .min(x * 0.75);
            let sx = if text.contains("right corner") {
                x / 2. - w / 2. - 70.
            } else {
                -x / 2. + w / 2. + 70.
            };
            let sy = -y / 2. + 475.;
            let finish = if text.contains("leather") {
                "leather"
            } else {
                "fabric"
            };
            let style = format!(
                "{} {}",
                text.split_whitespace()
                    .find(|s| paint(s).is_some())
                    .unwrap_or(""),
                finish
            );
            let seat =
                self.interior("sofa_seat", [w, 800., 360.], [sx, sy, 180.], &style, &floor)?;
            self.interior(
                "sofa_back",
                [w, 150., 520.],
                [sx, sy - 325., 620.],
                &style,
                &seat,
            )?;
            for (i, sign) in [-1., 1.].iter().enumerate() {
                self.interior(
                    &format!("sofa_arm_{i}"),
                    [130., 650., 240.],
                    [sx + sign * (w / 2. - 65.), sy + 75., 480.],
                    &style,
                    &seat,
                )?;
                self.interior(
                    &format!("sofa_cushion_{i}"),
                    [(w - 270.) / 2., 645., 175.],
                    [sx + sign * (w - 270.) / 4., sy + 75., 400.],
                    &style,
                    &seat,
                )?;
            }
        }
        let ty = y / 2. - 480.;
        let mut support = floor.clone();
        let mut z = 0.;
        let vase_on_table =
            !shell && text.contains(" on ") && text.contains("vase") && text.contains("table");
        if text.contains("table") && !vase_on_table {
            let start = self.turn.steps.len();
            self.origin[1] = ty;
            let mut size = [x.min(1200.), 690., 740.];
            if let Some((_, tail)) = text.split_once("table") {
                for (axis, value) in measures(tail).into_iter().enumerate() {
                    if let Some(value) = value {
                        size[axis] = value
                    }
                }
            }
            self.table(size, text.contains("metal"))?;
            self.origin[1] = 0.;
            support = self.turn.steps[start].clone();
            // Table parts are generated in the local placement frame.
            let top = self.turn.staged.scene.objects.get_mut(&support).unwrap();
            top.prerequisites.push(floor.clone());
            top.spatial_binding = Some("Placed along the north wall".into());
            z = size[2];
        }
        if text.contains("vase") || text.contains("flowerwash") || text.contains("flower wash") {
            let (vx, vy) = if vase_on_table {
                let l = self
                    .turn
                    .staged
                    .scene
                    .objects
                    .get("table_top")
                    .ok_or("No table top found")?;
                z = l.transform[2] + l.geometry.size_mm[2] / 2.;
                support = l.id.clone();
                (l.transform[0], l.transform[1])
            } else {
                (0., ty)
            };
            let vase = self.interior(
                "vase",
                [170., 170., 235.],
                [vx, vy, z + 117.5],
                "ceramic",
                &support,
            )?;
            self.interior(
                "vase_neck",
                [70., 70., 75.],
                [vx, vy, z + 235.],
                "ceramic",
                &vase,
            )?;
            self.interior("stem", [7., 7., 180.], [vx, vy, z + 340.], "green", &vase)?;
            for i in 0..5 {
                let a = std::f64::consts::TAU * i as f64 / 5.;
                self.interior(
                    &format!("petal_{i}"),
                    [54., 54., 42.],
                    [vx + 34. * a.cos(), vy + 34. * a.sin(), z + 430.],
                    "pink",
                    &vase,
                )?;
            }
        }
        Ok(())
    }
}
