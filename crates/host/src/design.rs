//! Interactive design mode chooses missing sizes, keeping strict record decoding for edits.
use super::*;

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
            || self.turn.steps.len() >= 16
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
        self.turn.steps.push(target.clone());
        (self.notify)(&target, &self.turn)?;
        Ok(target)
    }
    fn table(&mut self, [x, y, h]: [f64; 3], metal: bool) -> Result<(), String> {
        let t = (h * 0.05).min(45.);
        let leg = (x.min(y) * 0.075).min(70.);
        let inset = leg * 0.75;
        let top = self.part(
            "table_top",
            "box",
            [x, y, t],
            [0., 0., h - t / 2.],
            "Wood surface",
            [0.46, 0.205, 0.072, 1.],
        )?;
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
                if metal { "Metal leg" } else { "Wood leg" },
                if metal {
                    [0.18, 0.21, 0.24, 1.]
                } else {
                    [0.32, 0.14, 0.05, 1.]
                },
            )?;
            if self.offset == 0. {
                let scene = &mut self.turn.staged.scene;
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
        )
    });
    let table = words.contains(&"table") && !words.contains(&"stand");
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
        "Design the requested object as an assembly of 1-10 solid parts. Infer practical real-world dimensions and short unique names for any unspecified values. Honor explicit measurements and last corrections. Return a JSON array of strings. Each string is exactly: shape id length width height centerX centerY centerZ. Use box, cylinder or ellipsoid as shape. All numbers are decimal millimeters. Z up, ground at z=0. Use underscores for names. A sphere uses ellipsoid. Example: [\"cylinder stem 20 20 200 0 0 100\",\"ellipsoid bulb 80 80 80 0 0 240\"]."
    } else {
        "Choose practical overall dimensions in millimeters. Keep user measurements, using the last correction. Infer any missing dimensions. Output exactly one JSON string inside an array. For a table output [\"table length width height\"], for a mobile phone stand output [\"stand width depth height\"]. Replace each dimension with a plain number. Example: [\"stand 90 100 140\"]."
    };
    let mut request = payload(&editor, prompt, seed);
    request["messages"][0]["content"] = json!(instructions);
    request["messages"][1]["content"] = json!(prompt);
    request["options"]["num_predict"] = json!(500);
    let mut reply = String::new();
    let result = tokio::time::timeout(
        Duration::from_secs(if kind.is_empty() { 60 } else { 8 }),
        provider.stream(request, |s| {
            if reply.len() + s.len() > 8192 {
                return Err("Reply too large".into());
            }
            reply.push_str(s);
            Ok(())
        }),
    )
    .await;
    let lines = match result {
        Ok(Ok(())) => serde_json::from_str::<Vec<String>>(&reply).unwrap_or_default(),
        _ if !kind.is_empty() => vec![],
        Ok(Err(e)) => return Err(e),
        _ => return Err("Local model timed out".into()),
    };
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
    let mut assembly = Assembly {
        turn: Turn::new(editor, prompt),
        notify: &mut preview,
        offset,
    };
    if !kind.is_empty() {
        let mut size = if table {
            [1600., 800., 750.]
        } else {
            [92., 105., 145.]
        };
        if let Some(line) = lines.first() {
            let w: Vec<_> = line.split_whitespace().collect();
            if w.len() == 4 && w[0] == kind {
                if let Ok(s) = dimensions(&w[1..]) {
                    if s.iter().all(|v| *v >= 10. && *v <= 10000.) {
                        size = s
                    }
                }
            }
        }
        for (axis, v) in measures(&lower).into_iter().enumerate() {
            if let Some(v) = v {
                size[axis] = v
            }
        }
        if table {
            assembly.table(size, lower.contains("metal") || lower.contains("steel"))?
        } else {
            assembly.stand(size)?
        }
    } else {
        if lines.is_empty() {
            return Err("No complete design received".into());
        }
        for line in lines {
            let w: Vec<_> = line.split_whitespace().collect();
            if w.len() != 8 {
                return Err(
                    "Could not interpret the design. Describe the desired shape or parts.".into(),
                );
            }
            assembly.part(
                w[1],
                w[0],
                dimensions(&w[2..5])?,
                dimensions(&w[5..])?,
                w[1],
                [0.38, 0.55, 0.63, 1.],
            )?;
        }
    }
    Ok(Some(assembly.finish()?))
}
