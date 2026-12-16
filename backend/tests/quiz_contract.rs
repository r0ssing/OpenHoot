use openhoot::quiz::Quiz;
use serde_json::{Value, json};

#[test]
fn schema_and_backend_agree() {
    let schema: Value =
        serde_json::from_str(include_str!("../../schema/quiz-v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let base: Value = serde_json::from_str(include_str!("../../examples/giraffes.json")).unwrap();
    let mut fixtures = vec![(base.clone(), true)];
    for (pointer, value) in [
        ("/schemaVersion", json!(2)),
        ("/title", json!(" ")),
        ("/title", json!("a\nb")),
        ("/title", json!("x".repeat(121))),
        ("/description", json!("x".repeat(501))),
        ("/questions", json!([])),
        ("/questions/0/question", json!("")),
        ("/questions/0/timeLimit", json!(4)),
        ("/questions/0/timeLimit", json!(121)),
        ("/questions/0/timeLimit", json!(5.5)),
        ("/questions/0/points", json!(0)),
        ("/questions/0/points", json!(2001)),
        ("/questions/0/answers", json!(["one"])),
        ("/questions/0/answers", json!(["1", "2", "3", "4", "5"])),
        ("/questions/0/answers/0", json!(" ")),
        ("/questions/0/correctAnswer", json!(4)),
        ("/questions/0/correctAnswer", json!(-1)),
    ] {
        let mut fixture = base.clone();
        *fixture.pointer_mut(pointer).unwrap() = value;
        fixtures.push((fixture, false));
    }
    let mut two = base.clone();
    two["questions"][0]["answers"] = json!(["one", "two"]);
    fixtures.push((two.clone(), false));
    two["questions"][0]["correctAnswer"] = json!(1);
    fixtures.push((two, true));
    let mut unknown = base.clone();
    unknown["typo"] = json!(true);
    fixtures.push((unknown, false));
    let mut missing = base.clone();
    missing.as_object_mut().unwrap().remove("title");
    fixtures.push((missing, false));
    let mut minimal = base.clone();
    minimal.as_object_mut().unwrap().remove("description");
    fixtures.push((minimal, true));
    for (fixture, expected) in fixtures {
        let rust =
            serde_json::from_value::<Quiz>(fixture.clone()).is_ok_and(|q| q.validate().is_ok());
        assert_eq!(validator.is_valid(&fixture), expected, "schema: {fixture}");
        assert_eq!(rust, expected, "Rust: {fixture}");
    }
}
