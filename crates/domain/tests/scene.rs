use nitro_domain::{Edit, Scene};
use nitro_geometry::Session;
fn mesh(size: [f64; 3]) -> Result<String, String> {
    let mut s = Session::new();
    s.evaluate(
        &format!("part = box({},{},{})", size[0], size[1], size[2]),
        Some("mm"),
    )
    .map_err(|e| e.to_string())?;
    Ok(format!(
        "{:032x}",
        s.mesh("part")
            .map_err(|e| e.to_string())?
            .geometry_fingerprint()
    ))
}
#[test]
fn table_resize_and_exact_invalidation() {
    let mut scene = Scene::table(mesh).unwrap();
    let trace = scene
        .apply(
            Edit::Dimension {
                target: "top".into(),
                axis: 0,
                value: 1400.,
            },
            mesh,
        )
        .unwrap();
    assert_eq!(trace.changed, vec!["leg0", "leg1", "leg2", "leg3", "top"]);
    assert_eq!(trace.rebuilt, vec!["top"]);
    for (id, layer) in &scene.objects {
        if id.starts_with("leg") {
            assert_eq!(layer.transform[0].abs(), 620.);
        }
    }
}
#[test]
fn reject_cycles_orphans_and_locked_dependents_atomically() {
    let scene = Scene::table(mesh).unwrap();
    let mut cycle = scene.clone();
    cycle
        .objects
        .get_mut("top")
        .unwrap()
        .prerequisites
        .push("leg0".into());
    assert!(cycle.validate().is_err());
    let mut orphan = scene.clone();
    orphan.objects.get_mut("top").unwrap().parent = Some("missing".into());
    assert!(orphan.validate().is_err());
    let mut locked = scene.clone();
    locked.objects.get_mut("leg0").unwrap().locked = true;
    let before = serde_json::to_string(&locked).unwrap();
    assert!(locked
        .apply(
            Edit::Dimension {
                target: "top".into(),
                axis: 0,
                value: 1400.
            },
            mesh
        )
        .is_err());
    assert_eq!(before, serde_json::to_string(&locked).unwrap());
    let mut conflict = scene.clone();
    conflict.rules.push(conflict.rules[0].clone());
    assert!(conflict.validate().is_err());
}
#[test]
fn json_roundtrip_and_deterministic_order() {
    let scene = Scene::table(mesh).unwrap();
    let bytes = serde_json::to_vec(&scene).unwrap();
    let mut invalid = serde_json::to_value(&scene).unwrap();
    invalid["unexpected"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Scene>(invalid).is_err());
    let back: Scene = serde_json::from_slice(&bytes).unwrap();
    back.validate().unwrap();
    assert_eq!(bytes, serde_json::to_vec(&back).unwrap());
    assert_eq!(
        scene.topological_order().unwrap(),
        back.topological_order().unwrap()
    );
}
#[test]
fn replay_100_edits_on_50_objects_without_unrelated_rebuilds() {
    let mut scene = Scene::table(mesh).unwrap();
    let prototype = scene.objects["top"].clone();
    for i in 0..45 {
        let mut layer = prototype.clone();
        layer.id = format!("extra{i:02}");
        scene.objects.insert(layer.id.clone(), layer);
    }
    assert_eq!(scene.objects.len(), 50);
    let hashes = scene
        .objects
        .iter()
        .map(|(id, l)| (id.clone(), l.mesh_hash.clone()))
        .collect::<std::collections::BTreeMap<_, _>>();
    for i in 0..100 {
        let id = format!("extra{:02}", i % 45);
        let edit = if i % 2 == 0 {
            Edit::Color {
                target: id.clone(),
                rgba: [0.2, 0.3, (i as f32) / 100., 1.],
            }
        } else {
            Edit::Transform {
                target: id.clone(),
                position: [i as f64, 0., 0.],
            }
        };
        let trace = scene
            .apply(edit, |_| panic!("material/transform edit rebuilt geometry"))
            .unwrap();
        assert_eq!(trace.changed, vec![id]);
        assert!(trace.rebuilt.is_empty());
        assert_eq!(
            hashes,
            scene
                .objects
                .iter()
                .map(|(id, l)| (id.clone(), l.mesh_hash.clone()))
                .collect()
        );
        println!("{}", serde_json::to_string(&trace).unwrap());
    }
}

#[test]
fn invalid_values_ownership_and_failed_build_are_atomic() {
    let mut scene = Scene::table(mesh).unwrap();
    let before = serde_json::to_string(&scene).unwrap();
    for value in [f64::NAN, f64::INFINITY, 0., -1., 100.] {
        assert!(scene
            .apply(
                Edit::Dimension {
                    target: "top".into(),
                    axis: 0,
                    value
                },
                mesh
            )
            .is_err());
        assert_eq!(before, serde_json::to_string(&scene).unwrap());
    }
    assert!(scene
        .apply(
            Edit::Dimension {
                target: "top".into(),
                axis: 0,
                value: 1400.
            },
            |_| Err("build failed".into())
        )
        .is_err());
    assert_eq!(before, serde_json::to_string(&scene).unwrap());
    scene
        .objects
        .get_mut("top")
        .unwrap()
        .owned_properties
        .remove("material");
    assert!(scene
        .apply(
            Edit::Color {
                target: "top".into(),
                rgba: [0.; 4]
            },
            mesh
        )
        .is_err());
}
