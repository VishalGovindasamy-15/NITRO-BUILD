//! Interactive design mode chooses missing sizes, keeping strict record decoding for edits.
use super::*;
#[path = "engine.rs"]
mod engine;
#[path = "layout.rs"]
mod layout;
use crate::finish::{paint, surface};

fn measures(text: &str) -> [Option<f64>; 3] {
    let normalized = text
        .replace("one and a half", "1.5")
        .replace("one and one half", "1.5")
        .replace("1 and a half", "1.5");
    let words: Vec<_> = normalized
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|s| s.trim_end_matches('.'))
        .collect();
    let mut values = [None; 3];
    let mut axis = 0;
    for (i, w) in words.iter().enumerate() {
        match *w {
            "width" | "depth" => axis = 1,
            "height" => axis = 2,
            "length" => axis = 0,
            _ => {}
        }
        let split = w.find(char::is_alphabetic).unwrap_or(w.len());
        let (number, suffix) = w.split_at(split);
        let number = if number.is_empty() { *w } else { number };
        let value = match number {
            "one" => 1.,
            "two" => 2.,
            "three" => 3.,
            "four" => 4.,
            "five" => 5.,
            "six" => 6.,
            "seven" => 7.,
            "eight" => 8.,
            "nine" => 9.,
            "ten" => 10.,
            _ => match number.parse::<f64>() {
                Ok(v) => v,
                Err(_) => continue,
            },
        };
        let attached = split > 0 && !suffix.is_empty();
        let unit = if attached {
            suffix
        } else {
            words.get(i + 1).copied().unwrap_or("")
        };
        let scale = match unit {
            "mm" | "millimeters" | "millimetres" => 1.,
            "cm" | "centimetres" | "centimeters" => 10.,
            "m" | "meter" | "metre" | "meters" | "metres" => 1000.,
            "inch" | "inches" | "in" => 25.4,
            "ft" | "feet" => 304.8,
            _ => continue,
        };
        match words
            .get(i + if attached { 1 } else { 2 })
            .copied()
            .unwrap_or("")
        {
            "wide" | "deep" => axis = 1,
            "high" | "tall" => axis = 2,
            "long" => axis = 0,
            _ => {}
        }
        values[axis] = Some(value * scale);
    }
    values
}

struct Assembly<'a, F> {
    turn: Turn,
    notify: &'a mut F,
    offset: f64,
    origin: [f64; 3],
    anchor: Option<String>,
    furnishing: bool,
}
impl<F: FnMut(&str, &Turn) -> Result<(), String>> Assembly<'_, F> {
    fn part(
        &mut self,
        id: &str,
        kind: &str,
        size: [f64; 3],
        mut pos: [f64; 3],
        purpose: &str,
        rgba: [f32; 4],
    ) -> Result<String, String> {
        if id.is_empty()
            || id.len() > 64
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            || self.turn.steps.len() >= 48
            || !size
                .iter()
                .all(|v| v.is_finite() && *v > 0. && *v <= 100000.)
            || !pos.iter().all(|v| v.is_finite() && v.abs() <= 100000.)
        {
            return Err("Invalid part dimensions or name".into());
        }
        let editor = &mut self.turn.staged;
        let mut target = id.to_owned();
        let mut n = 2;
        while editor.scene.objects.contains_key(&target) {
            target = format!("{id}_{n}");
            n += 1
        }
        let unit = Unit::Mm;
        let (purpose, detail) = purpose.split_once("|").unwrap_or((purpose, ""));
        let tag = purpose.to_lowercase();
        let (material, mut rgba) = surface(&tag).unwrap_or(("matte", rgba));
        if let Some(color) = paint(&tag) {
            rgba[..3].copy_from_slice(&color)
        }
        let purpose = purpose.to_string();
        let op = match kind {
            "box" => Operation::CreateBox {
                target: target.clone(),
                size,
                unit,
                purpose,
            },
            "cylinder" => Operation::CreateCylinder {
                target: target.clone(),
                size,
                unit,
                purpose,
            },
            "ellipsoid" => Operation::CreateEllipsoid {
                target: target.clone(),
                size,
                unit,
                purpose,
            },
            _ => return Err("Unsupported shape".into()),
        };
        pos[0] += self.offset;
        if self.turn.steps.is_empty() && !self.furnishing {
            if let Some((id, p)) = edits::relative(&self.turn.original, &self.turn.prompt, size) {
                self.origin = [0, 1, 2].map(|i| p[i] - pos[i]);
                self.anchor = Some(id);
            } else if let Some((_, p)) = placement(&self.turn.prompt) {
                self.origin = [0, 1, 2].map(|i| p[i] - pos[i]);
            }
        }
        pos = [0, 1, 2].map(|i| pos[i] + self.origin[i]);
        for action in [
            op,
            Operation::Move {
                target: target.clone(),
                position: pos,
                unit,
            },
            Operation::SetColor {
                target: target.clone(),
                rgba,
            },
        ] {
            editor.apply(record(editor, action))?;
        }
        let part = editor.scene.objects.get_mut(&target).unwrap();
        if let Some(anchor) = &self.anchor {
            part.prerequisites.push(anchor.clone());
            part.spatial_binding = Some(format!("Placed relative to {anchor}"));
        }
        part.material = material.to_string();
        part.detail = detail.into();
        if let Some(first) = self.turn.steps.first() {
            part.owner = first.clone();
        }
        self.turn.steps.push(target.clone());
        (self.notify)(&target, &self.turn)?;
        Ok(target)
    }
    fn table(&mut self, [x, y, h]: [f64; 3], metal: bool) -> Result<(), String> {
        let t = (h * 0.05).min(45.);
        let leg = (x.min(y) * 0.075).min(70.);
        let inset = leg * 0.75;
        let desc = self.turn.prompt.split(" with ").next().unwrap_or_default();
        let prompt = &self.turn.prompt;
        let desc = if prompt.contains("glass table")
            || prompt.contains("glass top")
            || prompt.contains("table with glass surface")
        {
            "glass"
        } else {
            desc
        };
        let top_surface = surface(desc)
            .or_else(|| {
                prompt.split_once(" with ").and_then(|(_, suffix)| {
                    let mut words = suffix.split_whitespace();
                    let finish = surface(words.next()?);
                    if words.next().is_none() {
                        finish
                    } else {
                        None
                    }
                })
            })
            .map_or("Wood", |s| s.0);
        let explicit = prompt
            .split_once(" with ")
            .and_then(|(_, rest)| rest.split_once("leg"))
            .and_then(|(before, _)| surface(before));
        let legs = explicit.map_or_else(
            || {
                if metal && top_surface != "metal" {
                    "metal"
                } else if prompt.contains("glass top") || prompt.contains("glass tabletop") {
                    "wood"
                } else {
                    top_surface
                }
            },
            |s| s.0,
        );
        let leg_label = match legs {
            "metal" => "Metal leg".into(),
            "wood" | "Wood" => "Wood leg".into(),
            other => format!("{other} leg"),
        };
        let mut purpose = format!("{top_surface} surface");
        if let Some(color) = desc.split_whitespace().find(|w| paint(w).is_some()) {
            purpose.push(' ');
            purpose.push_str(color);
        }
        let top = self.part(
            "table_top",
            "box",
            [x, y, t],
            [0., 0., h - t / 2.],
            &purpose,
            [0.46, 0.205, 0.072, 1.],
        )?;
        self.turn.staged.scene.objects.get_mut(&top).unwrap().owner = top.clone();
        for i in 0..4 {
            let a = if i % 2 == 0 { -1 } else { 1 };
            let b = if i < 2 { -1 } else { 1 };
            let id = self.part(
                &format!("leg_{}", i + 1),
                "box",
                [leg, leg, h - t],
                [
                    a as f64 * (x / 2. - inset - leg / 2.),
                    b as f64 * (y / 2. - inset - leg / 2.),
                    (h - t) / 2.,
                ],
                &leg_label,
                if metal {
                    [0.18, 0.21, 0.24, 1.]
                } else {
                    [0.32, 0.14, 0.05, 1.]
                },
            )?;
            {
                let scene = &mut self.turn.staged.scene;
                scene.objects.get_mut(&id).unwrap().owner = top.clone();
                scene
                    .objects
                    .get_mut(&id)
                    .unwrap()
                    .prerequisites
                    .push(top.clone());
                for (axis, side) in [(0, a), (1, b)] {
                    scene.rules.push(nitro_domain::SupportRule {
                        driver: top.clone(),
                        target: id.clone(),
                        axis,
                        side,
                        inset_mm: inset,
                        support_width_mm: leg,
                    });
                }
            }
        }
        Ok(())
    }
    fn stand(&mut self, [x, y, h]: [f64; 3]) -> Result<(), String> {
        let t = x.min(y).min(h) * 0.08;
        let metal = [0.21, 0.29, 0.36, 1.];
        self.part(
            "base",
            "box",
            [x, y, t],
            [0., 0., t / 2.],
            "Stand base",
            metal,
        )?;
        self.part(
            "backrest",
            "box",
            [x * 0.85, t, h - t],
            [0., 0., (h + t) / 2.],
            "Phone back support",
            metal,
        )?;
        for (i, sign) in [-1., 1.].iter().enumerate() {
            let cx = sign * x * 0.29;
            self.part(
                &format!("shelf_{i}"),
                "box",
                [x * 0.25, y * 0.30, t],
                [cx, -y * 0.15 - t / 2., h * 0.25],
                "Charging cable clearance",
                metal,
            )?;
            self.part(
                &format!("lip_{i}"),
                "box",
                [x * 0.25, t, 2. * t],
                [cx, -y * 0.3, h * 0.25 + 1.5 * t],
                "Phone retaining lip",
                [0.025, 0.05, 0.06, 1.],
            )?;
        }
        Ok(())
    }
    fn finish(mut self) -> Result<Editor, String> {
        let editor = &mut self.turn.staged;
        editor.scene.validate()?;
        editor.history = self.turn.original.history;
        editor.history.push(self.turn.original.scene);
        if editor.history.len() > 64 {
            editor.history.remove(0);
        }
        editor.collect_assets();
        Ok(self.turn.staged)
    }
}
fn dimensions(s: &[&str]) -> Result<[f64; 3], String> {
    let parse = |i: usize| {
        s[i].parse::<f64>()
            .map_err(|_| "Expected numeric dimensions")
    };
    Ok([parse(0)?, parse(1)?, parse(2)?])
}

pub async fn interactive(
    provider: &impl Provider,
    editor: Editor,
    prompt: &str,
    seed: u32,
    mut preview: impl FnMut(&str, &Turn) -> Result<(), String> + Send,
) -> Result<Option<Editor>, String> {
    let lower = prompt.trim().to_lowercase();
    if lower.is_empty() || lower.len() > 1024 {
        return Err("Invalid request".into());
    }
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if let Some(edited) = edits::edit(&editor, &lower, measures(&lower))? {
        return Ok(Some(edited));
    }
    let smoke = words.contains(&"smoke");
    let engine = lower.contains("steam engine") || lower.contains("steam-engine");
    if (engine || smoke) && !lower.starts_with("move ") {
        let existing = editor
            .scene
            .objects
            .keys()
            .any(|k| k.starts_with("chimney") || k.starts_with("exhaust_pipe"));
        let build = engine
            && (!smoke || !existing || lower.starts_with("create ") || lower.starts_with("build "));
        let offset = if editor.scene.objects.is_empty() {
            0.
        } else {
            editor
                .scene
                .objects
                .values()
                .map(|l| l.transform[0] + l.geometry.size_mm[0] / 2.)
                .fold(0., f64::max)
                + 950.
        };
        let mut a = Assembly {
            turn: Turn::new(editor, prompt),
            notify: &mut preview,
            offset,
            origin: [0.; 3],
            anchor: None,
            furnishing: false,
        };
        if build {
            a.engine(smoke)?;
        } else {
            let stack = edits::named(&a.turn.original, &lower)
                .filter(|id| id.starts_with("chimney") || id.starts_with("exhaust_pipe"))
                .map(str::to_string);
            a.plume(stack)?;
        }
        return Ok(Some(a.finish()?));
    }
    let shell = words.contains(&"room")
        && !lower.starts_with("move ")
        && (!editor.scene.objects.contains_key("floor") || lower.starts_with("create "));
    if shell
        || editor.scene.objects.contains_key("floor")
            && ["add ", "place ", "put ", "build ", "create "]
                .iter()
                .any(|s| lower.starts_with(s))
            && ["sofa", "couch", "vase", "flowerwash", "table"]
                .iter()
                .any(|s| lower.contains(s))
    {
        let mut assembly = Assembly {
            turn: Turn::new(editor, prompt),
            notify: &mut preview,
            offset: 0.,
            origin: [0.; 3],
            anchor: None,
            furnishing: false,
        };
        assembly.furnish(&lower, shell)?;
        return Ok(Some(assembly.finish()?));
    }
    let create = words.iter().take(5).any(|w| {
        matches!(
            *w,
            "create"
                | "model"
                | "make"
                | "build"
                | "draw"
                | "design"
                | "generate"
                | "add"
                | "construct"
                | "place"
                | "put"
        )
    });
    let end = [
        " on ",
        " next to ",
        " near ",
        " above ",
        " beside ",
        " under ",
        " behind ",
        " in front of ",
    ]
    .iter()
    .filter_map(|phrase| lower.find(phrase))
    .min()
    .unwrap_or(lower.len());
    let table = lower[..end]
        .split_whitespace()
        .any(|s| s.trim_end_matches([',', '.']) == "table")
        && !words.contains(&"stand");
    let stand = words.contains(&"stand")
        && words
            .iter()
            .any(|w| matches!(*w, "phone" | "mobile" | "smartphone" | "cellphone"));
    let named = words.iter().any(|s| matches!(*s, "named" | "called"));
    let numeric = lower.chars().any(|c| c.is_ascii_digit());
    if !create && !table && !stand
        || lower.starts_with("make it ")
        || (!table
            && !stand
            && numeric
            && (named || lower.contains(" by ") && lower.contains(" and ")))
    {
        return run(provider, editor, prompt, seed, preview).await;
    }
    let kind = if table {
        "table"
    } else if stand {
        "stand"
    } else {
        ""
    };
    let instructions = if kind.is_empty() {
        "Design the requested object as a coherent assembly. Prefer 3-8 essential parts for simple objects. Use up to 32 when the request needs finer detail. Use enough separate components to show meaningful mechanical and structural detail, aligned joints and correct contact points. Infer practical real-world dimensions and short unique names for any unspecified values. Honor explicit measurements and last corrections. Return a JSON array of strings. Each string is: shape id length width height centerX centerY centerZ material color. Choose wood, glass, brass, metal, fabric, stone, ceramic or plastic and an appropriate color word. Shapes: box, rounded, cylinder (vertical), shaft_x, shaft_y, cone, torus (horizontal ring), ellipsoid, wheel (spokes, axis Y), gear24 or gear36 (axis Y, outside diameter along X and Z). All numbers are decimal millimeters. Z up, ground at z=0. Use underscores for names. Use only the listed shape keys. Spheres and domes use ellipsoid, pipes use cylinder or shaft_x or shaft_y. Example: [\"cylinder stem 20 20 200 0 0 100 metal grey\",\"ellipsoid bulb 80 80 80 0 0 240 glass white\"]."
    } else {
        "Choose practical overall dimensions in millimeters. Keep user measurements, using the last correction. Infer any missing dimensions. Output exactly one JSON string inside an array. For a table output [\"table length width height\"], for a mobile phone stand output [\"stand width depth height\"]. Replace each dimension with a plain number. Example: [\"stand 90 100 140\"]."
    };
    let mut request = payload(&editor, prompt, seed);
    request["messages"][0]["content"] = json!(guidance(instructions, kind.is_empty()));
    request["format"]["maxItems"] = json!(if kind.is_empty() { 32 } else { 1 });
    request["options"]["num_ctx"] = json!(4096);
    if kind.is_empty() {
        request["format"]["items"]["pattern"]=json!("^(box|rounded|cylinder|shaft_x|shaft_y|cone|torus|ellipsoid|wheel|gear24|gear36) [a-zA-Z0-9_-]+( -?[0-9]+([.][0-9]+)?){6}( [a-zA-Z]+){0,2}$");
        let mut parts: Vec<_> = editor.scene.objects.values().collect();
        let anchor = edits::relative(&editor, &lower, [1.; 3]).map(|p| p.0);
        parts.sort_by_key(|l| !(anchor.as_ref() == Some(&l.id) || lower.contains(&l.id)));
        let context: Vec<_> = parts
            .iter()
            .take(32)
            .map(|p| {
                json!([
                    p.id,
                    p.owner,
                    p.geometry.recipe,
                    p.geometry.size_mm,
                    p.transform,
                    p.material
                ])
            })
            .collect();
        let scene_request = json!({"request":prompt,"existing_id_owner_shape_size_center_material":context,"support":anchor});
        request["messages"][1]["content"] = Value::String(scene_request.to_string());
    } else {
        request["messages"][1]["content"] = json!(prompt);
    }
    request["options"]["num_predict"] = json!(if kind.is_empty() { 1800 } else { 500 });
    let offset = if editor.scene.objects.is_empty() {
        0.
    } else {
        editor
            .scene
            .objects
            .values()
            .map(|l| l.transform[0] + l.geometry.size_mm[0] / 2.)
            .fold(0., f64::max)
            + if table { 1100. } else { 250. }
    };
    let support = edits::relative(&editor, &lower, [1.; 3]).map(|p| p.0);
    let mut assembly = Assembly {
        turn: Turn::new(editor, prompt),
        notify: &mut preview,
        offset,
        origin: [0.; 3],
        anchor: None,
        furnishing: false,
    };
    let mut reply = String::new();
    let mut emitted = 0;
    tokio::time::timeout(
        Duration::from_secs(60),
        provider.stream(request, |fragment| {
            reply.push_str(fragment);
            if reply.len() > 8192 {
                return Err("Reply too large".into());
            }
            let input = reply.trim_start();
            if input.is_empty() {
                return Ok(());
            }
            let mut tail = input
                .strip_prefix('[')
                .ok_or("Expected a JSON array")?
                .trim_start();
            let mut index = 0;
            while !tail.is_empty() && !tail.starts_with(']') {
                let mut strings = serde_json::Deserializer::from_str(tail).into_iter::<String>();
                let line = match strings.next() {
                    Some(Ok(line)) => line,
                    Some(Err(e)) if e.is_eof() => break,
                    _ => return Err("Invalid part record".into()),
                };
                if index == emitted {
                    let w: Vec<_> = line.split_whitespace().collect();
                    if kind.is_empty() {
                        if !(8..=10).contains(&w.len()) || index >= 32 {
                            return Err(
                                "Expected a shape, name, size, center and optional finish".into()
                            );
                        }
                        let mut description = format!("{} {}", w[1], w[8..].join(" "));
                        if surface(&description).is_none() {
                            if let Some((m, _)) = surface(&lower) {
                                description.push_str(&format!(" {m}"))
                            }
                        }
                        if paint(&description).is_none() {
                            if let Some(color) =
                                lower.split_whitespace().find(|w| paint(w).is_some())
                            {
                                description.push_str(&format!(" {color}"))
                            }
                        }
                        if let Some(anchor) = &support {
                            let original = &assembly.turn.original.scene.objects;
                            let owner = &original[anchor].owner;
                            let name = w[1].to_ascii_lowercase();
                            if original.values().any(|p| {
                                &p.owner == owner
                                    && (p.id.eq_ignore_ascii_case(&name)
                                        || p.id
                                            .strip_prefix(&name)
                                            .is_some_and(|suffix| suffix.starts_with('_')))
                            }) {
                                return Err(
                                    "The model tried to rebuild the support. No changes applied."
                                        .into(),
                                );
                            }
                        }
                        if description.contains('|') {
                            return Err("Invalid finish".into());
                        }
                        let shape = match w[0] {
                            "rounded" => {
                                description.push_str("|rounded");
                                "box"
                            }
                            "cone" | "torus" | "shaft_x" | "shaft_y" | "wheel" | "gear24"
                            | "gear36" => {
                                description.push('|');
                                description.push_str(&w[0].replace('_', "-"));
                                "cylinder"
                            }
                            shape => shape,
                        };
                        assembly.part(
                            w[1],
                            shape,
                            dimensions(&w[2..5])?,
                            dimensions(&w[5..8])?,
                            &description,
                            [0.38, 0.55, 0.63, 1.],
                        )?;
                    } else {
                        if index != 0 || w.len() != 4 || w[0] != kind {
                            return Err("Invalid assembly dimensions".into());
                        }
                        let mut size = dimensions(&w[1..])?;
                        if !size
                            .iter()
                            .all(|v| v.is_finite() && *v >= 10. && *v <= 10000.)
                        {
                            return Err("Invalid assembly dimensions".into());
                        }
                        for (axis, v) in measures(&lower).into_iter().enumerate() {
                            if let Some(v) = v {
                                size[axis] = v
                            }
                        }
                        if table {
                            assembly
                                .table(size, lower.contains("metal") || lower.contains("steel"))?
                        } else {
                            assembly.stand(size)?
                        }
                    }
                    emitted += 1;
                }
                index += 1;
                tail = tail[strings.byte_offset()..].trim_start();
                if tail.is_empty() || tail.starts_with(']') {
                    break;
                }
                tail = tail
                    .strip_prefix(',')
                    .ok_or("Missing part separator")?
                    .trim_start();
            }
            Ok(())
        }),
    )
    .await
    .map_err(|_| "Model timed out")??;
    let all: Vec<String> = serde_json::from_str(&reply).map_err(|_| "Incomplete design")?;
    if emitted == 0 || all.len() != emitted {
        return Err("No complete design received".into());
    }
    Ok(Some(assembly.finish()?))
}

// An explicitly provisional local solid while the first provider record is in flight.
// Never returned as a terminal design. Final measurements still go through the full interpreter.
pub fn quick_preview(editor: &Editor, text: &str) -> Option<Editor> {
    let lower = text.to_lowercase();
    if edits::relative(editor, &lower, [1.; 3]).is_some()
        || lower.contains("smoke")
        || lower.contains("steam engine")
        || lower.contains("legs to ")
        || lower.starts_with("make the ")
    {
        return None;
    }
    let w: Vec<_> = lower.split_whitespace().take(24).collect();
    if !matches!(
        w.first(),
        Some(&("create" | "add" | "model" | "make" | "build" | "design" | "draw"))
    ) {
        return None;
    }
    let index = w.iter().take(6).position(|s| {
        matches!(
            *s,
            "box" | "cube" | "sphere" | "ellipsoid" | "cylinder" | "table" | "stand"
        )
    })?;
    let shape = w[index];
    let mut a = Assembly {
        turn: Turn::new(editor.clone(), text),
        notify: &mut |_: &str, _: &Turn| Ok(()),
        offset: 0.,
        origin: [0.; 3],
        anchor: None,
        furnishing: false,
    };
    let (kind, default, size) = match shape {
        "table" => (
            "box",
            "table_top",
            [measures(&lower)[0].unwrap_or(1600.), 800., 38.],
        ),
        "stand" => ("box", "base", [92., 105., 8.]),
        "sphere" | "ellipsoid" => ("ellipsoid", "sphere", [100.; 3]),
        "cylinder" => ("cylinder", "cylinder", [80., 80., 160.]),
        _ => ("box", "box", [100.; 3]),
    };
    let mut size = size;
    if shape == "box" {
        for dims in w.windows(6) {
            if dims[1] == "by" && dims[3] == "by" {
                let scale = match dims[5].trim_end_matches([',', '.']) {
                    "mm" => 1.,
                    "cm" => 10.,
                    "m" => 1000.,
                    "in" => 25.4,
                    _ => continue,
                };
                size = [dims[0], dims[2], dims[4]]
                    .map(|x| x.parse::<f64>().unwrap_or(f64::NAN) * scale);
                break;
            }
        }
    }
    let id = w
        .windows(2)
        .find(|a| a[0] == "named" || a[0] == "called")
        .map_or(default, |v| v[1]);
    let z = if shape == "table" {
        750. - size[2] / 2.
    } else {
        size[2] / 2.
    };
    a.part(
        id,
        kind,
        size,
        [0., 0., z],
        &format!("Provisional {}", surface(&lower).map_or("solid", |s| s.0)),
        [0.34, 0.48, 0.52, 1.],
    )
    .ok()?;
    a.finish().ok()
}
