//! Typed, versioned scenes. Hierarchy and dependency order are distinct graphs.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandSeed {
    pub intent: String,
    pub selected: Option<String>,
    pub input_revision: u64,
    pub normalized_mm: BTreeMap<String, f64>,
    pub confidence: f64,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometrySeed {
    pub version: u32,
    pub recipe: String,
    pub size_mm: [f64; 3],
    pub origin_mm: [f64; 3],
    pub unit: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub id: String,
    pub parent: Option<String>,
    pub purpose: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub material: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    pub owner: String,
    pub owned_properties: BTreeSet<String>,
    pub prerequisites: Vec<String>,
    pub locked: bool,
    pub geometry: GeometrySeed,
    pub transform: [f64; 3],
    pub rgba: [f32; 4],
    pub mesh_hash: String,
    pub validation: Vec<String>,
    pub spatial_binding: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupportRule {
    pub driver: String,
    pub target: String,
    pub axis: usize,
    pub side: i8,
    pub inset_mm: f64,
    pub support_width_mm: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub schema: u32,
    pub project: String,
    pub revision: u64,
    pub objects: BTreeMap<String, Layer>,
    pub rules: Vec<SupportRule>,
    pub commands: Vec<CommandSeed>,
}
#[derive(Clone, Debug)]
pub enum Edit {
    Dimension {
        target: String,
        axis: usize,
        value: f64,
    },
    Color {
        target: String,
        rgba: [f32; 4],
    },
    Transform {
        target: String,
        position: [f64; 3],
    },
}
#[derive(Debug, Serialize)]
pub struct Trace {
    pub revision: u64,
    pub changed: Vec<String>,
    pub rebuilt: Vec<String>,
}

impl Scene {
    pub fn topological_order(&self) -> Result<Vec<String>, String> {
        let mut incoming: BTreeMap<String, BTreeSet<String>> = self
            .objects
            .iter()
            .map(|(id, l)| (id.clone(), l.prerequisites.iter().cloned().collect()))
            .collect();
        for rule in &self.rules {
            incoming
                .get_mut(&rule.target)
                .ok_or("orphan rule target")?
                .insert(rule.driver.clone());
        }
        if incoming
            .values()
            .flatten()
            .any(|id| !self.objects.contains_key(id))
        {
            return Err("orphan prerequisite".into());
        }
        let mut order = Vec::new();
        while !incoming.is_empty() {
            let id = incoming
                .iter()
                .find(|(_, deps)| deps.is_empty())
                .map(|(id, _)| id.clone())
                .ok_or("dependency cycle")?;
            incoming.remove(&id);
            for deps in incoming.values_mut() {
                deps.remove(&id);
            }
            order.push(id);
        }
        Ok(order)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1 || self.project.is_empty() || self.objects.len() > 10000 {
            return Err("invalid scene header or object limit".into());
        }
        self.topological_order()?;
        for (id, layer) in &self.objects {
            if layer
                .owned_properties
                .iter()
                .any(|p| !["dimensions", "material", "transform"].contains(&p.as_str()))
            {
                return Err("unknown owned property".into());
            }
            if id.is_empty()
                || id != &layer.id
                || layer.owner.is_empty()
                || layer.purpose.is_empty()
                || layer.geometry.version != 1
                || !matches!(
                    layer.geometry.recipe.as_str(),
                    "box" | "cylinder" | "ellipsoid"
                )
                || layer.geometry.unit != "mm"
                || layer.mesh_hash.is_empty()
            {
                return Err("invalid layer metadata".into());
            }
            if layer
                .geometry
                .size_mm
                .iter()
                .any(|v| !v.is_finite() || *v <= 0.)
                || layer
                    .transform
                    .iter()
                    .chain(layer.geometry.origin_mm.iter())
                    .any(|v| !v.is_finite())
                || layer
                    .rgba
                    .iter()
                    .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            {
                return Err("invalid layer values".into());
            }
            let mut visited = BTreeSet::from([id.clone()]);
            let mut parent = layer.parent.as_ref();
            while let Some(p) = parent {
                if !visited.insert(p.clone()) {
                    return Err("hierarchy cycle".into());
                }
                parent = self.objects.get(p).ok_or("orphan parent")?.parent.as_ref();
            }
        }
        let mut writers = BTreeSet::new();
        for rule in &self.rules {
            if rule.axis >= 3
                || ![-1, 1].contains(&rule.side)
                || !rule.inset_mm.is_finite()
                || rule.inset_mm < 0.
                || !rule.support_width_mm.is_finite()
                || rule.support_width_mm <= 0.
            {
                return Err("invalid support rule".into());
            }
            if !writers.insert((&rule.target, rule.axis)) {
                return Err("conflicting property writers".into());
            }
            if !self.objects.contains_key(&rule.driver) || !self.objects.contains_key(&rule.target)
            {
                return Err("orphan rule".into());
            }
        }
        for seed in &self.commands {
            if seed.intent.is_empty()
                || seed.source.is_empty()
                || !seed.confidence.is_finite()
                || !(0.0..=1.0).contains(&seed.confidence)
                || seed.normalized_mm.values().any(|v| !v.is_finite())
                || seed
                    .selected
                    .as_ref()
                    .is_some_and(|id| !self.objects.contains_key(id))
            {
                return Err("invalid command seed".into());
            }
        }
        Ok(())
    }
    pub fn apply<F>(&mut self, edit: Edit, mut build: F) -> Result<Trace, String>
    where
        F: FnMut([f64; 3]) -> Result<String, String>,
    {
        self.validate()?;
        let mut next = self.clone();
        let mut changed = BTreeSet::new();
        let mut rebuilt = BTreeSet::new();
        let target = match &edit {
            Edit::Dimension { target, .. }
            | Edit::Color { target, .. }
            | Edit::Transform { target, .. } => target.clone(),
        };
        let layer = next.objects.get_mut(&target).ok_or("unknown target")?;
        if layer.locked {
            return Err("locked target".into());
        }
        let property = match &edit {
            Edit::Dimension { .. } => "dimensions",
            Edit::Color { .. } => "material",
            Edit::Transform { .. } => "transform",
        };
        if !layer.owned_properties.contains(property) {
            return Err("property ownership conflict".into());
        }

        match edit {
            Edit::Dimension { axis, value, .. } => {
                if axis >= 3 || !value.is_finite() || value <= 0. {
                    return Err("invalid dimension".into());
                }
                layer.geometry.size_mm[axis] = value;
                rebuilt.insert(target.clone());
            }
            Edit::Color { rgba, .. } => layer.rgba = rgba,
            Edit::Transform { position, .. } => layer.transform = position,
        }
        changed.insert(target.clone());
        // Only shape edits propagate geometric dependency rules. Colour and
        // rigid transforms never schedule mesh reconstruction.
        if !rebuilt.is_empty() {
            for id in next.topological_order()? {
                for rule in next.rules.iter().filter(|r| r.target == id) {
                    if !changed.contains(&rule.driver) {
                        continue;
                    }
                    let extent = next.objects[&rule.driver].geometry.size_mm[rule.axis] / 2.
                        - rule.inset_mm
                        - rule.support_width_mm / 2.;
                    if extent < 0. {
                        return Err("support does not fit".into());
                    }
                    let center = next.objects[&rule.driver].transform[rule.axis];
                    let dependent = next.objects.get_mut(&id).ok_or("orphan dependent")?;
                    let position = center + f64::from(rule.side) * extent;
                    if dependent.transform[rule.axis] != position {
                        if dependent.locked {
                            return Err(format!("locked dependent: {id}"));
                        }
                        dependent.transform[rule.axis] = position;
                        changed.insert(id.clone());
                    }
                }
            }
        }
        next.validate()?;
        for id in &rebuilt {
            let layer = next.objects.get_mut(id).ok_or("missing rebuild target")?;
            layer.mesh_hash = build(layer.geometry.size_mm)?;
            if layer.mesh_hash.is_empty() {
                return Err("empty mesh hash".into());
            }
        }
        next.revision = next.revision.checked_add(1).ok_or("revision overflow")?;
        let trace = Trace {
            revision: next.revision,
            changed: changed.into_iter().collect(),
            rebuilt: rebuilt.into_iter().collect(),
        };
        *self = next;
        Ok(trace)
    }
    pub fn table<F>(mut build: F) -> Result<Self, String>
    where
        F: FnMut([f64; 3]) -> Result<String, String>,
    {
        let mut scene = Self {
            schema: 1,
            project: "table-fixture".into(),
            revision: 0,
            objects: BTreeMap::new(),
            rules: Vec::new(),
            commands: Vec::new(),
        };
        for i in 0..5 {
            let id = if i == 0 {
                "top".into()
            } else {
                format!("leg{}", i - 1)
            };
            let size = if i == 0 {
                [1600., 800., 40.]
            } else {
                [60., 60., 700.]
            };
            let x = if i % 2 == 0 { 720. } else { -720. };
            let y = if i < 3 { -320. } else { 320. };
            scene.objects.insert(
                id.clone(),
                Layer {
                    material: String::new(),
                    detail: String::new(),
                    id: id.clone(),
                    parent: None,
                    purpose: if i == 0 {
                        "table surface".into()
                    } else {
                        "support top".into()
                    },
                    owner: "table".into(),
                    owned_properties: ["dimensions", "material", "transform"]
                        .into_iter()
                        .map(str::to_string)
                        .collect(),
                    prerequisites: if i == 0 { vec![] } else { vec!["top".into()] },
                    locked: false,
                    geometry: GeometrySeed {
                        version: 1,
                        recipe: "box".into(),
                        size_mm: size,
                        origin_mm: [0.; 3],
                        unit: "mm".into(),
                    },
                    transform: if i == 0 { [0., 0., 720.] } else { [x, y, 350.] },
                    rgba: [0.6, 0.4, 0.2, 1.],
                    mesh_hash: build(size)?,
                    validation: vec!["valid solid".into()],
                    spatial_binding: None,
                },
            );
            if i > 0 {
                scene.rules.push(SupportRule {
                    driver: "top".into(),
                    target: id,
                    axis: 0,
                    side: if x < 0. { -1 } else { 1 },
                    inset_mm: 50.,
                    support_width_mm: 60.,
                });
            }
        }
        scene.validate()?;
        Ok(scene)
    }
}
