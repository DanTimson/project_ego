use ego_core::{Request, run};
const CASE: &str = r#"{"width":2,"height":1,"tiles":[[1,false],[3,true]],"queries":[{"op":"path","start":[0,0],"goal":[1,0],"max_cost":3,"ignore_occupants":false},{"op":"reachable","start":[0,0],"budget":3,"ignore_occupants":false}]}"#;
#[test]
fn replay() {
    let r = Request::parse(CASE).unwrap();
    let before = format!("{r:?}");
    assert_eq!(r.execute(), r.execute());
    assert_eq!(format!("{r:?}"), before);
    assert_eq!(run(CASE).unwrap(), r#"{"results":[[[1,0]],[[0,0,0]]]}"#);
}
#[test]
fn reject() {
    for bad in [
        CASE.replace("[1,0]", "[-1,0]"),
        CASE.replace("3,true", "-3,true"),
        CASE.replace("budget", "other"),
        CASE.replace("3,true", "3,1"),
        CASE.replace("[1,0]", "[2147483647,0]"),
    ] {
        assert!(run(&bad).is_err());
    }
}
