// Stationary engine study in mm. Gear pair module 6, pitch radii 72 and 108.
use super::*;
impl<F: FnMut(&str, &Turn) -> Result<(), String>> Assembly<'_, F> {
    pub(super) fn engine(&mut self, smoke: bool) -> Result<(), String> {
        let mut stack = None;
        for (id, size, pos, label) in [
            ("bed", [1500., 700., 76.], [0., 0., 38.], "black metal bed"),
            ("plinth", [1460., 660., 24.], [0., 0., 88.], "brass trim"),
            (
                "saddle_left",
                [110., 320., 210.],
                [-440., 106., 205.],
                "green metal saddle",
            ),
            (
                "saddle_right",
                [110., 320., 210.],
                [80., 106., 205.],
                "green metal saddle",
            ),
            (
                "boiler",
                [960., 380., 380.],
                [-180., 106., 385.],
                "green metal boiler|shaft-x",
            ),
            (
                "firebox",
                [120., 400., 400.],
                [-610., 106., 385.],
                "black metal firebox|shaft-x",
            ),
            (
                "front_cap",
                [58., 390., 390.],
                [306., 106., 385.],
                "brass boiler head|shaft-x",
            ),
            (
                "dome",
                [145., 145., 120.],
                [45., 106., 588.],
                "brass steam dome|vertical",
            ),
            (
                "dome_cap",
                [162., 162., 32.],
                [45., 106., 650.],
                "black metal cover|vertical",
            ),
            (
                "chimney_base",
                [172., 172., 60.],
                [-491., 106., 584.],
                "brass collar|vertical",
            ),
            (
                "chimney",
                [110., 110., 352.],
                [-491., 106., 786.],
                "black metal chimney|stack",
            ),
            (
                "stack_rim",
                [164., 164., 23.],
                [-491., 106., 963.],
                "brass lip|vertical",
            ),
            (
                "pedestal",
                [130., 254., 286.],
                [456., -24., 243.],
                "green metal pedestal",
            ),
            (
                "axle",
                [54., 554., 54.],
                [456., -20., 376.],
                "metal shaft|shaft-y",
            ),
            (
                "flywheel",
                [530., 66., 530.],
                [456., -182., 376.],
                "red metal flywheel|wheel",
            ),
            (
                "flywheel_hub",
                [108., 96., 108.],
                [456., -182., 376.],
                "brass hub|shaft-y",
            ),
            (
                "gearbox",
                [378., 106., 198.],
                [5., -165., 199.],
                "black metal gearbox",
            ),
            (
                "driven_gear",
                [228., 50., 228.],
                [-85., -250., 260.],
                "brass driven gear|gear36",
            ),
            (
                "drive_gear",
                [156., 50., 156.],
                [95., -250., 260.],
                "metal drive gear|gear24",
            ),
            (
                "driven_pin",
                [38., 92., 38.],
                [-85., -252., 260.],
                "metal spindle|shaft-y",
            ),
            (
                "drive_pin",
                [30., 92., 30.],
                [95., -252., 260.],
                "brass spindle|shaft-y",
            ),
            (
                "cylinder_mount",
                [240., 132., 222.],
                [-430., -212., 211.],
                "green metal mount",
            ),
            (
                "steam_cylinder",
                [310., 132., 132.],
                [-430., -212., 355.],
                "brass piston cylinder|shaft-x",
            ),
            (
                "gland",
                [36., 144., 144.],
                [-271., -212., 355.],
                "metal packing gland|shaft-x",
            ),
            (
                "piston_rod",
                [736., 25., 25.],
                [115., -212., 355.],
                "metal piston rod|shaft-x",
            ),
            (
                "crank_pin",
                [45., 90., 45.],
                [486., -228., 355.],
                "brass crank pin|shaft-y",
            ),
            (
                "riser",
                [32., 32., 235.],
                [-420., -212., 526.],
                "brass steam pipe|vertical",
            ),
            (
                "return_pipe",
                [32., 338., 32.],
                [-420., -53., 640.],
                "brass return pipe|shaft-y",
            ),
            (
                "supply",
                [470., 32., 32.],
                [-185., 106., 640.],
                "brass supply pipe|shaft-x",
            ),
        ] {
            let kind = if label.contains('|') {
                "cylinder"
            } else {
                "box"
            };
            let key = self.part(id, kind, size, pos, label, [0.4; 4])?;
            if id == "chimney" {
                stack = Some(key)
            }
        }
        for i in 0..4 {
            self.part(
                &format!("band_{i}"),
                "cylinder",
                [25., 394., 394.],
                [-540. + i as f64 * 250., 106., 385.],
                "brass boiler band|shaft-x",
                [1.; 4],
            )?;
        }
        for i in 0..10 {
            let angle = std::f64::consts::TAU * i as f64 / 10.;
            self.part(
                &format!("stud_{i}"),
                "cylinder",
                [16., 19., 19.],
                [339., 106. + angle.cos() * 158., 385. + angle.sin() * 158.],
                "black metal bolt|shaft-x",
                [1.; 4],
            )?;
        }
        if smoke {
            self.plume(stack)?;
        }
        Ok(())
    }
    pub(super) fn plume(&mut self, stack: Option<String>) -> Result<(), String> {
        let scene = &self.turn.staged.scene;
        let id = if let Some(id) = stack {
            id
        } else {
            let mut candidates = scene
                .objects
                .keys()
                .filter(|s| s.starts_with("chimney") && !s.starts_with("chimney_base"));
            let key = candidates
                .next()
                .or_else(|| scene.objects.get_key_value("exhaust_pipe").map(|p| p.0))
                .ok_or("Select an existing chimney or create a steam engine first.")?;
            if candidates.next().is_some() {
                return Err("Multiple chimneys. Choose one before adding smoke.".into());
            }
            key.clone()
        };
        let l = &scene.objects[&id];
        let owner = l.owner.clone();
        let [x, y, z] = l.transform;
        let d = l.geometry.size_mm[0];
        let h = d * 4.;
        self.furnishing = true;
        self.offset = 0.;
        self.origin = [0.; 3];
        self.anchor = Some(id);
        let key = self.part(
            "smoke",
            "ellipsoid",
            [d * 2.5, d * 2., h],
            [x, y, z + l.geometry.size_mm[2] / 2. + h / 2.],
            "steam plume|plume",
            [0.55, 0.59, 0.62, 0.28],
        )?;
        self.turn.staged.scene.objects.get_mut(&key).unwrap().owner = owner;
        Ok(())
    }
}
