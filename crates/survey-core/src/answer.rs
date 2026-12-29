use crate::model::{PHONE_MAX_DIGITS, PHONE_MIN_DIGITS};
use crate::{
    AnswerError, NaiveDate, OptionId, Question, QuestionKind, RatingValue, TextConstraints,
};
use std::collections::HashSet;

/// A participant response. Phone and email questions use the same textual
/// answer representation as ordinary text; their question kind determines
/// additional validation. A missing answer is represented by `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Text(String),
    SingleChoice(OptionId),
    MultipleChoice(Vec<OptionId>),
    Boolean(bool),
    Date(NaiveDate),
    Rating(RatingValue),
}

impl Question {
    /// Validate a participant response without modifying or normalizing its
    /// contents. A missing answer, blank text or empty multi-selection is
    /// permitted only if the question is optional. Boolean false and rating 1
    /// are ordinary answers, not a missing value.
    pub fn validate_answer(&self, answer: Option<&Answer>) -> Result<(), AnswerError> {
        let Some(answer) = answer else {
            return self.validate_missing();
        };

        match (self.kind(), answer) {
            (QuestionKind::Text(constraints), Answer::Text(value)) => {
                self.validate_text(value, constraints)
            }
            (QuestionKind::Phone(constraints), Answer::Text(value)) => self
                .validate_specialized_text(
                    value,
                    constraints,
                    valid_phone,
                    AnswerError::InvalidPhone,
                ),
            (QuestionKind::Email(constraints), Answer::Text(value)) => self
                .validate_specialized_text(
                    value,
                    constraints,
                    valid_email,
                    AnswerError::InvalidEmail,
                ),
            (QuestionKind::SingleChoice(choices), Answer::SingleChoice(id)) => {
                if choices.choice(id).is_some() {
                    Ok(())
                } else {
                    Err(AnswerError::UnknownOption(id.clone()))
                }
            }
            (QuestionKind::MultipleChoice(choices), Answer::MultipleChoice(selected)) => {
                if selected.is_empty() {
                    return self.validate_missing();
                }
                let mut seen = HashSet::new();
                for id in selected {
                    if choices.choice(id).is_none() {
                        return Err(AnswerError::UnknownOption(id.clone()));
                    }
                    if !seen.insert(id) {
                        return Err(AnswerError::DuplicateSelectedOption(id.clone()));
                    }
                }
                Ok(())
            }
            (QuestionKind::Boolean, Answer::Boolean(_))
            | (QuestionKind::Date, Answer::Date(_))
            | (QuestionKind::Rating(_), Answer::Rating(_)) => Ok(()),
            (kind, _) => Err(AnswerError::WrongType {
                expected: match kind {
                    QuestionKind::Text(_) | QuestionKind::Phone(_) | QuestionKind::Email(_) => {
                        "text"
                    }
                    QuestionKind::SingleChoice(_) => "single-choice",
                    QuestionKind::MultipleChoice(_) => "multiple-choice",
                    QuestionKind::Boolean => "boolean",
                    QuestionKind::Date => "date",
                    QuestionKind::Rating(_) => "rating",
                },
            }),
        }
    }

    fn validate_missing(&self) -> Result<(), AnswerError> {
        if self.is_required() {
            Err(AnswerError::Required)
        } else {
            Ok(())
        }
    }

    fn validate_text(&self, value: &str, constraints: &TextConstraints) -> Result<(), AnswerError> {
        if value.trim().is_empty() {
            return self.validate_missing();
        }
        let length = value.chars().count();
        if let Some(min) = constraints.min_length()
            && length < min
        {
            return Err(AnswerError::TooShort { min });
        }
        if let Some(max) = constraints.max_length()
            && length > max
        {
            return Err(AnswerError::TooLong { max });
        }
        Ok(())
    }

    fn validate_specialized_text(
        &self,
        value: &str,
        constraints: &TextConstraints,
        valid_format: impl FnOnce(&str) -> bool,
        format_error: AnswerError,
    ) -> Result<(), AnswerError> {
        self.validate_text(value, constraints)?;
        if !value.trim().is_empty() && !valid_format(value) {
            return Err(format_error);
        }
        Ok(())
    }
}

// Conservative format check, not number ownership or country validation.
// 7–15 ASCII digits, optionally prefixed by '+'; '+' numbers may not start 0.
fn valid_phone(value: &str) -> bool {
    let digits = value.strip_prefix('+').unwrap_or(value);
    (PHONE_MIN_DIGITS..=PHONE_MAX_DIGITS).contains(&digits.len())
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (!value.starts_with('+') || !digits.starts_with('0'))
}

// Basic ordinary mailbox syntax for questionnaire inputs, not RFC-complete
// parsing or proof of mailbox existence. Reject whitespace, empty parts,
// repeated '@', empty domain labels and leading/trailing hyphens.
fn valid_email(value: &str) -> bool {
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .chars()
            .all(|c| c.is_alphanumeric() || "!#$%&'*+-/=?^_`{|}~.".contains(c))
        && !domain.is_empty()
        && domain.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}
