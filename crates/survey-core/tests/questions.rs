use survey_core::{
    Answer, AnswerError, Choice, ChoiceSet, ModelError, NaiveDate, OptionId, Question, QuestionId,
    QuestionKind, RatingError, RatingScale, RatingValue, Survey, SurveyId, TextConstraints,
};

fn qid(value: &str) -> QuestionId {
    QuestionId::new(value).unwrap()
}

fn oid(value: &str) -> OptionId {
    OptionId::new(value).unwrap()
}

fn choice(id: &str, label: &str) -> Choice {
    Choice::new(oid(id), label).unwrap()
}

fn choices() -> ChoiceSet {
    ChoiceSet::new(vec![choice("opt-a", "是"), choice("opt-b", "否")]).unwrap()
}

fn question(id: &str, required: bool, kind: QuestionKind) -> Question {
    Question::new(qid(id), "回答问题", required, kind).unwrap()
}

fn text(value: &str) -> Answer {
    Answer::Text(value.into())
}

#[test]
fn models_all_eight_question_types_in_order() {
    let scale = RatingScale::new([
        Some("非常不满意".into()),
        Some("不满意".into()),
        Some("一般".into()),
        Some("满意".into()),
        Some("非常满意".into()),
    ])
    .unwrap();
    let items = vec![
        question("text", true, QuestionKind::Text(TextConstraints::default())),
        question("single", true, QuestionKind::SingleChoice(choices())),
        question("multiple", true, QuestionKind::MultipleChoice(choices())),
        question("boolean", true, QuestionKind::Boolean),
        question(
            "phone",
            true,
            QuestionKind::Phone(TextConstraints::default()),
        ),
        question(
            "email",
            true,
            QuestionKind::Email(TextConstraints::default()),
        ),
        question("date", true, QuestionKind::Date),
        question("rating", true, QuestionKind::Rating(scale)),
    ];
    let survey = Survey::new(SurveyId::new("demo").unwrap(), "实验", items.clone()).unwrap();
    assert_eq!(survey.questions(), items);
    assert_eq!(survey.title(), "实验");
    assert_eq!(survey.id().as_str(), "demo");
    assert_eq!(survey.question(&qid("phone")), Some(&items[4]));
    assert!(survey.question(&qid("absent")).is_none());
    let responses = [
        text("填写"),
        Answer::SingleChoice(oid("opt-b")),
        Answer::MultipleChoice(vec![oid("opt-b"), oid("opt-a")]),
        Answer::Boolean(false),
        text("13812345678"),
        text("participant+test@example.org"),
        Answer::Date(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()),
        Answer::Rating(RatingValue::Five),
    ];
    for (question, response) in survey.questions().iter().zip(responses.iter()) {
        assert_eq!(question.validate_answer(Some(response)), Ok(()));
        assert_eq!(question.validate_answer(None), Err(AnswerError::Required));
    }
}

#[test]
fn identifiers_reject_empty_whitespace_and_controls() {
    for invalid in ["", " ", "a b", "a\t", "a\n", "\0"] {
        assert!(SurveyId::new(invalid).is_err());
        assert!(QuestionId::new(invalid).is_err());
        assert!(OptionId::new(invalid).is_err());
    }
    assert_eq!("实验-01".parse::<SurveyId>().unwrap().as_str(), "实验-01");
}

#[test]
fn survey_rejects_duplicate_ids_but_allows_empty_drafts() {
    let id = SurveyId::new("experiment").unwrap();
    let q = question("dup", true, QuestionKind::Boolean);
    assert_eq!(
        Survey::new(id.clone(), "Title", vec![q.clone(), q]),
        Err(ModelError::DuplicateQuestionId(qid("dup")))
    );
    assert_eq!(
        Survey::new(id.clone(), " ", vec![]),
        Err(ModelError::BlankTitle)
    );
    assert!(
        Survey::new(id, "Draft", vec![])
            .unwrap()
            .questions()
            .is_empty()
    );
    assert_eq!(
        Question::new(qid("q"), " \t", true, QuestionKind::Date),
        Err(ModelError::BlankPrompt)
    );
}

#[test]
fn choice_sets_reject_empty_and_duplicate_options() {
    assert_eq!(ChoiceSet::new(vec![]), Err(ModelError::EmptyChoices));
    assert_eq!(
        ChoiceSet::new(vec![choice("dup", "A"), choice("dup", "B")]),
        Err(ModelError::DuplicateOptionId(oid("dup")))
    );
    assert_eq!(
        Choice::new(oid("a"), "\n "),
        Err(ModelError::BlankChoiceLabel)
    );
}

#[test]
fn choice_answers_use_stable_ids_not_labels_or_positions() {
    let first = choice("a", "标签");
    let second = choice("b", "标签"); // intentionally identical text
    let original = question(
        "q",
        true,
        QuestionKind::SingleChoice(ChoiceSet::new(vec![first.clone(), second.clone()]).unwrap()),
    );
    let reordered = question(
        "q",
        true,
        QuestionKind::SingleChoice(ChoiceSet::new(vec![second, first]).unwrap()),
    );
    let answer = Answer::SingleChoice(oid("a"));
    assert_eq!(original.validate_answer(Some(&answer)), Ok(()));
    assert_eq!(reordered.validate_answer(Some(&answer)), Ok(()));
    let QuestionKind::SingleChoice(set) = reordered.kind() else {
        panic!("wrong kind")
    };
    assert_eq!(set.choices()[0].id(), &oid("b"));
    assert_eq!(set.choice(&oid("a")).unwrap().label(), "标签");
    assert_eq!(
        reordered.validate_answer(Some(&Answer::SingleChoice(oid("标签")))),
        Err(AnswerError::UnknownOption(oid("标签")))
    );
    assert_eq!(
        reordered.validate_answer(Some(&Answer::MultipleChoice(vec![oid("a")]))),
        Err(AnswerError::WrongType {
            expected: "single-choice"
        })
    );
}

#[test]
fn multiple_selection_rejects_unknown_and_repeated_ids() {
    let q = question("q", true, QuestionKind::MultipleChoice(choices()));
    assert_eq!(
        q.validate_answer(Some(&Answer::MultipleChoice(vec![
            oid("opt-a"),
            oid("opt-a")
        ]))),
        Err(AnswerError::DuplicateSelectedOption(oid("opt-a")))
    );
    assert_eq!(
        q.validate_answer(Some(&Answer::MultipleChoice(vec![oid("missing")]))),
        Err(AnswerError::UnknownOption(oid("missing")))
    );
    assert_eq!(
        q.validate_answer(Some(&Answer::MultipleChoice(vec![]))),
        Err(AnswerError::Required)
    );
    let optional = question("q", false, QuestionKind::MultipleChoice(choices()));
    assert_eq!(
        optional.validate_answer(Some(&Answer::MultipleChoice(vec![]))),
        Ok(())
    );
}

#[test]
fn optional_answers_can_be_missing_but_wrong_types_are_not_accepted() {
    let kinds = [
        QuestionKind::Text(TextConstraints::default()),
        QuestionKind::SingleChoice(choices()),
        QuestionKind::MultipleChoice(choices()),
        QuestionKind::Boolean,
        QuestionKind::Phone(TextConstraints::default()),
        QuestionKind::Email(TextConstraints::default()),
        QuestionKind::Date,
        QuestionKind::Rating(RatingScale::default()),
    ];
    for kind in kinds {
        let optional = question("q", false, kind);
        assert_eq!(optional.validate_answer(None), Ok(()));
    }
    let q = question("q", false, QuestionKind::Boolean);
    assert_eq!(q.validate_answer(Some(&Answer::Boolean(false))), Ok(()));
    assert_eq!(
        q.validate_answer(Some(&text("false"))),
        Err(AnswerError::WrongType {
            expected: "boolean"
        })
    );
}

#[test]
fn text_constraints_count_unicode_characters_and_handle_blank_inputs() {
    let limits = TextConstraints::new(Some(2), Some(3)).unwrap();
    assert_eq!(
        (limits.min_length(), limits.max_length()),
        (Some(2), Some(3))
    );
    let required = question("q", true, QuestionKind::Text(limits));
    assert_eq!(required.validate_answer(Some(&text("上海"))), Ok(()));
    assert_eq!(
        required.validate_answer(Some(&text("四个字啊"))),
        Err(AnswerError::TooLong { max: 3 })
    );
    assert_eq!(
        required.validate_answer(Some(&text("中"))),
        Err(AnswerError::TooShort { min: 2 })
    );
    assert_eq!(
        required.validate_answer(Some(&text(" "))),
        Err(AnswerError::Required)
    );
    let optional = question("q", false, QuestionKind::Text(limits));
    assert_eq!(optional.validate_answer(Some(&text(" "))), Ok(()));
    assert_eq!(
        optional.validate_answer(Some(&text("中"))),
        Err(AnswerError::TooShort { min: 2 })
    );
    assert!(TextConstraints::new(Some(4), Some(3)).is_err());
    assert!(TextConstraints::new(None, Some(0)).is_err());
}

#[test]
fn phone_uses_text_constraints_and_keeps_string_format() {
    let limits = TextConstraints::new(None, Some(16)).unwrap();
    let q = question("q", true, QuestionKind::Phone(limits));
    for good in ["13812345678", "+8613812345678", "01234567"] {
        assert_eq!(q.validate_answer(Some(&text(good))), Ok(()));
    }
    for bad in [
        "123",
        "01234abc",
        "+",
        "+01234567",
        "+86 13812345678",
        "１３８１２３４５６７８",
    ] {
        assert_eq!(
            q.validate_answer(Some(&text(bad))),
            Err(AnswerError::InvalidPhone)
        );
    }
    let limited = question(
        "q",
        true,
        QuestionKind::Phone(TextConstraints::new(None, Some(10)).unwrap()),
    );
    assert_eq!(
        limited.validate_answer(Some(&text("13812345678"))),
        Err(AnswerError::TooLong { max: 10 })
    );
    let optional = question("q", false, QuestionKind::Phone(limits));
    assert_eq!(optional.validate_answer(Some(&text(""))), Ok(()));
}

#[test]
fn email_uses_text_constraints_and_checks_ordinary_mailboxes() {
    let q = question("q", true, QuestionKind::Email(TextConstraints::default()));
    for good in [
        "test@example.org",
        "name+tag@lab.example.edu",
        "谭淞@例子.中国",
    ] {
        assert_eq!(q.validate_answer(Some(&text(good))), Ok(()));
    }
    for bad in [
        "test",
        "@example.org",
        "test@",
        "a@b@c",
        "a @b.c",
        ".a@b.c",
        "a..b@c.d",
        "a@-b.c",
        "a<@b.c",
        "a@b..c",
    ] {
        assert_eq!(
            q.validate_answer(Some(&text(bad))),
            Err(AnswerError::InvalidEmail)
        );
    }
    let limited = question(
        "q",
        true,
        QuestionKind::Email(TextConstraints::new(None, Some(5)).unwrap()),
    );
    assert_eq!(
        limited.validate_answer(Some(&text("a@b.example"))),
        Err(AnswerError::TooLong { max: 5 })
    );
    let optional = question("q", false, QuestionKind::Email(TextConstraints::default()));
    assert_eq!(optional.validate_answer(Some(&text(""))), Ok(()));
}

#[test]
fn rating_is_exactly_one_to_five_with_per_score_labels() {
    for (index, value) in RatingValue::ALL.into_iter().enumerate() {
        assert_eq!(value.value(), index as u8 + 1);
        assert_eq!(RatingValue::try_from(value.value()), Ok(value));
    }
    for bad in [-1_i64, 0, 6, 100] {
        assert_eq!(RatingValue::try_from(bad), Err(RatingError(bad)));
    }
    assert_eq!(RatingValue::try_from(0_u8), Err(RatingError(0)));
    assert_eq!(RatingValue::try_from(6_u8), Err(RatingError(6)));
    let scale = RatingScale::new([
        Some("非常不满意".into()),
        None,
        Some("一般".into()),
        None,
        Some("非常满意".into()),
    ])
    .unwrap();
    assert_eq!(scale.label(RatingValue::One), Some("非常不满意"));
    assert_eq!(scale.label(RatingValue::Two), None);
    assert_eq!(scale.label(RatingValue::Five), Some("非常满意"));
    assert_eq!(scale.labels()[2].as_deref(), Some("一般"));
    assert_eq!(
        RatingScale::new([None, None, Some(" ".into()), None, None]),
        Err(ModelError::BlankRatingLabel { value: 3 })
    );
    let q = question("q", true, QuestionKind::Rating(scale));
    assert_eq!(
        q.validate_answer(Some(&Answer::Rating(RatingValue::One))),
        Ok(())
    );
    assert_eq!(
        q.validate_answer(Some(&text("1"))),
        Err(AnswerError::WrongType { expected: "rating" })
    );
}

#[test]
fn dates_are_real_calendar_dates_and_not_arbitrary_strings() {
    let q = question("q", true, QuestionKind::Date);
    assert!(NaiveDate::from_ymd_opt(2025, 2, 29).is_none());
    let date = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    assert_eq!(q.validate_answer(Some(&Answer::Date(date))), Ok(()));
    assert_eq!(
        q.validate_answer(Some(&text("2024-02-29"))),
        Err(AnswerError::WrongType { expected: "date" })
    );
}

#[test]
fn specialized_text_definitions_reject_impossible_lengths() {
    for required in [false, true] {
        for (min, max) in [(Some(1), Some(6)), (Some(17), None), (Some(17), Some(20))] {
            let limits = TextConstraints::new(min, max).unwrap();
            assert_eq!(
                Question::new(qid("phone"), "Phone", required, QuestionKind::Phone(limits)),
                Err(ModelError::UnsatisfiableTextLength {
                    kind: "phone",
                    min,
                    max
                })
            );
        }
        for max in [1, 2] {
            let limits = TextConstraints::new(None, Some(max)).unwrap();
            assert_eq!(
                Question::new(qid("email"), "Email", required, QuestionKind::Email(limits)),
                Err(ModelError::UnsatisfiableTextLength {
                    kind: "email",
                    min: None,
                    max: Some(max)
                })
            );
        }

        // Exact feasible boundary lengths must remain constructible.
        let short_phone = question(
            "phone",
            required,
            QuestionKind::Phone(TextConstraints::new(Some(7), Some(7)).unwrap()),
        );
        assert_eq!(short_phone.validate_answer(Some(&text("1234567"))), Ok(()));
        let long_phone = question(
            "phone",
            required,
            QuestionKind::Phone(TextConstraints::new(Some(16), Some(16)).unwrap()),
        );
        assert_eq!(
            long_phone.validate_answer(Some(&text("+123456789012345"))),
            Ok(())
        );
        let short_email = question(
            "email",
            required,
            QuestionKind::Email(TextConstraints::new(Some(3), Some(3)).unwrap()),
        );
        assert_eq!(short_email.validate_answer(Some(&text("a@b"))), Ok(()));
        let short_text = question(
            "text",
            required,
            QuestionKind::Text(TextConstraints::new(Some(0), Some(1)).unwrap()),
        );
        assert_eq!(short_text.validate_answer(Some(&text("中"))), Ok(()));
    }
}
