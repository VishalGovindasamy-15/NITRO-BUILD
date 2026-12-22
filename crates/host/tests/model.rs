use nitro_host::{model::*, Editor};
#[test]
fn fragment_preview_and_complete() {
    let mut turn = Turn::new(Editor::new(), "Make box shell and cylinder pin");
    turn.feed("[\"box shell 10").unwrap();
    assert_eq!(turn.count(), 0);
    turn.feed(" 10 4\",\"cylinder pin 4 4 10\"").unwrap();
    assert_eq!(turn.count(), 2);
    turn.feed("]").unwrap();
    let mut editor = turn.finish().unwrap().unwrap();
    assert_eq!(editor.snapshot().scene.objects.len(), 2);
    editor.undo().unwrap();
    assert!(editor.snapshot().scene.objects.is_empty());
}
#[test]
fn faults_do_not_publish() {
    for text in [
        "",
        "[]",
        "[\"set unknown x 10\"]",
        "[\"box shell 1 2 3\",",
        "[\"box shell 1 2 3\",\"clarify\"]",
        "[\"box shell nan 2 3\"]",
        "[\"box shell 1 2 3\"]garbage",
        "[\"box invented 1 2 3\"]",
    ] {
        let mut turn = Turn::new(Editor::new(), "Add shell");
        assert!(turn.feed(text).is_err() || turn.finish().is_err(), "{text}");
    }
}
#[test]
fn direct_revision_and_target() {
    let mut e = Editor::new();
    e.create_table().unwrap();
    let r = direct(&e, "Set top length to 1.2 m.").unwrap();
    e.apply(r).unwrap();
    assert_eq!(e.snapshot().scene.objects["top"].geometry.size_mm[0], 1200.);
    assert!(direct(&e, "Set top length to 1.2 m, actually 1 m.").is_none());
}

use serde_json::Value;
struct Lost;
impl Provider for Lost {
    async fn stream(
        &self,
        _: Value,
        mut emit: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        emit("[\"box hull 1 2 3\"")?;
        Err("lost".into())
    }
}
#[tokio::test]
async fn provider_loss_and_direct_bypass() {
    let original = Editor::new();
    let mut count = 0;
    let result = run(
        &Lost,
        original.clone(),
        "Build hull 1 by 2 by 3 mm",
        1,
        |_, turn| {
            count = turn.count();
            Ok(())
        },
    )
    .await;
    assert!(result.is_err());
    assert_eq!(count, 1);
    assert!(original.snapshot().scene.objects.is_empty());
    let mut e = original;
    e.create_table().unwrap();
    assert!(
        run(&Lost, e, "Set top length to 1300 mm", 1, |_, _| panic!())
            .await
            .unwrap()
            .is_some()
    );
}
struct Stalled;
impl Provider for Stalled {
    async fn stream(
        &self,
        _: Value,
        _: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        std::future::pending().await
    }
}
#[tokio::test(start_paused = true)]
async fn timeout_and_cancel() {
    let result = run(
        &Stalled,
        Editor::new(),
        "Create something 5 mm",
        1,
        |_, _| Ok(()),
    )
    .await;
    assert_eq!(result.err().as_deref(), Some("timeout"));
    let task = tokio::spawn(async {
        run(
            &Stalled,
            Editor::new(),
            "Create something 5 mm",
            1,
            |_, _| Ok(()),
        )
        .await
    });
    tokio::task::yield_now().await;
    task.abort();
    assert!(task.await.err().unwrap().is_cancelled());
}
#[tokio::test]
async fn clarify_before_inference() {
    for text in [
        "Add a sphere named marble",
        "Move unknown by 12 mm",
        "Make it larger",
    ] {
        assert!(run(&Lost, Editor::new(), text, 42, |_, _| panic!())
            .await
            .unwrap()
            .is_none());
    }
    let mut t = Turn::new(Editor::new(), "Size object");
    t.feed("[\"clarify\"]").unwrap();
    assert_eq!(t.count(), 0);
    assert!(t.finish().unwrap().is_none());
}
#[test]
fn cubes_and_explicit_position() {
    let mut t = Turn::new(
        Editor::new(),
        "Build cube frame with sides 5 mm and cube lens with sides 3 mm centered at (0,0,9) mm",
    );
    t.feed("[\"cube frame 5\",\"cube lens 3\",\"move lens 0 0 9\"]")
        .unwrap();
    let e = t.finish().unwrap().unwrap();
    assert_eq!(e.snapshot().scene.objects["lens"].transform, [0., 0., 9.]);
    assert_eq!(
        e.snapshot().scene.objects["frame"].geometry.size_mm,
        [5.; 3]
    );
}
struct Pair;
impl Provider for Pair {
    async fn stream(
        &self,
        request: Value,
        mut emit: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        assert!(!request["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("centered at"));
        emit("[\"cylinder wheel 12 12 2\",\"cylinder axle 3 3 20\"]")
    }
}
#[tokio::test]
async fn explicit_coordinates_are_bound_locally() {
    let e=run(&Pair,Editor::new(),"Add cylinder wheel 12 by 12 by 2 mm and cylinder axle 3 by 3 by 20 mm centered at (-4, 2.5, 10) mm.",23,|_,_|Ok(())).await.unwrap().unwrap();
    let s = e.snapshot();
    assert_eq!(s.scene.objects["axle"].transform, [-4., 2.5, 10.]);
    assert_eq!(s.scene.objects["wheel"].transform, [0.; 3]);
}
