//! Domain types and validation for Survey experiments.
//!
//! This crate is deliberately independent of HTTP, UI and storage. The
//! questionnaire definition specifies a sequence of questions; the answer
//! types and validation allow future application layers to check responses
//! without inventing their own interpretation of the questions.

mod answer;
mod error;
mod id;
mod model;

pub use answer::Answer;
pub use chrono::NaiveDate;
pub use error::{AnswerError, ModelError, RatingError};
pub use id::{OptionId, QuestionId, SurveyId};
pub use model::{
    Choice, ChoiceSet, Question, QuestionKind, RatingScale, RatingValue, Survey, TextConstraints,
};

mod json;
pub use json::{
    JsonError, SCHEMA_VERSION, export_json, export_json_file, import_json, import_json_file,
};
