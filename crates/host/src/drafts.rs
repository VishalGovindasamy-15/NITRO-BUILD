use nitro_host::Editor;
#[derive(Default)]
pub struct Drafts {
    latest: u64,
    frames: Vec<(u64, nitro_domain::Scene)>,
    pending: Option<(u64, Editor)>,
}
impl Drafts {
    pub fn begin(&mut self) -> u64 {
        self.latest += 1;
        self.pending = None;
        self.frames.clear();
        self.latest
    }
    pub fn frame(
        &mut self,
        job: u64,
        base: u64,
        scene: &nitro_domain::Scene,
    ) -> Result<usize, String> {
        if !self.current(job) || self.frames.len() >= 50 {
            return Err("Superseded or oversized draft".into());
        }
        self.frames.push((base, scene.clone()));
        Ok(self.frames.len())
    }
    pub fn freeze(&mut self, job: u64, frame: usize, editor: &Editor) -> Result<u64, String> {
        if !self.current(job) {
            return Err("Superseded draft".into());
        }
        let (base, scene) = self
            .frames
            .get(frame.checked_sub(1).ok_or("No frame")?)
            .ok_or("Unknown frame")?
            .clone();
        if editor.snapshot().scene.revision != base {
            return Err("Scene changed".into());
        }
        let next = editor.freeze_preview(scene)?;
        let id = self.begin();
        self.publish(id, base, next);
        Ok(id)
    }
    pub fn current(&self, id: u64) -> bool {
        self.latest == id
    }
    pub fn publish(&mut self, id: u64, base: u64, next: Editor) -> bool {
        if !self.current(id) {
            return false;
        }
        self.pending = Some((base, next));
        true
    }
    pub fn accept(&mut self, id: u64, editor: &mut Editor) -> Result<(), String> {
        if !self.current(id) {
            return Err("Superseded draft".into());
        }
        let (base, next) = self.pending.take().ok_or("No draft")?;
        if editor.snapshot().scene.revision != base {
            return Err("Scene changed".into());
        }
        *editor = next;
        self.begin();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use nitro_protocol::{Operation, Record, Unit};
    fn resize(e: &Editor, value: f64) -> Editor {
        let mut next = e.clone();
        next.apply(Record {
            op_id: format!("edit{value}"),
            schema: 1,
            base_rev: 1,
            op: Operation::SetDimension {
                target: "top".into(),
                value,
                unit: Unit::Mm,
                axis: 0,
            },
        })
        .unwrap();
        next
    }
    #[test]
    fn freeze_keeps_only_the_displayed_frame() {
        let mut e = Editor::new();
        e.create_table().unwrap();
        let mut d = Drafts::default();
        let job = d.begin();
        d.frame(job, 1, &resize(&e, 1400.).snapshot().scene)
            .unwrap();
        d.frame(job, 1, &resize(&e, 1700.).snapshot().scene)
            .unwrap();
        let frozen = d.freeze(job, 1, &e).unwrap();
        assert!(!d.publish(job, 1, resize(&e, 1700.)));
        assert_eq!(e.snapshot().scene.objects["top"].geometry.size_mm[0], 1600.);
        d.accept(frozen, &mut e).unwrap();
        assert_eq!(e.snapshot().scene.objects["top"].geometry.size_mm[0], 1400.);
        e.undo().unwrap();
        assert_eq!(e.snapshot().scene.objects["top"].geometry.size_mm[0], 1600.);
    }
    #[test]
    fn reordered_corrections() {
        for _ in 0..100 {
            let mut e = Editor::new();
            e.create_table().unwrap();
            let mut d = Drafts::default();
            let first = d.begin();
            let old = resize(&e, 1600.);
            let second = d.begin();
            let keep = e.snapshot().scene.objects["leg0"].mesh_hash.clone();
            assert!(d.publish(second, 1, resize(&e, 1400.)));
            assert!(!d.publish(first, 1, old));
            assert!(d.accept(first, &mut e).is_err());
            assert_eq!(e.snapshot().scene.revision, 1);
            d.accept(second, &mut e).unwrap();
            assert_eq!(e.snapshot().scene.objects["top"].geometry.size_mm[0], 1400.);
            assert_eq!(e.snapshot().scene.objects["leg0"].mesh_hash, keep);
            e.undo().unwrap();
            assert_eq!(e.snapshot().scene.objects["top"].geometry.size_mm[0], 1600.);
        }
    }
}
