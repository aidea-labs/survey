use crate::{OptionId, QuestionId};
use std::{error::Error, fmt};

/// A questionnaire definition would violate a model invariant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelError {
    InvalidId {
        kind: &'static str,
    },
    BlankTitle,
    BlankPrompt,
    BlankChoiceLabel,
    EmptyChoices,
    DuplicateOptionId(OptionId),
    DuplicateQuestionId(QuestionId),
    InvalidTextLength {
        min: Option<usize>,
        max: Option<usize>,
    },
    UnsatisfiableTextLength {
        kind: &'static str,
        min: Option<usize>,
        max: Option<usize>,
    },
    BlankRatingLabel {
        value: u8,
    },
}

impl fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId { kind } => {
                write!(
                    formatter,
                    "{kind} ID must not be empty or contain whitespace/control characters"
                )
            }
            Self::BlankTitle => formatter.write_str("survey title must not be blank"),
            Self::BlankPrompt => formatter.write_str("question prompt must not be blank"),
            Self::BlankChoiceLabel => formatter.write_str("choice label must not be blank"),
            Self::EmptyChoices => {
                formatter.write_str("a choice question must have at least one option")
            }
            Self::DuplicateOptionId(id) => write!(formatter, "duplicate option ID: {id}"),
            Self::DuplicateQuestionId(id) => write!(formatter, "duplicate question ID: {id}"),
            Self::InvalidTextLength { min, max } => {
                write!(
                    formatter,
                    "invalid text length bounds: min={min:?}, max={max:?}"
                )
            }
            Self::UnsatisfiableTextLength { kind, min, max } => {
                write!(
                    formatter,
                    "{kind} cannot satisfy text length bounds: min={min:?}, max={max:?}"
                )
            }
            Self::BlankRatingLabel { value } => {
                write!(formatter, "rating {value} has a blank label")
            }
        }
    }
}

impl Error for ModelError {}

/// A supplied answer does not meet the question's definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerError {
    Required,
    WrongType { expected: &'static str },
    TooShort { min: usize },
    TooLong { max: usize },
    UnknownOption(OptionId),
    DuplicateSelectedOption(OptionId),
    InvalidPhone,
    InvalidEmail,
}

impl fmt::Display for AnswerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Required => formatter.write_str("an answer is required"),
            Self::WrongType { expected } => write!(formatter, "expected a {expected} answer"),
            Self::TooShort { min } => {
                write!(formatter, "answer must contain at least {min} characters")
            }
            Self::TooLong { max } => {
                write!(formatter, "answer must contain at most {max} characters")
            }
            Self::UnknownOption(id) => write!(formatter, "unknown option ID: {id}"),
            Self::DuplicateSelectedOption(id) => {
                write!(formatter, "option selected more than once: {id}")
            }
            Self::InvalidPhone => formatter.write_str("invalid phone number syntax"),
            Self::InvalidEmail => formatter.write_str("invalid email address syntax"),
        }
    }
}

impl Error for AnswerError {}

/// A numeric rating is outside the supported range, 1 through 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatingError(pub i64);

impl fmt::Display for RatingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "rating {} is outside 1..=5", self.0)
    }
}

impl Error for RatingError {}
