//! Versioned questionnaire-definition interchange. Domain constructors remain
//! the only way to create validated models; wire types are kept private.

use crate::{
    Choice, ChoiceSet, ModelError, OptionId, Question, QuestionId, QuestionKind, RatingError,
    RatingScale, RatingValue, Survey, SurveyId, TextConstraints,
};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{error::Error, fmt, fs, io, marker::PhantomData, path::Path};

/// The current questionnaire JSON schema version.
pub const SCHEMA_VERSION: u64 = 1;

/// A failed questionnaire-definition import or export.
#[derive(Debug)]
pub enum JsonError {
    Io(io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u64),
    InvalidModel(ModelError),
    InvalidRating(RatingError),
    DuplicateRatingLabel(u8),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "questionnaire file error: {error}"),
            Self::Json(error) => write!(f, "invalid questionnaire JSON: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported questionnaire schema version: {version}")
            }
            Self::InvalidModel(error) => write!(f, "invalid questionnaire: {error}"),
            Self::InvalidRating(error) => write!(f, "invalid questionnaire rating: {error}"),
            Self::DuplicateRatingLabel(value) => write!(f, "duplicate label for rating {value}"),
        }
    }
}

impl Error for JsonError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Json(e) => Some(e),
            Self::InvalidModel(e) => Some(e),
            Self::InvalidRating(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for JsonError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<serde_json::Error> for JsonError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
impl From<ModelError> for JsonError {
    fn from(value: ModelError) -> Self {
        Self::InvalidModel(value)
    }
}
impl From<RatingError> for JsonError {
    fn from(value: RatingError) -> Self {
        Self::InvalidRating(value)
    }
}

// Serde's derived struct decoder also accepts positional sequences. JSON v1
// requires named objects instead. Request a map explicitly, then delegate the
// map itself to the original typed decoder (including duplicate-field checks).
struct ObjectOnly<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for ObjectOnly<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = ObjectOnly<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object with named fields")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(ObjectOnly)
            }
        }
        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    ObjectOnly::deserialize(d).map(|wrapped| wrapped.0)
}

fn object_list<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Vec::<ObjectOnly<T>>::deserialize(d)
        .map(|items| items.into_iter().map(|wrapped| wrapped.0).collect())
}

// Read the version before attempting to interpret any version-specific fields.
#[derive(Deserialize)]
struct Header {
    schema_version: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SurveyV1 {
    schema_version: u64,
    id: String,
    title: String,
    #[serde(deserialize_with = "object_list")]
    questions: Vec<QuestionV1>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct QuestionV1 {
    id: String,
    prompt: String,
    required: bool,
    #[serde(deserialize_with = "object")]
    kind: KindV1,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum KindV1 {
    Text {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_length: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_length: Option<usize>,
    },
    SingleChoice {
        #[serde(deserialize_with = "object_list")]
        options: Vec<ChoiceV1>,
    },
    MultipleChoice {
        #[serde(deserialize_with = "object_list")]
        options: Vec<ChoiceV1>,
    },
    Boolean {},
    Phone {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_length: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_length: Option<usize>,
    },
    Email {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_length: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_length: Option<usize>,
    },
    Date {},
    Rating {
        #[serde(
            default,
            skip_serializing_if = "Vec::is_empty",
            deserialize_with = "object_list"
        )]
        labels: Vec<RatingLabelV1>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ChoiceV1 {
    id: String,
    label: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RatingLabelV1 {
    value: i64,
    label: String,
}

fn import_choices(options: Vec<ChoiceV1>) -> Result<ChoiceSet, JsonError> {
    let choices = options
        .into_iter()
        .map(|option| Choice::new(OptionId::new(option.id)?, option.label))
        .collect::<Result<Vec<_>, ModelError>>()?;
    Ok(ChoiceSet::new(choices)?)
}

fn import_kind(kind: KindV1) -> Result<QuestionKind, JsonError> {
    Ok(match kind {
        KindV1::Text {
            min_length,
            max_length,
        } => QuestionKind::Text(TextConstraints::new(min_length, max_length)?),
        KindV1::SingleChoice { options } => QuestionKind::SingleChoice(import_choices(options)?),
        KindV1::MultipleChoice { options } => {
            QuestionKind::MultipleChoice(import_choices(options)?)
        }
        KindV1::Boolean {} => QuestionKind::Boolean,
        KindV1::Phone {
            min_length,
            max_length,
        } => QuestionKind::Phone(TextConstraints::new(min_length, max_length)?),
        KindV1::Email {
            min_length,
            max_length,
        } => QuestionKind::Email(TextConstraints::new(min_length, max_length)?),
        KindV1::Date {} => QuestionKind::Date,
        KindV1::Rating { labels } => {
            let mut slots: [Option<String>; 5] = Default::default();
            for entry in labels {
                let value = RatingValue::try_from(entry.value)?.value();
                let slot = &mut slots[usize::from(value - 1)];
                if slot.is_some() {
                    return Err(JsonError::DuplicateRatingLabel(value));
                }
                *slot = Some(entry.label);
            }
            QuestionKind::Rating(RatingScale::new(slots)?)
        }
    })
}

fn export_choices(choices: &ChoiceSet) -> Vec<ChoiceV1> {
    choices
        .choices()
        .iter()
        .map(|choice| ChoiceV1 {
            id: choice.id().as_str().to_owned(),
            label: choice.label().to_owned(),
        })
        .collect()
}

fn export_kind(kind: &QuestionKind) -> KindV1 {
    match kind {
        QuestionKind::Text(c) => KindV1::Text {
            min_length: c.min_length(),
            max_length: c.max_length(),
        },
        QuestionKind::SingleChoice(c) => KindV1::SingleChoice {
            options: export_choices(c),
        },
        QuestionKind::MultipleChoice(c) => KindV1::MultipleChoice {
            options: export_choices(c),
        },
        QuestionKind::Boolean => KindV1::Boolean {},
        QuestionKind::Phone(c) => KindV1::Phone {
            min_length: c.min_length(),
            max_length: c.max_length(),
        },
        QuestionKind::Email(c) => KindV1::Email {
            min_length: c.min_length(),
            max_length: c.max_length(),
        },
        QuestionKind::Date => KindV1::Date {},
        QuestionKind::Rating(scale) => KindV1::Rating {
            labels: RatingValue::ALL
                .into_iter()
                .filter_map(|value| {
                    scale.label(value).map(|label| RatingLabelV1 {
                        value: i64::from(value.value()),
                        label: label.to_owned(),
                    })
                })
                .collect(),
        },
    }
}

/// Import a versioned questionnaire definition from UTF-8 JSON. Unknown fields,
/// unsupported versions or kinds, and invalid model invariants are errors.
pub fn import_json(json: &str) -> Result<Survey, JsonError> {
    let ObjectOnly(header): ObjectOnly<Header> = serde_json::from_str(json)?;
    if header.schema_version != SCHEMA_VERSION {
        return Err(JsonError::UnsupportedVersion(header.schema_version));
    }
    let ObjectOnly(wire): ObjectOnly<SurveyV1> = serde_json::from_str(json)?;
    let questions = wire
        .questions
        .into_iter()
        .map(|q| {
            Ok(Question::new(
                QuestionId::new(q.id)?,
                q.prompt,
                q.required,
                import_kind(q.kind)?,
            )?)
        })
        .collect::<Result<Vec<_>, JsonError>>()?;
    Ok(Survey::new(SurveyId::new(wire.id)?, wire.title, questions)?)
}

/// Export a validated questionnaire to readable versioned JSON. Question and
/// option order are preserved. Rating labels are emitted in numeric order.
pub fn export_json(survey: &Survey) -> Result<String, JsonError> {
    let wire = SurveyV1 {
        schema_version: SCHEMA_VERSION,
        id: survey.id().as_str().to_owned(),
        title: survey.title().to_owned(),
        questions: survey
            .questions()
            .iter()
            .map(|q| QuestionV1 {
                id: q.id().as_str().to_owned(),
                prompt: q.prompt().to_owned(),
                required: q.is_required(),
                kind: export_kind(q.kind()),
            })
            .collect(),
    };
    Ok(serde_json::to_string_pretty(&wire)?)
}

/// Read and validate a questionnaire JSON file.
pub fn import_json_file(path: impl AsRef<Path>) -> Result<Survey, JsonError> {
    import_json(&fs::read_to_string(path)?)
}

/// Encode then write a questionnaire JSON file, replacing an existing file.
/// This is an ordinary file write, not an atomic database transaction.
pub fn export_json_file(path: impl AsRef<Path>, survey: &Survey) -> Result<(), JsonError> {
    let json = export_json(survey)?;
    fs::write(path, json + "\n")?;
    Ok(())
}
