//! Local in-memory editor, immutable mesh assets and grouped undo.
use nitro_domain::{Edit, GeometrySeed, Layer, Scene};
use nitro_geometry::Session;
use nitro_protocol::{Decoder, Operation, Record};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Serialize)]
pub struct MeshAsset {
    pub recipe: String,
    pub positions: Vec<[f64; 3]>,
    pub indices: Vec<usize>,
    pub size_mm: [f64; 3],
}
#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub scene: Scene,
    pub meshes: BTreeMap<String, MeshAsset>,
    pub can_undo: bool,
}
#[derive(Clone)]
pub struct Editor {
    scene: Scene,
    assets: BTreeMap<String, MeshAsset>,
    history: Vec<Scene>,
    seen: BTreeMap<String, Record>,
}
fn build(
    recipe: &str,
    size: [f64; 3],
    assets: &mut BTreeMap<String, MeshAsset>,
) -> Result<String, String> {
    if let Some((hash, _)) = assets
        .iter()
        .find(|(_, a)| a.recipe == recipe && a.size_mm == size)
    {
        return Ok(hash.clone());
    }
    let mut session = Session::new();
    session
        .evaluate(
            &format!(
                "part={}",
                nitro_protocol::primitive(recipe, size).map_err(|e| e.to_string())?
            ),
            Some("mm"),
        )
        .map_err(|e| e.to_string())?;
    let mesh = session.mesh("part").map_err(|e| e.to_string())?;
    let hash = format!("{:032x}", mesh.geometry_fingerprint());
    let mut indices = Vec::new();
    for (i, face) in mesh.faces.iter().enumerate() {
        for triangle in mesh.triangulate_face_corners(i) {
            for corner in triangle {
                indices.push(face.verts[corner]);
            }
        }
    }
    assets.insert(
        hash.clone(),
        MeshAsset {
            recipe: recipe.to_owned(),
            positions: session.render_vertices("part").map_err(|e| e.to_string())?,
            indices,
            size_mm: size,
        },
    );
    Ok(hash)
}
impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
impl Editor {
    pub fn new() -> Self {
        Self {
            scene: Scene {
                schema: 1,
                project: "Untitled studio".into(),
                revision: 0,
                objects: BTreeMap::new(),
                rules: vec![],
                commands: vec![],
            },
            assets: BTreeMap::new(),
            history: vec![],
            seen: BTreeMap::new(),
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let wanted: BTreeSet<_> = self
            .scene
            .objects
            .values()
            .map(|l| l.mesh_hash.as_str())
            .collect();
        Snapshot {
            scene: self.scene.clone(),
            meshes: self
                .assets
                .iter()
                .filter(|(h, _)| wanted.contains(h.as_str()))
                .map(|(h, a)| (h.clone(), a.clone()))
                .collect(),
            can_undo: !self.history.is_empty(),
        }
    }
    fn commit(
        &mut self,
        mut next: Scene,
        assets: BTreeMap<String, MeshAsset>,
    ) -> Result<(), String> {
        next.validate()?;
        next.revision = self
            .scene
            .revision
            .checked_add(1)
            .ok_or("revision overflow")?;
        self.history.push(self.scene.clone());
        if self.history.len() > 64 {
            self.history.remove(0);
        }
        self.scene = next;
        self.assets = assets;
        self.collect_assets();
        Ok(())
    }
    fn collect_assets(&mut self) {
        let used: BTreeSet<_> = std::iter::once(&self.scene)
            .chain(self.history.iter())
            .flat_map(|s| s.objects.values().map(|l| l.mesh_hash.clone()))
            .collect();
        self.assets.retain(|hash, _| used.contains(hash));
    }
    pub fn freeze_preview(&self, scene: Scene) -> Result<Self, String> {
        let mut next = self.clone();
        let mut assets = next.assets.clone();
        for layer in scene.objects.values() {
            if !assets.contains_key(&layer.mesh_hash)
                && build(&layer.geometry.recipe, layer.geometry.size_mm, &mut assets)?
                    != layer.mesh_hash
            {
                return Err("Preview asset mismatch".into());
            }
        }
        next.commit(scene, assets)?;
        Ok(next)
    }
    pub fn create_table(&mut self) -> Result<(), String> {
        let mut assets = self.assets.clone();
        let next = Scene::table(|size| build("box", size, &mut assets))?;
        self.commit(next, assets)
    }
    pub fn undo(&mut self) -> Result<(), String> {
        let mut previous = self.history.pop().ok_or("nothing to undo")?;
        previous.revision = self
            .scene
            .revision
            .checked_add(1)
            .ok_or("revision overflow")?;
        self.scene = previous;
        self.collect_assets();
        Ok(())
    }
    pub fn apply(&mut self, record: Record) -> Result<(), String> {
        if let Some(previous) = self.seen.get(&record.op_id) {
            return if previous == &record {
                Ok(())
            } else {
                Err("conflicting operation ID".into())
            };
        }
        if self.seen.len() >= 10000 {
            return Err("operation limit reached".into());
        }
        nitro_protocol::compile(&record, &self.scene).map_err(|e| e.to_string())?;
        let mut scene = self.scene.clone();
        let mut assets = self.assets.clone();
        let recipe = record
            .op
            .recipe()
            .or_else(|| {
                self.scene
                    .objects
                    .get(record.op.target())
                    .map(|l| l.geometry.recipe.as_str())
            })
            .ok_or("missing recipe")?;
        match &record.op {
            Operation::SetDimension {
                target,
                axis,
                value,
                unit,
            } => {
                scene.apply(
                    Edit::Dimension {
                        target: target.clone(),
                        axis: *axis,
                        value: *value * unit.millimetres(),
                    },
                    |size| build(recipe, size, &mut assets),
                )?;
            }
            Operation::SetColor { target, rgba } => {
                scene.apply(
                    Edit::Color {
                        target: target.clone(),
                        rgba: *rgba,
                    },
                    |size| build(recipe, size, &mut assets),
                )?;
            }
            Operation::Move {
                target,
                position,
                unit,
            } => {
                let old = scene.objects.get(target).ok_or("unknown target")?.transform;
                let next = [0, 1, 2].map(|i| old[i] + position[i] * unit.millimetres());
                scene.apply(
                    Edit::Transform {
                        target: target.clone(),
                        position: next,
                    },
                    |size| build(recipe, size, &mut assets),
                )?;
            }
            Operation::Remove { target } => {
                scene.objects.remove(target);
                scene.validate()?;
            }
            Operation::CreateBox {
                target,
                size,
                unit,
                purpose,
            }
            | Operation::CreateCylinder {
                target,
                size,
                unit,
                purpose,
            }
            | Operation::CreateEllipsoid {
                target,
                size,
                unit,
                purpose,
            } => {
                let size = size.map(|v| v * unit.millimetres());
                let hash = build(recipe, size, &mut assets)?;
                scene.objects.insert(
                    target.clone(),
                    Layer {
                        material: String::new(),
                        detail: String::new(),
                        id: target.clone(),
                        parent: None,
                        purpose: purpose.clone(),
                        owner: target.clone(),
                        owned_properties: ["dimensions", "material", "transform"]
                            .into_iter()
                            .map(str::to_string)
                            .collect(),
                        prerequisites: vec![],
                        locked: false,
                        geometry: GeometrySeed {
                            version: 1,
                            recipe: recipe.into(),
                            size_mm: size,
                            origin_mm: [0.; 3],
                            unit: "mm".into(),
                        },
                        transform: [0.; 3],
                        rgba: [0.6, 0.7, 0.8, 1.],
                        mesh_hash: hash,
                        validation: vec!["valid solid".into()],
                        spatial_binding: None,
                    },
                );
            }
        }
        self.commit(scene, assets)?;
        self.seen.insert(record.op_id.clone(), record);
        Ok(())
    }
    pub fn apply_script(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut decoder = Decoder::new();
        let records = decoder.feed(bytes).map_err(|e| e.to_string())?;
        decoder.finish().map_err(|e| e.to_string())?;
        if records.is_empty() {
            return Err("no operations".into());
        }
        let mut staged = self.clone();
        let history = self.history.clone();
        let original = self.scene.clone();
        for record in records {
            staged.apply(record)?;
        }
        staged.history = history;
        staged.history.push(original);
        if staged.history.len() > 64 {
            staged.history.remove(0);
        }
        staged.collect_assets();
        *self = staged;
        Ok(())
    }
}
pub mod model;

pub mod finish;
