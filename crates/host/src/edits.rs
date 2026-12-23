use super::{record, Editor, Operation, Unit};
use crate::finish::{paint, surface};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerPatch {
    pub target: String,
    pub base_rev: u64,
    pub position: Option<[f64; 3]>,
    pub size: Option<[f64; 3]>,
    pub material: Option<String>,
    pub color: Option<[f32; 3]>,
    pub group: Option<bool>,
}
impl Editor {
    pub fn patch(&mut self, patch: LayerPatch) -> Result<(), String> {
        let LayerPatch {
            target,
            base_rev,
            position,
            size,
            material,
            color,
            group,
        } = patch;
        if self.scene.revision != base_rev {
            return Err("Scene changed. Reselect the layer.".into());
        }
        let part = self.scene.objects.get(&target).ok_or("Unknown layer")?;
        let mut work = self.clone();
        if let Some(size) = size {
            for (axis, value) in size.into_iter().enumerate() {
                if !value.is_finite() || value <= 0. || value > 100000. {
                    return Err("Invalid dimension".into());
                }
                if value != part.geometry.size_mm[axis] {
                    work.apply(record(
                        &work,
                        Operation::SetDimension {
                            target: target.clone(),
                            axis,
                            value,
                            unit: Unit::Mm,
                        },
                    ))?;
                }
            }
        }
        if let Some(pos) = position {
            let delta = [0, 1, 2].map(|i| pos[i] - part.transform[i]);
            let mut moving = std::collections::BTreeSet::from([target.clone()]);
            if group == Some(true) {
                for id in self.scene.topological_order()? {
                    let layer = &self.scene.objects[&id];
                    if layer.owner == part.owner
                        || layer.prerequisites.iter().any(|p| moving.contains(p))
                    {
                        moving.insert(id);
                    }
                }
            }
            for l in self
                .scene
                .objects
                .values()
                .filter(|l| moving.contains(&l.id))
            {
                if (0..3).any(|i| {
                    !(l.transform[i] + delta[i]).is_finite()
                        || (l.transform[i] + delta[i]).abs() > 100000.
                }) {
                    return Err("Invalid position".into());
                }
                work.apply(record(
                    &work,
                    Operation::Move {
                        target: l.id.clone(),
                        position: delta,
                        unit: Unit::Mm,
                    },
                ))?;
            }
        }
        if material.is_some() || color.is_some() {
            for item in
                self.scene.objects.values().filter(|item| {
                    item.id == target || group == Some(true) && item.owner == part.owner
                })
            {
                let (name, mut rgba) = match material.as_deref() {
                    Some("matte") => ("matte", [0.6, 0.7, 0.8, 1.]),
                    Some(m) => surface(m).ok_or("Unknown material")?,
                    None => (item.material.as_str(), item.rgba),
                };
                if let Some(c) = color {
                    rgba[..3].copy_from_slice(&c)
                }
                work.apply(record(
                    &work,
                    Operation::SetColor {
                        target: item.id.clone(),
                        rgba,
                    },
                ))?;
                work.scene.objects.get_mut(&item.id).unwrap().material = name.to_owned();
            }
        }
        if work.scene.revision == base_rev {
            return Err("Choose a change".into());
        }
        work.scene.validate()?;
        work.history = self.history.clone();
        work.history.push(self.scene.clone());
        if work.history.len() > 64 {
            work.history.remove(0);
        }
        work.collect_assets();
        *self = work;
        Ok(())
    }
}
pub(super) fn named<'a>(editor: &'a Editor, text: &str) -> Option<&'a str> {
    let words = format!(" {} ", text.replace(['_', '.', ',', '-'], " "));
    editor
        .scene
        .objects
        .keys()
        .filter(|id| words.contains(&format!(" {} ", id.replace(['_', '-'], " ").to_lowercase())))
        .max_by_key(|id| id.len())
        .map(String::as_str)
        .or_else(|| {
            [
                ("table", "table_top"),
                ("table", "top"),
                ("engine", "bed"),
                ("sofa", "sofa_seat"),
                ("window", "window_north"),
            ]
            .into_iter()
            .find_map(|(alias, id)| {
                (words.contains(&format!(" {alias} ")) && editor.scene.objects.contains_key(id))
                    .then_some(id)
            })
        })
}
pub(super) fn relative(editor: &Editor, text: &str, size: [f64; 3]) -> Option<(String, [f64; 3])> {
    for (phrase, axis, side) in [
        ("on top of", 2, 1.),
        ("above", 2, 1.),
        ("under", 2, -1.),
        ("next to", 0, 1.),
        ("beside", 0, 1.),
        ("to the left of", 0, -1.),
        ("to the right of", 0, 1.),
        ("in front of", 1, -1.),
        ("behind", 1, 1.),
        ("on", 2, 1.),
        ("near", 0, 1.),
    ] {
        let Some((_, name)) = text.rsplit_once(&format!(" {phrase} ")) else {
            continue;
        };
        let Some(id) = named(editor, name) else {
            continue;
        };
        let l = &editor.scene.objects[id];
        let mut center = l.transform;
        center[axis] += side
            * ((l.geometry.size_mm[axis] + size[axis]) / 2. + if axis == 2 { 0. } else { 100. });
        if axis != 2 {
            center[2] = size[2] / 2.;
        }
        return Some((id.to_string(), center));
    }
    None
}
pub(super) fn edit(
    editor: &Editor,
    text: &str,
    vals: [Option<f64>; 3],
) -> Result<Option<Editor>, String> {
    if text.starts_with("make a ") || text.starts_with("make an ") {
        return Ok(None);
    }
    if ![
        "make ", "change ", "update ", "paint ", "color ", "colour ", "resize ", "move ", "set ",
        "turn ", "conver ", "convert ", "replace ",
    ]
    .iter()
    .any(|s| text.starts_with(s))
    {
        return Ok(None);
    }
    let words: Vec<_> = text.split(|c: char| !c.is_alphanumeric()).collect();
    if words.contains(&"legs")
        || words.contains(&"everything")
        || text.contains("all objects")
        || text.contains("all layers")
    {
        let mut next = editor.clone();
        let mut count = 0;
        for part in editor.scene.objects.values().filter(|p| {
            !words.contains(&"legs")
                || p.id.starts_with("leg")
                || p.purpose.to_lowercase().contains(" leg")
        }) {
            let mut rgba = surface(text).map_or(part.rgba, |s| s.1);
            if let Some(c) = paint(text) {
                rgba[..3].copy_from_slice(&c)
            } else if surface(text).is_none() {
                return Err("Specify a finish or select a layer to move.".into());
            }
            next.apply(record(
                &next,
                Operation::SetColor {
                    target: part.id.clone(),
                    rgba,
                },
            ))?;
            let layer = next.scene.objects.get_mut(&part.id).unwrap();
            if let Some((m, _)) = surface(text) {
                layer.material = m.into();
                if words.contains(&"legs") {
                    layer.purpose = format!("{m} leg")
                }
            }
            count += 1;
        }
        if count == 0 {
            return Err("No matching layers to edit".into());
        }
        next.history = editor.history.clone();
        next.history.push(editor.scene.clone());
        if next.history.len() > 64 {
            next.history.remove(0);
        }
        next.collect_assets();
        return Ok(Some(next));
    }
    let subject = &text[..[
        " on ",
        " near ",
        " next to ",
        " beside ",
        " behind ",
        " above ",
        " under ",
        " to the ",
        " in front of ",
    ]
    .iter()
    .filter_map(|s| text.find(s))
    .min()
    .unwrap_or(text.len())];
    let Some(id) = named(editor, subject) else {
        if !editor.scene.objects.is_empty()
            && (!text.starts_with("make ") || text.starts_with("make the "))
        {
            return Err("Select a layer or specify an existing part to edit.".into());
        }
        return Ok(None);
    };
    let part = &editor.scene.objects[id];
    let color = paint(text);
    let material = surface(text).map(|(m, _)| m.to_string());
    let moving = text.starts_with("move ");
    let position = if moving {
        relative(editor, text, part.geometry.size_mm)
            .map(|p| p.1)
            .or_else(|| super::placement(text).map(|p| p.1))
    } else {
        None
    };
    let size = if !moving && vals.iter().any(Option::is_some) {
        Some([0, 1, 2].map(|i| vals[i].unwrap_or(part.geometry.size_mm[i])))
    } else {
        None
    };
    if color.is_none() && material.is_none() && size.is_none() && position.is_none() {
        return Err("Specify a finish, dimension or destination for this layer.".into());
    }
    let mut result = editor.clone();
    result.patch(LayerPatch {
        target: id.into(),
        base_rev: editor.scene.revision,
        position,
        size,
        material,
        color,
        group: Some(
            words.contains(&"engine")
                || text.contains("whole ")
                || text.contains("entire ")
                || words.contains(&"table") && !words.contains(&"top") && !words.contains(&"leg"),
        ),
    })?;
    Ok(Some(result))
}
