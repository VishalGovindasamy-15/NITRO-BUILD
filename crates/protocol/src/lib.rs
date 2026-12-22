//! NDJSON framing is byte-oriented until a complete bounded record is present.
//! serde owns UTF-8/JSON/typed decoding; generated DSL accepts no raw source.
use nitro_domain::Scene;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const MAX_RECORD: usize = 65536;
pub const MAX_DEPTH: usize = 16;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    TooDeep,
    InvalidJson,
    InvalidOperation,
    ConflictingId,
    Incomplete,
    Failed,
    TooManyOperations,
    UnknownTarget,
    RevisionConflict,
    LockedTarget,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub schema: u32,
    pub op_id: String,
    pub base_rev: u64,
    pub op: Operation,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    CreateBox {
        target: String,
        size: [f64; 3],
        unit: Unit,
        purpose: String,
    },
    CreateCylinder {
        target: String,
        size: [f64; 3],
        unit: Unit,
        purpose: String,
    },
    CreateEllipsoid {
        target: String,
        size: [f64; 3],
        unit: Unit,
        purpose: String,
    },
    SetDimension {
        target: String,
        axis: usize,
        value: f64,
        unit: Unit,
    },
    SetColor {
        target: String,
        rgba: [f32; 4],
    },
    Move {
        target: String,
        position: [f64; 3],
        unit: Unit,
    },
    Remove {
        target: String,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Mm,
    Cm,
    M,
    In,
    Ft,
}
impl Unit {
    pub fn millimetres(self) -> f64 {
        match self {
            Self::Mm => 1.,
            Self::Cm => 10.,
            Self::M => 1000.,
            Self::In => 25.4,
            Self::Ft => 304.8,
        }
    }
}
impl Operation {
    pub fn recipe(&self) -> Option<&'static str> {
        match self {
            Self::CreateBox { .. } => Some("box"),
            Self::CreateCylinder { .. } => Some("cylinder"),
            Self::CreateEllipsoid { .. } => Some("ellipsoid"),
            _ => None,
        }
    }

    pub fn target(&self) -> &str {
        match self {
            Self::CreateBox { target, .. }
            | Self::CreateCylinder { target, .. }
            | Self::CreateEllipsoid { target, .. }
            | Self::SetDimension { target, .. }
            | Self::SetColor { target, .. }
            | Self::Move { target, .. }
            | Self::Remove { target } => target,
        }
    }
}
impl Record {
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema != 1
            || self.op_id.is_empty()
            || self.op_id.len() > 128
            || self.op.target().is_empty()
            || self.op.target().len() > 128
            || self.op.target().chars().any(char::is_control)
        {
            return Err(Error::InvalidOperation);
        }
        let valid = match &self.op {
            Operation::CreateBox {
                size,
                unit,
                purpose,
                ..
            }
            | Operation::CreateCylinder {
                size,
                unit,
                purpose,
                ..
            }
            | Operation::CreateEllipsoid {
                size,
                unit,
                purpose,
                ..
            } => {
                !purpose.is_empty()
                    && size
                        .iter()
                        .all(|x| x.is_finite() && *x > 0. && (*x * unit.millimetres()).is_finite())
            }
            Operation::SetDimension {
                axis, value, unit, ..
            } => {
                *axis < 3
                    && value.is_finite()
                    && *value > 0.
                    && (*value * unit.millimetres()).is_finite()
            }
            Operation::SetColor { rgba, .. } => rgba
                .iter()
                .all(|x| x.is_finite() && (0.0..=1.0).contains(x)),
            Operation::Move { position, unit, .. } => position
                .iter()
                .all(|x| x.is_finite() && (*x * unit.millimetres()).is_finite()),
            Operation::Remove { .. } => true,
        };
        if valid {
            Ok(())
        } else {
            Err(Error::InvalidOperation)
        }
    }
}
pub fn check_limits(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_RECORD {
        return Err(Error::TooLarge);
    }
    let mut depth = 0usize;
    let mut string = false;
    let mut escape = false;
    for byte in bytes {
        if string {
            if escape {
                escape = false;
            } else if *byte == b'\\' {
                escape = true;
            } else if *byte == b'"' {
                string = false;
            }
            continue;
        }
        match byte {
            b'"' => string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(Error::TooDeep);
                }
            }
            b'}' | b']' => {
                depth = depth.checked_sub(1).ok_or(Error::InvalidJson)?;
            }
            _ => {}
        }
    }
    Ok(())
}
#[derive(Clone, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    seen: BTreeMap<String, Record>,
    failed: bool,
}
impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Record>, Error> {
        if self.failed {
            return Err(Error::Failed);
        }
        let mut staged = self.clone();
        match staged.feed_inner(bytes) {
            Ok(records) => {
                *self = staged;
                Ok(records)
            }
            Err(e) => {
                self.failed = true;
                Err(e)
            }
        }
    }
    fn feed_inner(&mut self, bytes: &[u8]) -> Result<Vec<Record>, Error> {
        let mut records = Vec::new();
        for byte in bytes {
            if *byte != b'\n' {
                if self.buffer.len() == MAX_RECORD {
                    return Err(Error::TooLarge);
                }
                self.buffer.push(*byte);
                continue;
            }
            check_limits(&self.buffer)?;
            let record: Record =
                serde_json::from_slice(&self.buffer).map_err(|_| Error::InvalidJson)?;
            record.validate()?;
            if let Some(previous) = self.seen.get(&record.op_id) {
                if previous != &record {
                    return Err(Error::ConflictingId);
                }
            } else {
                if self.seen.len() >= 10000 {
                    return Err(Error::TooManyOperations);
                }
                self.seen.insert(record.op_id.clone(), record.clone());
                records.push(record);
            }
            self.buffer.clear();
        }
        Ok(records)
    }
    pub fn finish(&mut self) -> Result<(), Error> {
        if self.failed {
            return Err(Error::Failed);
        }
        if !self.buffer.is_empty() {
            self.failed = true;
            return Err(Error::Incomplete);
        }
        Ok(())
    }
}
/// A stable reversible identifier prevents object IDs from becoming DSL source.
pub fn symbol(id: &str) -> String {
    format!(
        "p{}",
        id.as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}
#[derive(Debug, Serialize)]
pub struct Compiled {
    pub recipe: Record,
    pub script: String,
}
pub fn primitive(recipe: &str, [x, y, z]: [f64; 3]) -> Result<String, Error> {
    match recipe {
        "box" => Ok(format!("box({x},{y},{z})")),
        "cylinder" => Ok(format!("cyl(0.5,{z},segs=64)|scale({x},{y},1)")),
        "ellipsoid" => Ok(format!("sphere(0.5,segs=48,rings=24)|scale({x},{y},{z})")),
        _ => Err(Error::InvalidOperation),
    }
}
pub fn compile(record: &Record, scene: &Scene) -> Result<Compiled, Error> {
    record.validate()?;
    if record.base_rev != scene.revision {
        return Err(Error::RevisionConflict);
    }
    if let Some(layer) = scene.objects.get(record.op.target()) {
        if matches!(
            record.op,
            Operation::CreateBox { .. }
                | Operation::CreateCylinder { .. }
                | Operation::CreateEllipsoid { .. }
        ) {
            return Err(Error::InvalidOperation);
        }
        if layer.locked {
            return Err(Error::LockedTarget);
        }
    } else if !matches!(
        record.op,
        Operation::CreateBox { .. }
            | Operation::CreateCylinder { .. }
            | Operation::CreateEllipsoid { .. }
    ) {
        return Err(Error::UnknownTarget);
    }
    let name = symbol(record.op.target());
    let script = match &record.op {
        Operation::CreateBox { size, unit, .. }
        | Operation::CreateCylinder { size, unit, .. }
        | Operation::CreateEllipsoid { size, unit, .. } => {
            let d = size.map(|x| x * unit.millimetres());
            format!(
                "{name}={}",
                primitive(record.op.recipe().ok_or(Error::InvalidOperation)?, d)?
            )
        }
        Operation::SetDimension {
            target,
            axis,
            value,
            unit,
        } => {
            let mut d = scene
                .objects
                .get(target)
                .ok_or(Error::UnknownTarget)?
                .geometry
                .size_mm;
            d[*axis] = *value * unit.millimetres();
            format!(
                "{name}={}",
                primitive(&scene.objects[target].geometry.recipe, d)?
            )
        }
        Operation::SetColor { rgba, .. } => format!(
            "{name}={name}|color({},{},{},{})",
            rgba[0], rgba[1], rgba[2], rgba[3]
        ),
        Operation::Move { position, unit, .. } => {
            let p = position.map(|x| x * unit.millimetres());
            format!("{name}={name}|move({},{},{})", p[0], p[1], p[2])
        }
        Operation::Remove { .. } => format!("del(\"{name}\")"),
    };
    Ok(Compiled {
        recipe: record.clone(),
        script: format!("units(\"mm\")\n{script}"),
    })
}
