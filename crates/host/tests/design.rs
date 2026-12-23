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
