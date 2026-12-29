use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use survey_core::{
    Answer, JsonError, ModelError, OptionId, QuestionId, QuestionKind, RatingValue, SCHEMA_VERSION,
    export_json, export_json_file, import_json, import_json_file,
};

const FIXTURE: &str = include_str!("../../../examples/questionnaires/all-types.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn import_value(value: &Value) -> Result<survey_core::Survey, JsonError> {
    import_json(&value.to_string())
}

#[test]
fn all_eight_types_roundtrip_with_order_and_unicode() {
    let survey = import_json(FIXTURE).unwrap();
    assert_eq!(survey.title(), "问卷示例");
    assert_eq!(survey.questions().len(), 8);
    let questions = survey.questions();
    assert!(
        matches!(questions[0].kind(), QuestionKind::Text(c) if c.min_length() == Some(1) && c.max_length() == Some(80))
    );
    assert!(
        matches!(questions[1].kind(), QuestionKind::SingleChoice(c) if c.choices()[0].label() == "研究人员")
    );
    assert!(matches!(
        questions[2].kind(),
        QuestionKind::MultipleChoice(_)
    ));
    assert!(matches!(questions[3].kind(), QuestionKind::Boolean));
    assert!(matches!(questions[4].kind(), QuestionKind::Phone(c) if c.max_length() == Some(16)));
    assert!(matches!(questions[5].kind(), QuestionKind::Email(_)));
    assert!(matches!(questions[6].kind(), QuestionKind::Date));
    assert!(
        matches!(questions[7].kind(), QuestionKind::Rating(r) if r.label(RatingValue::Five) == Some("非常满意"))
    );
    assert!(questions[0].is_required());
    assert!(!questions[4].is_required());

    let exported = export_json(&survey).unwrap();
    assert_eq!(import_json(&exported).unwrap(), survey);
    let encoded: Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(encoded["schema_version"], SCHEMA_VERSION);
    assert_eq!(
        encoded["questions"][1]["kind"]["options"],
        fixture()["questions"][1]["kind"]["options"]
    );
    assert_eq!(
        encoded["questions"][2]["kind"]["options"],
        fixture()["questions"][2]["kind"]["options"]
    );
    assert_eq!(encoded["questions"][7]["kind"]["labels"][0]["value"], 1);
    assert_eq!(encoded["questions"][7]["kind"]["labels"][4]["value"], 5);
    assert_eq!(
        export_json(&import_json(&exported).unwrap()).unwrap(),
        exported
    );
}

#[test]
fn reordering_choices_keeps_answers_bound_to_ids() {
    let mut wire = fixture();
    let survey = import_value(&wire).unwrap();
    let answer = Answer::SingleChoice(OptionId::new("researcher").unwrap());
    let id = QuestionId::new("role").unwrap();
    survey
        .question(&id)
        .unwrap()
        .validate_answer(Some(&answer))
        .unwrap();
    wire["questions"][1]["kind"]["options"]
        .as_array_mut()
        .unwrap()
        .reverse();
    let reordered = import_value(&wire).unwrap();
    let question = reordered.question(&id).unwrap();
    question.validate_answer(Some(&answer)).unwrap();
    let QuestionKind::SingleChoice(choices) = question.kind() else {
        panic!("wrong question kind");
    };
    assert_eq!(choices.choices()[0].id().as_str(), "other");
    assert_eq!(
        choices
            .choice(&OptionId::new("researcher").unwrap())
            .unwrap()
            .label(),
        "研究人员"
    );
    assert_eq!(
        import_json(&export_json(&reordered).unwrap()).unwrap(),
        reordered
    );
}

#[test]
fn omitted_or_partial_rating_labels_roundtrip() {
    let mut wire = fixture();
    wire["questions"][7]["kind"] = json!({"type":"rating","labels":[{"value":3,"label":"一般"}]});
    let partial = import_value(&wire).unwrap();
    let QuestionKind::Rating(r) = partial.questions()[7].kind() else {
        panic!()
    };
    assert_eq!(r.label(RatingValue::Three), Some("一般"));
    assert_eq!(r.label(RatingValue::One), None);
    assert_eq!(
        import_json(&export_json(&partial).unwrap()).unwrap(),
        partial
    );
    wire["questions"][7]["kind"] = json!({"type":"rating"});
    let empty = import_value(&wire).unwrap();
    let QuestionKind::Rating(r) = empty.questions()[7].kind() else {
        panic!()
    };
    assert!(r.labels().iter().all(Option::is_none));
    assert_eq!(import_json(&export_json(&empty).unwrap()).unwrap(), empty);
}

#[test]
fn versions_types_unknown_fields_and_malformed_json_are_rejected() {
    for version in [0, 2, 99] {
        assert!(
            matches!(import_value(&json!({"schema_version":version,"future_field":"anything"})), Err(JsonError::UnsupportedVersion(v)) if v == version)
        );
    }
    for malformed in [
        "",
        "{}",
        "[1]",
        "{",
        r#"{"schema_version":1,"schema_version":1}"#,
        r#"{"schema_version":"1"}"#,
    ] {
        assert!(
            matches!(import_json(malformed), Err(JsonError::Json(_))),
            "{malformed}"
        );
    }
    for (path, value) in [
        ("/questions/0/kind/type", json!("conditional")),
        ("/questions/0/kind/type", json!("unsupported")),
        ("/questions/0/required", json!("true")),
        ("/questions/0/kind/min_length", json!(-1)),
    ] {
        let mut wire = fixture();
        *wire.pointer_mut(path).unwrap() = value;
        assert!(
            matches!(import_value(&wire), Err(JsonError::Json(_))),
            "{path}"
        );
    }
    for path in [
        "",
        "/questions/0",
        "/questions/3/kind",
        "/questions/6/kind",
        "/questions/1/kind/options/0",
        "/questions/7/kind/labels/0",
    ] {
        let mut wire = fixture();
        wire.pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), json!(true));
        assert!(
            matches!(import_value(&wire), Err(JsonError::Json(_))),
            "unknown field at {path}"
        );
    }
    let mut wire = fixture();
    wire["questions"][0]
        .as_object_mut()
        .unwrap()
        .remove("required");
    assert!(matches!(import_value(&wire), Err(JsonError::Json(_))));
}

#[test]
fn import_reuses_model_validation() {
    let mut wire = fixture();
    wire["questions"][1]["id"] = wire["questions"][0]["id"].clone();
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(ModelError::DuplicateQuestionId(_)))
    ));
    let mut wire = fixture();
    wire["questions"][1]["kind"]["options"][1]["id"] =
        wire["questions"][1]["kind"]["options"][0]["id"].clone();
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(ModelError::DuplicateOptionId(_)))
    ));
    let mut wire = fixture();
    wire["questions"][1]["kind"]["options"] = json!([]);
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(ModelError::EmptyChoices))
    ));
    let mut wire = fixture();
    wire["questions"][0]["kind"]["max_length"] = json!(0);
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(
            ModelError::InvalidTextLength { .. }
        ))
    ));
    let mut wire = fixture();
    wire["questions"][4]["kind"]["max_length"] = json!(6);
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(
            ModelError::UnsatisfiableTextLength { kind: "phone", .. }
        ))
    ));
    let mut wire = fixture();
    wire["questions"][5]["kind"]["max_length"] = json!(2);
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(
            ModelError::UnsatisfiableTextLength { kind: "email", .. }
        ))
    ));
    for path in [
        "/title",
        "/questions/0/prompt",
        "/questions/1/kind/options/0/label",
        "/questions/0/id",
        "/id",
    ] {
        let mut wire = fixture();
        *wire.pointer_mut(path).unwrap() = json!(" ");
        assert!(
            matches!(import_value(&wire), Err(JsonError::InvalidModel(_))),
            "{path}"
        );
    }
}

#[test]
fn invalid_rating_labels_are_rejected() {
    for value in [-1, 0, 6, 100] {
        let mut wire = fixture();
        wire["questions"][7]["kind"]["labels"] = json!([{"value":value,"label":"x"}]);
        assert!(matches!(
            import_value(&wire),
            Err(JsonError::InvalidRating(_))
        ));
    }
    for value in [json!(1.5), json!("1")] {
        let mut wire = fixture();
        wire["questions"][7]["kind"]["labels"] = json!([{"value":value,"label":"x"}]);
        assert!(matches!(import_value(&wire), Err(JsonError::Json(_))));
    }
    let mut wire = fixture();
    wire["questions"][7]["kind"]["labels"] =
        json!([{"value":2,"label":"x"},{"value":2,"label":"y"}]);
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::DuplicateRatingLabel(2))
    ));
    wire["questions"][7]["kind"]["labels"] = json!([{"value":2,"label":" "}]);
    assert!(matches!(
        import_value(&wire),
        Err(JsonError::InvalidModel(ModelError::BlankRatingLabel {
            value: 2
        }))
    ));
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
static NEXT: AtomicU64 = AtomicU64::new(0);

#[test]
fn file_roundtrip_and_io_errors() {
    let path = std::env::temp_dir().join(format!(
        "survey-json-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let file = scratch.0.join("questionnaire.json");
    assert!(matches!(import_json_file(&file), Err(JsonError::Io(_))));
    let survey = import_json(FIXTURE).unwrap();
    export_json_file(&file, &survey).unwrap();
    assert_eq!(import_json_file(&file).unwrap(), survey);
    let draft =
        import_value(&json!({"schema_version":1,"id":"draft","title":"Draft","questions":[]}))
            .unwrap();
    export_json_file(&file, &draft).unwrap();
    assert_eq!(import_json_file(&file).unwrap(), draft);
    assert!(matches!(
        export_json_file(scratch.0.join("missing").join("survey.json"), &survey),
        Err(JsonError::Io(_))
    ));
    fs::write(&file, [0xff]).unwrap();
    assert!(matches!(import_json_file(&file), Err(JsonError::Io(_))));
}

#[test]
fn named_json_objects_are_required_and_duplicate_keys_are_rejected() {
    let root_array = json!([1, "survey", "Survey", []]);
    assert!(matches!(import_value(&root_array), Err(JsonError::Json(_))));
    assert!(matches!(import_json("[2]"), Err(JsonError::Json(_))));

    for (path, array) in [
        ("/questions/0", json!(["a", "A", true, {"type":"boolean"}])),
        ("/questions/3/kind", json!(["boolean"])),
        ("/questions/1/kind/options/0", json!(["a", "A"])),
        ("/questions/2/kind/options/0", json!(["b", "B"])),
        ("/questions/7/kind/labels/0", json!([1, "C"])),
    ] {
        let mut wire = fixture();
        *wire.pointer_mut(path).unwrap() = array;
        assert!(
            matches!(import_value(&wire), Err(JsonError::Json(_))),
            "positional array at {path}"
        );
    }

    // The typed decoder must still see duplicate keys instead of a collapsed
    // serde_json::Value object where only the last value survives.
    for duplicate in [
        r#"{"schema_version":1,"id":"a","id":"b","title":"T","questions":[]}"#,
        r#"{"schema_version":1,"id":"s","title":"T","questions":[{"id":"a","id":"b","prompt":"Q","required":true,"kind":{"type":"boolean"}}]}"#,
        r#"{"schema_version":1,"id":"s","title":"T","questions":[{"id":"a","prompt":"Q","required":true,"kind":{"type":"single_choice","options":[{"id":"a","id":"b","label":"C"}]}}]}"#,
        r#"{"schema_version":1,"id":"s","title":"T","questions":[{"id":"a","prompt":"Q","required":true,"kind":{"type":"rating","labels":[{"value":1,"value":2,"label":"C"}]}}]}"#,
        r#"{"schema_version":1,"id":"s","title":"T","questions":[{"id":"a","prompt":"Q","required":true,"kind":{"type":"boolean","type":"date"}}]}"#,
    ] {
        assert!(
            matches!(import_json(duplicate), Err(JsonError::Json(_))),
            "{duplicate}"
        );
    }

    let path = std::env::temp_dir().join(format!(
        "survey-json-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let file = scratch.0.join("positional.json");
    fs::write(&file, root_array.to_string()).unwrap();
    assert!(matches!(import_json_file(file), Err(JsonError::Json(_))));
}
