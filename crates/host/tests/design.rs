use nitro_host::{model::*, Editor};
use serde_json::Value;
struct Draft(&'static str);
impl Provider for Draft {
    async fn stream(
        &self,
        _: Value,
        mut emit: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        emit(self.0)
    }
}
#[tokio::test]
async fn user_examples() {
    let mut e = Editor::new();
    for (request,reply,expected) in [
 ("Create a wooden table with four metal legs, two metres long. Actually, make it one and a half metres.",r#"["table 2000 800 750"]"#,1500.),
 ("build table",r#"["table 1350 700 730"]"#,1350.),
 ("create a mobile stand",r#"["stand 92 110 155"]"#,92.)]{
 let before=e.snapshot().scene.objects.len();
 let mut previews=0;
 let mut built=interactive(&Draft(reply),e.clone(),request,23,|_,_|{previews+=1;Ok(())}).await.unwrap().unwrap();
 let scene=built.snapshot().scene;
 assert!(previews>1);
 assert_eq!(scene.objects.values().find(|l|l.purpose.contains("surface")||l.purpose=="Stand base").unwrap().geometry.size_mm[0],expected);
 if request.contains("wooden"){assert_eq!(scene.objects.values().filter(|l|l.purpose.contains("Metal leg")).count(),4);}
 built.undo().unwrap();assert_eq!(built.snapshot().scene.objects.len(),before);
 e=built;
 }
}
#[tokio::test]
async fn generic_parts_and_existing_objects() {
    let mut e = Editor::new();
    e.create_table().unwrap();
    let result = interactive(
        &Draft(r#"["cylinder post 50 50 200 0 0 100","ellipsoid head 80 80 80 0 0 240"]"#),
        e,
        "build a garden lamp",
        23,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    let s = result.snapshot().scene;
    assert_eq!(s.objects.len(), 7);
    assert!(s.objects.contains_key("top"));
}

#[tokio::test]
async fn shows_first_solid_while_provider_is_still_streaming() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Stream<'a>(&'a AtomicUsize);
    impl Provider for Stream<'_> {
        async fn stream(
            &self,
            _: Value,
            mut emit: impl FnMut(&str) -> Result<(), String> + Send,
        ) -> Result<(), String> {
            emit(r#"["box base 20 20 "#)?;
            assert_eq!(self.0.load(Ordering::SeqCst), 0);
            emit(r#"10 0 0 5 wood","#)?;
            assert_eq!(self.0.load(Ordering::SeqCst), 1);
            emit(r#""ellipsoid ball 10 10 10 0 0 15 glass"]"#)?;
            assert_eq!(self.0.load(Ordering::SeqCst), 2);
            Ok(())
        }
    }
    let count = AtomicUsize::new(0);
    let mut editor = interactive(
        &Stream(&count),
        Editor::new(),
        "design a sculpture",
        23,
        |_, t| {
            count.store(t.preview().snapshot().scene.objects.len(), Ordering::SeqCst);
            Ok(())
        },
    )
    .await
    .unwrap()
    .unwrap();
    assert!(editor.snapshot().scene.objects["ball"].rgba[3] < 1.);
    editor.undo().unwrap();
    assert!(editor.snapshot().scene.objects.is_empty());
}
#[tokio::test]
async fn incomplete_tail_never_commits() {
    let e = Editor::new();
    let mut seen = 0;
    assert!(interactive(
        &Draft(r#"["box stem 10 10 40 0 0 20","box"#),
        e.clone(),
        "create a lantern",
        23,
        |_, _| {
            seen += 1;
            Ok(())
        }
    )
    .await
    .is_err());
    assert_eq!(seen, 1);
    assert!(e.snapshot().scene.objects.is_empty());
}
#[tokio::test]
async fn room_and_material_edits() {
    let mut frames = 0;
    let mut e=interactive(&Draft(""),Editor::new(),"create a 5 x 6 room with windows on two sides and a sofa in the corner and a flower vase and glass table near the window",23,|_,t|{frames+=1;assert_eq!(t.count(),frames);Ok(())}).await.unwrap().unwrap();
    let scene = e.snapshot().scene;
    assert_eq!(
        scene.objects["floor"].geometry.size_mm,
        [5000., 6000., 100.]
    );
    assert_eq!(scene.objects["table_top"].material, "glass");
    assert_eq!(scene.objects["window_north"].material, "glass");
    assert_eq!(scene.objects["window_east"].material, "glass");
    assert!(scene.objects["sofa_seat"].transform[0] < 0.);
    assert_eq!(scene.objects["vase"].prerequisites, ["table_top"]);
    let old = scene.objects["sofa_seat"].mesh_hash.clone();
    let mut next = interactive(
        &Draft(""),
        e.clone(),
        "make sofa_seat red leather",
        23,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(next.snapshot().scene.objects["sofa_seat"].mesh_hash, old);
    assert_eq!(
        next.snapshot().scene.objects["sofa_seat"].material,
        "leather"
    );
    next.undo().unwrap();
    assert_eq!(
        next.snapshot().scene.objects["sofa_seat"].material,
        "fabric"
    );
    e.undo().unwrap();
    assert!(e.snapshot().scene.objects.is_empty());
}
#[tokio::test]
async fn place_on_named_surface() {
    let e = interactive(
        &Draft(r#"["table 1600 900 740"]"#),
        Editor::new(),
        "build a glass table",
        23,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(e.snapshot().scene.objects["table_top"].rgba[3] < 1.);
    let e = interactive(
        &Draft(r#"["box lamp 100 80 200 0 0 100 metal"]"#),
        e,
        "add a lamp on the table top",
        23,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(e.snapshot().scene.objects["lamp"].transform, [0., 0., 840.]);
    let e = interactive(
        &Draft(""),
        e,
        "make table_top 1.4 m long",
        23,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        e.snapshot().scene.objects["table_top"].geometry.size_mm[0],
        1400.
    );
}
#[test]
fn early_intent_is_a_real_editable_solid() {
    let e = Editor::new();
    let intent = quick_preview(&e, "create a box called base 200 by 120 by 20 mm").unwrap();
    assert_eq!(
        intent.snapshot().scene.objects["base"].geometry.size_mm,
        [200., 120., 20.]
    );
    assert!(e.snapshot().scene.objects.is_empty());
    assert!(quick_preview(&e, "move a box").is_none());
}
#[tokio::test]
async fn isolated_groups_and_sequential_furnishing() {
    let room = interactive(
        &Draft(""),
        Editor::new(),
        "create a 5x6 room with two windows",
        1,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    let table = interactive(
        &Draft(""),
        room,
        "add a glass table near the window",
        1,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    let mut e = interactive(
        &Draft(""),
        table,
        "place a flower vase on the table",
        1,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    let before = e.snapshot().scene;
    assert!(!before.objects.contains_key("table_top_2"));
    assert_eq!(before.objects["vase"].transform, [0., 2520., 857.5]);
    let pos = before.objects["table_top"].transform;
    e.patch(LayerPatch {
        target: "table_top".into(),
        base_rev: before.revision,
        position: Some([120., pos[1], pos[2]]),
        size: None,
        material: None,
        color: None,
        group: Some(true),
    })
    .unwrap();
    let after = e.snapshot().scene;
    for id in ["leg_1", "leg_2", "leg_3", "leg_4", "table_top"] {
        assert_eq!(
            after.objects[id].transform[0],
            before.objects[id].transform[0] + 120.
        );
    }
    assert_eq!(
        after.objects["floor"].transform,
        before.objects["floor"].transform
    );
}

#[tokio::test]
async fn artifact_edits() {
    let run = async |e: Editor, s: &str| {
        interactive(&Draft(r#"["table 1400 800 740"]"#), e, s, 23, |_, _| Ok(()))
            .await
            .unwrap()
            .unwrap()
    };
    let e = run(Editor::new(), "create a table full of glass").await;
    assert!(e
        .snapshot()
        .scene
        .objects
        .values()
        .all(|l| l.material == "glass"));
    let e = run(e, "change all legs to wood").await;
    assert_eq!(
        e.snapshot()
            .scene
            .objects
            .values()
            .filter(|l| l.material == "wood")
            .count(),
        4
    );
    let mut e = run(e, "conver all the legs to glass").await;
    assert_eq!(e.snapshot().scene.objects.len(), 5);
    assert!(e
        .snapshot()
        .scene
        .objects
        .values()
        .all(|l| l.material == "glass"));
    e.undo().unwrap();
    assert_eq!(e.snapshot().scene.objects["leg_2"].material, "wood");
    let e = run(e, "build a steam engine with accurate gears").await;
    let scene = e.snapshot().scene;
    let n = scene.objects.len();
    assert!(n > 25);
    assert_eq!(
        scene.objects["drive_gear"].transform[0] - scene.objects["driven_gear"].transform[0],
        180.
    );
    let e = run(e, "add smoke on top of the engine").await;
    let scene = e.snapshot().scene;
    assert_eq!(scene.objects.len(), n + 1);
    assert_eq!(
        scene.objects["smoke"].transform[0],
        scene.objects["chimney"].transform[0]
    );
    assert_eq!(scene.objects["smoke"].prerequisites, ["chimney"]);
}

struct SceneAware;
impl Provider for SceneAware {
    async fn stream(
        &self,
        request: Value,
        mut emit: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        let system = request["messages"][0]["content"].as_str().unwrap();
        assert!(system.contains("Never regenerate a support"));
        assert!(system.contains("curvature"));
        let user: Value =
            serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(user["support"], "platform");
        assert_eq!(
            user["existing_id_owner_shape_size_center_material"][0][0],
            "platform"
        );
        assert_eq!(
            user["existing_id_owner_shape_size_center_material"][0][5],
            "metal"
        );
        emit(r#"["rounded housing 80 60 50 0 0 25 plastic","torus seal 40 40 6 0 0 53 metal"]"#)
    }
}
#[tokio::test]
async fn global_skill_preserves_scene_across_domains() {
    let base = interactive(
        &Draft(r#"["box platform 200 200 30 0 0 15 metal"]"#),
        Editor::new(),
        "build a platform",
        23,
        |_, _| Ok(()),
    )
    .await
    .unwrap()
    .unwrap();
    let before = base.snapshot().scene;
    let request = "add a sensor on the platform";
    assert!(quick_preview(&base, request).is_none());
    let mut result = interactive(&SceneAware, base.clone(), request, 23, |_, _| Ok(()))
        .await
        .unwrap()
        .unwrap();
    let after = result.snapshot().scene;
    assert_eq!(after.objects.len(), 3);
    assert_eq!(after.objects["housing"].transform, [0., 0., 55.]);
    assert_eq!(after.objects["housing"].prerequisites, ["platform"]);
    assert_eq!(after.objects["seal"].transform[2], 83.);
    assert_eq!(
        serde_json::to_value(&after.objects["platform"]).unwrap(),
        serde_json::to_value(&before.objects["platform"]).unwrap()
    );
    result.undo().unwrap();
    assert_eq!(result.snapshot().scene.objects.len(), 1);
    let wrong = Draft(r#"["box platform 200 200 30 0 0 15 metal"]"#);
    assert!(interactive(&wrong, base, request, 23, |_, _| Ok(()))
        .await
        .is_err());
}
