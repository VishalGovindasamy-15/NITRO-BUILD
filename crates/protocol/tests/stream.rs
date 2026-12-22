use nitro_protocol::{check_limits, Decoder, MAX_DEPTH, MAX_RECORD};
const CORPUS: &[u8] = include_bytes!("../../../fixtures/protocol/operations.ndjson");
#[test]
fn every_byte_split_and_batched_records() {
    let mut reference = Decoder::new();
    let expected = reference.feed(CORPUS).unwrap();
    reference.finish().unwrap();
    assert_eq!(expected.len(), 3);
    for split in 0..=CORPUS.len() {
        let mut d = Decoder::new();
        let mut out = d.feed(&CORPUS[..split]).unwrap();
        out.extend(d.feed(&CORPUS[split..]).unwrap());
        d.finish().unwrap();
        assert_eq!(out, expected, "split {split}");
    }
    let mut d = Decoder::new();
    let mut out = Vec::new();
    for byte in CORPUS {
        out.extend(d.feed(&[*byte]).unwrap());
    }
    d.finish().unwrap();
    assert_eq!(out, expected);
}
#[test]
fn truncated_invalid_duplicate_and_conflicting_records() {
    let mut d = Decoder::new();
    d.feed(&CORPUS[..CORPUS.len() - 1]).unwrap();
    assert!(d.finish().is_err());
    let first = CORPUS.split_inclusive(|b| *b == b'\n').next().unwrap();
    let mut d = Decoder::new();
    assert_eq!(d.feed(first).unwrap().len(), 1);
    assert!(d.feed(first).unwrap().is_empty());
    let conflict = String::from_utf8(first.to_vec())
        .unwrap()
        .replace("100,50,20", "200,50,20");
    assert!(d.feed(conflict.as_bytes()).is_err());
    assert!(d.feed(first).is_err());
    for text in ["{\"schema\":1,\"op_id\":\"a\",\"base_rev\":0,\"op\":{\"kind\":\"import\",\"path\":\"/tmp/x\"}}\n", "{}\n", "{\"schema\":NaN}\n", "{\"schema\":1e999}\n"] {assert!(Decoder::new().feed(text.as_bytes()).is_err());}
}
#[test]
fn size_and_depth_boundaries() {
    let first = CORPUS.split_inclusive(|b| *b == b'\n').next().unwrap();
    let base = std::str::from_utf8(first).unwrap().trim_end();
    for size in [MAX_RECORD - 1, MAX_RECORD, MAX_RECORD + 1] {
        let mut text = base.to_string();
        text.push_str(&" ".repeat(size - base.len()));
        text.push('\n');
        assert_eq!(
            Decoder::new().feed(text.as_bytes()).is_ok(),
            size <= MAX_RECORD
        );
    }
    for depth in [MAX_DEPTH - 1, MAX_DEPTH, MAX_DEPTH + 1] {
        let text = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
        assert_eq!(check_limits(text.as_bytes()).is_ok(), depth <= MAX_DEPTH);
    }
    assert!(check_limits(br#"{"value":"[[[[[[[[[[[[[[[[[[[["}"#).is_ok());
}
#[test]
fn seeded_malformed_10000_zero_commits() {
    let mut seed = 0x4e4954524fu64;
    for case in 0..10000 {
        let mut input = b"{!".to_vec();
        for _ in 0..(case % 127) {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            input.push((seed >> 32) as u8);
        }
        input.push(b'\n');
        let result = std::panic::catch_unwind(|| Decoder::new().feed(&input));
        assert!(result.is_ok());
        assert!(result.unwrap().is_err());
    }
}

#[test]
fn compiled_recipes_run_on_real_kernel_without_source_injection() {
    use nitro_protocol::{compile, symbol, Operation, Record, Unit};
    let scene = nitro_domain::Scene::table(|_| Ok("unused-fixture-hash".into())).unwrap();
    let record = Record {
        schema: 1,
        op_id: "compile".into(),
        base_rev: 0,
        op: Operation::CreateBox {
            target: "x\");load(\"secret".into(),
            size: [10., 5., 2.],
            unit: Unit::Cm,
            purpose: "safe identifier".into(),
        },
    };
    let recipe = compile(&record, &scene).unwrap();
    assert!(!recipe.script.contains("load("));
    let mut kernel = nitro_geometry::Session::new();
    kernel.evaluate(&recipe.script, None).unwrap();
    assert_eq!(
        kernel.inspect(&symbol(record.op.target())).unwrap().size,
        [100., 50., 20.]
    );
    let edit = Record {
        schema: 1,
        op_id: "edit".into(),
        base_rev: 0,
        op: Operation::SetDimension {
            target: "top".into(),
            axis: 0,
            value: 1.4,
            unit: Unit::M,
        },
    };
    let compiled = compile(&edit, &scene).unwrap();
    kernel.evaluate(&compiled.script, None).unwrap();
    assert_eq!(
        kernel.inspect(&symbol("top")).unwrap().size,
        [1400., 800., 40.]
    );
    let mut stale = edit.clone();
    stale.base_rev = 99;
    assert!(compile(&stale, &scene).is_err());
    assert_eq!(
        serde_json::from_str::<Record>(&serde_json::to_string(&edit).unwrap()).unwrap(),
        edit
    );
}
