use nitro_geometry::Session;

#[test]
fn block_and_centered_through_hole() {
    let mut session = Session::new();
    session
        .evaluate("part = box(100,50,20)", Some("mm"))
        .unwrap();
    let block = session.inspect("part").unwrap();
    assert_eq!(block.size, [100., 50., 20.]);
    session
        .evaluate("part = part | cut(cyl(5,40,segs=64))", None)
        .unwrap();
    let hole = session.inspect("part").unwrap();
    assert!(hole.is_valid_solid());
    assert_eq!(hole.genus, 1);
    for (got, expected) in hole.size.iter().zip(block.size) {
        assert!((got - expected).abs() < 1e-9);
    }
    let removed = block.volume - hole.volume;
    assert!((removed - std::f64::consts::PI * 25. * 20.).abs() < 5.);
    assert!(!session.mesh("part").unwrap().faces.is_empty());
}

#[test]
fn failed_edits_leave_geometry_and_units_unchanged() {
    let mut session = Session::new();
    session
        .evaluate("part = box(100,50,20)", Some("mm"))
        .unwrap();
    let before = session.mesh("part").unwrap().geometry_fingerprint();
    for script in [
        "part = box(",
        "part = box(-1,2,3)",
        "part = box(0,2,3)",
        "units(\"parsec\")",
        "units(\"in\")\npart = missing(1)",
    ] {
        assert!(session.evaluate(script, None).is_err(), "{script}");
        assert_eq!(session.unit(), "mm");
        assert_eq!(session.mesh("part").unwrap().geometry_fingerprint(), before);
    }
    assert!(session
        .evaluate("part = box(1,2,3)", Some("parsec"))
        .is_err());
    assert_eq!(session.unit(), "mm");
    assert_eq!(session.mesh("part").unwrap().geometry_fingerprint(), before);
}

#[test]
fn independent_sessions_and_render_coordinates() {
    let mut session = Session::new();
    session
        .evaluate("part = box(100,50,20,at=(20,30,40))", Some("mm"))
        .unwrap();
    assert!(Session::new().inspect("part").is_err());
    let points = session.render_vertices("part").unwrap();
    let minimum = (0..3)
        .map(|a| points.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min))
        .collect::<Vec<_>>();
    let maximum = (0..3)
        .map(|a| {
            points
                .iter()
                .map(|p| p[a])
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .collect::<Vec<_>>();
    for (got, wanted) in minimum.iter().zip([-0.03, 0.03, -0.055]) {
        assert!((got - wanted).abs() < 1e-9);
    }
    for (got, wanted) in maximum.iter().zip([0.07, 0.05, -0.005]) {
        assert!((got - wanted).abs() < 1e-9);
    }
}

#[test]
fn glb_preserves_dimensions_without_double_axis_conversion() {
    let mut session = Session::new();
    session
        .evaluate("part = box(100,50,20,at=(20,30,40))", Some("mm"))
        .unwrap();
    let bytes = session.export_glb().unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
    let accessors = json["accessors"].as_array().unwrap();
    let primitive = &json["meshes"][0]["primitives"][0];
    let index = primitive["attributes"]["POSITION"].as_u64().unwrap() as usize;
    let accessor = &accessors[index];
    let mut size = [0.; 3];
    for (axis, value) in size.iter_mut().enumerate() {
        *value = accessor["max"][axis].as_f64().unwrap() - accessor["min"][axis].as_f64().unwrap();
    }
    // GLB may encode Y-up using the root transform. Its raw accessors remain
    // Z-up in metres. The frontend must honor nodes rather than map twice.
    size.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for (got, expected) in size.iter().zip([0.02, 0.05, 0.1]) {
        assert!((got - expected).abs() < 0.001);
    }
}
