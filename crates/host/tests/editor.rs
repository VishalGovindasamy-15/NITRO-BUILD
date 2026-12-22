use nitro_host::Editor;
use nitro_protocol::{Operation, Record, Unit};
#[test]
fn create_resize_undo_and_cached_material() {
    let mut editor = Editor::new();
    editor.create_table().unwrap();
    assert_eq!(editor.snapshot().scene.objects.len(), 5);
    assert_eq!(editor.snapshot().meshes.len(), 2);
    let record = Record {
        schema: 1,
        op_id: "resize".into(),
        base_rev: editor.snapshot().scene.revision,
        op: Operation::SetDimension {
            target: "top".into(),
            axis: 0,
            value: 1400.,
            unit: Unit::Mm,
        },
    };
    editor.apply(record.clone()).unwrap();
    let scene = editor.snapshot().scene;
    assert_eq!(scene.objects["top"].geometry.size_mm[0], 1400.);
    assert_eq!(scene.objects["leg0"].transform[0].abs(), 620.);
    let before = scene.objects["top"].mesh_hash.clone();
    let revision = scene.revision;
    editor.apply(record).unwrap();
    assert_eq!(editor.snapshot().scene.revision, revision);
    editor
        .apply(Record {
            schema: 1,
            op_id: "color".into(),
            base_rev: revision,
            op: Operation::SetColor {
                target: "top".into(),
                rgba: [0.1, 0.5, 0.8, 1.],
            },
        })
        .unwrap();
    assert_eq!(editor.snapshot().scene.objects["top"].mesh_hash, before);
    editor.undo().unwrap();
    editor.undo().unwrap();
    assert_eq!(
        editor.snapshot().scene.objects["top"].geometry.size_mm[0],
        1600.
    );
}
#[test]
fn stale_revision_and_invalid_script_do_not_change_scene() {
    let mut editor = Editor::new();
    editor.create_table().unwrap();
    let before = serde_json::to_string(&editor.snapshot()).unwrap();
    assert!(editor.apply_script(b"{invalid}\n").is_err());
    assert!(editor
        .apply(Record {
            schema: 1,
            op_id: "stale".into(),
            base_rev: 0,
            op: Operation::Remove {
                target: "top".into()
            }
        })
        .is_err());
    assert_eq!(before, serde_json::to_string(&editor.snapshot()).unwrap());
}

#[test]
fn independent_curved_parts_keep_recipe_and_bounds() {
    let mut e = Editor::new();
    for (i, shape) in ["box", "cylinder", "ellipsoid"].iter().enumerate() {
        let line = format!(
            r#"{{"schema":1,"op_id":"add{i}","base_rev":{i},"op":{{"kind":"create_{shape}","target":"part{i}","size":[400,400,400],"unit":"mm","purpose":"sensor"}}}}"#
        );
        e.apply_script(format!("{line}\n").as_bytes()).unwrap();
    }
    assert_eq!(e.snapshot().meshes.len(), 3);
    for i in 1..=2 {
        let target = format!("part{i}");
        e.apply(Record {
            schema: 1,
            op_id: format!("edit{i}"),
            base_rev: e.snapshot().scene.revision,
            op: Operation::SetDimension {
                target: target.clone(),
                axis: 0,
                value: 600.,
                unit: Unit::Mm,
            },
        })
        .unwrap();
        let s = e.snapshot();
        let m = &s.meshes[&s.scene.objects[&target].mesh_hash];
        assert!(m.indices.len() > 36);
        for (a, expected) in [0.6, 0.4, 0.4].iter().enumerate() {
            let v = m.positions.iter().map(|p| p[a]);
            assert!(
                (v.clone().fold(f64::NEG_INFINITY, f64::max)
                    - v.fold(f64::INFINITY, f64::min)
                    - expected)
                    .abs()
                    < 1e-6
            );
        }
    }
}
