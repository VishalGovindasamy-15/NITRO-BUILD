//! Local Sculta adapter. Distribution is pending the user's licensing decision.
//! Model coordinates remain Z-up in declared units. Only raw render vertices
//! receive the metres/Y-up transform; Sculta GLB export already scales units.
use sculta_core::{MeshInvariants, Observation, PolyMesh, Scene, Unit};
use sculta_lang::{eval_script_with_unit_typed, Dialect, LangError};
use std::{
    fmt,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Arc,
};

#[derive(Debug)]
pub enum Error {
    Language(LangError),
    Invalid(String),
    KernelPanic,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Language(e) => write!(f, "{e}"),
            Self::Invalid(e) => f.write_str(e),
            Self::KernelPanic => f.write_str("geometry kernel panicked; edit discarded"),
        }
    }
}
impl std::error::Error for Error {}

pub struct Session {
    scene: Scene,
}
impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
impl Session {
    pub fn new() -> Self {
        let mut scene = Scene::new();
        scene.strict_manifold = true;
        scene.allow_fs_import = false;
        Self { scene }
    }
    pub fn unit(&self) -> &'static str {
        self.scene.unit.symbol()
    }
    /// Stage a shared-mesh scene copy so post-validation failures and unwind
    /// cannot alter the live scene or its unit. Upstream transactions remain active.
    pub fn evaluate(&mut self, script: &str, unit: Option<&str>) -> Result<Observation, Error> {
        let unit = unit.map(Unit::parse).transpose().map_err(Error::Invalid)?;
        let mut staged = self.scene.clone();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let observation = eval_script_with_unit_typed(&mut staged, Dialect::Pipe, script, unit)
                .map_err(Error::Language)?;
            for name in staged.part_names() {
                let mesh = staged
                    .get_part(&name)
                    .map_err(|e| Error::Invalid(e.to_string()))?;
                let inv = MeshInvariants::compute(mesh);
                if !inv.is_valid_solid()
                    || inv.degenerate_faces != 0
                    || mesh
                        .verts
                        .iter()
                        .any(|v| !v.x.is_finite() || !v.y.is_finite() || !v.z.is_finite())
                {
                    return Err(Error::Invalid(format!("invalid solid: {name}")));
                }
            }
            Ok(observation)
        }))
        .map_err(|_| Error::KernelPanic)??;
        self.scene = staged;
        Ok(result)
    }
    pub fn mesh(&self, name: &str) -> Result<Arc<PolyMesh>, Error> {
        self.scene
            .get_part(name)
            .map(Arc::clone)
            .map_err(|e| Error::Invalid(e.to_string()))
    }
    pub fn inspect(&self, name: &str) -> Result<MeshInvariants, Error> {
        Ok(MeshInvariants::compute(self.mesh(name)?.as_ref()))
    }
    pub fn render_vertices(&self, name: &str) -> Result<Vec<[f64; 3]>, Error> {
        let scale = self.scene.unit.meters_per_unit();
        Ok(self
            .mesh(name)?
            .verts
            .iter()
            .map(|v| [v.x * scale, v.z * scale, -v.y * scale])
            .collect())
    }
    pub fn export_glb(&self) -> Result<Vec<u8>, Error> {
        self.scene
            .export_scene_glb_bytes(true)
            .map_err(|e| Error::Invalid(e.to_string()))
    }
}
