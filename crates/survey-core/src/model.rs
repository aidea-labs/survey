use crate::{ModelError, OptionId, QuestionId, RatingError, SurveyId};
use std::collections::HashSet;

pub(crate) const PHONE_MIN_DIGITS: usize = 7;
pub(crate) const PHONE_MAX_DIGITS: usize = 15;
const EMAIL_MIN_LENGTH: usize = 3; // "a@b" is the shortest supported mailbox.

/// Ordered questionnaire definition. An empty question sequence is allowed for
/// drafts; question IDs must be unique within the questionnaire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Survey {
    id: SurveyId,
    title: String,
    questions: Vec<Question>,
}

impl Survey {
    pub fn new(
        id: SurveyId,
        title: impl Into<String>,
        questions: Vec<Question>,
    ) -> Result<Self, ModelError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(ModelError::BlankTitle);
        }
        let mut ids = HashSet::new();
        for question in &questions {
            if !ids.insert(question.id()) {
                return Err(ModelError::DuplicateQuestionId(question.id().clone()));
            }
        }
        Ok(Self {
            id,
            title,
            questions,
        })
    }

    pub fn id(&self) -> &SurveyId {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    pub fn question(&self, id: &QuestionId) -> Option<&Question> {
        self.questions.iter().find(|question| question.id() == id)
    }
}

/// A question has a stable ID, prompt, required flag and exactly one kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    id: QuestionId,
    prompt: String,
    required: bool,
    kind: QuestionKind,
}

impl Question {
    pub fn new(
        id: QuestionId,
        prompt: impl Into<String>,
        required: bool,
        kind: QuestionKind,
    ) -> Result<Self, ModelError> {
        let prompt = prompt.into();
        if prompt.trim().is_empty() {
            return Err(ModelError::BlankPrompt);
        }
        // Even optional specialized questions must permit a valid nonblank
        // response; omission is not a substitute for a sensible definition.
        match &kind {
            QuestionKind::Phone(constraints) => constraints.validate_possible_length(
                "phone",
                PHONE_MIN_DIGITS,
                Some(PHONE_MAX_DIGITS + 1), // optional international '+' prefix
            )?,
            QuestionKind::Email(constraints) => {
                constraints.validate_possible_length("email", EMAIL_MIN_LENGTH, None)?
            }
            _ => {}
        }
        Ok(Self {
            id,
            prompt,
            required,
            kind,
        })
    }

    pub fn id(&self) -> &QuestionId {
        &self.id
    }

    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    pub fn is_required(&self) -> bool {
        self.required
    }

    pub fn kind(&self) -> &QuestionKind {
        &self.kind
    }
}

/// The supported first-version question types. Specialized phone and email
/// input reuse the same text constraints and string answer representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    Text(TextConstraints),
    SingleChoice(ChoiceSet),
    MultipleChoice(ChoiceSet),
    Boolean,
    Phone(TextConstraints),
    Email(TextConstraints),
    Date,
    Rating(RatingScale),
}

/// Optional minimum and maximum text lengths, counted in Unicode scalar
/// values (not bytes). Requiredness is controlled by the enclosing question.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextConstraints {
    min_length: Option<usize>,
    max_length: Option<usize>,
}

impl TextConstraints {
    pub fn new(min_length: Option<usize>, max_length: Option<usize>) -> Result<Self, ModelError> {
        if max_length == Some(0)
            || matches!((min_length, max_length), (Some(min), Some(max)) if min > max)
        {
            return Err(ModelError::InvalidTextLength {
                min: min_length,
                max: max_length,
            });
        }
        Ok(Self {
            min_length,
            max_length,
        })
    }

    pub fn min_length(&self) -> Option<usize> {
        self.min_length
    }

    pub fn max_length(&self) -> Option<usize> {
        self.max_length
    }

    fn validate_possible_length(
        &self,
        kind: &'static str,
        shortest: usize,
        longest: Option<usize>,
    ) -> Result<(), ModelError> {
        if self.max_length.is_some_and(|max| max < shortest)
            || matches!((self.min_length, longest), (Some(min), Some(max)) if min > max)
        {
            return Err(ModelError::UnsatisfiableTextLength {
                kind,
                min: self.min_length,
                max: self.max_length,
            });
        }
        Ok(())
    }
}

/// One displayed choice. Its identity does not depend on its text or location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    id: OptionId,
    label: String,
}

impl Choice {
    pub fn new(id: OptionId, label: impl Into<String>) -> Result<Self, ModelError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(ModelError::BlankChoiceLabel);
        }
        Ok(Self { id, label })
    }

    pub fn id(&self) -> &OptionId {
        &self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

/// A nonempty, ordered set of choices with unique IDs. Display labels need not
/// be unique: answers identify an option only by its stable ID. Reordering the
/// vector does not change those identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceSet {
    choices: Vec<Choice>,
}

impl ChoiceSet {
    pub fn new(choices: Vec<Choice>) -> Result<Self, ModelError> {
        if choices.is_empty() {
            return Err(ModelError::EmptyChoices);
        }
        let mut ids = HashSet::new();
        for choice in &choices {
            if !ids.insert(choice.id()) {
                return Err(ModelError::DuplicateOptionId(choice.id().clone()));
            }
        }
        Ok(Self { choices })
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    pub fn choice(&self, id: &OptionId) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.id() == id)
    }
}

/// Exactly five integer rating choices, ordered from 1 to 5.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RatingValue {
    One = 1,
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
}

impl RatingValue {
    pub const ALL: [Self; 5] = [Self::One, Self::Two, Self::Three, Self::Four, Self::Five];

    pub const fn value(self) -> u8 {
        self as u8
    }

    const fn index(self) -> usize {
        self.value() as usize - 1
    }
}

impl TryFrom<i64> for RatingValue {
    type Error = RatingError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            5 => Ok(Self::Five),
            _ => Err(RatingError(value)),
        }
    }
}

impl TryFrom<u8> for RatingValue {
    type Error = RatingError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::try_from(i64::from(value))
    }
}

impl From<RatingValue> for u8 {
    fn from(value: RatingValue) -> Self {
        value.value()
    }
}

/// An optional label for each of the five rating values. Slots correspond to
/// 1..=5, not to an arbitrarily ordered list of choices.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RatingScale {
    labels: [Option<String>; 5],
}

impl RatingScale {
    pub fn new(labels: [Option<String>; 5]) -> Result<Self, ModelError> {
        for value in RatingValue::ALL {
            if labels[value.index()]
                .as_ref()
                .is_some_and(|label| label.trim().is_empty())
            {
                return Err(ModelError::BlankRatingLabel {
                    value: value.value(),
                });
            }
        }
        Ok(Self { labels })
    }

    pub fn label(&self, value: RatingValue) -> Option<&str> {
        self.labels[value.index()].as_deref()
    }

    /// Individual label slots in ascending numeric order (1 through 5).
    pub fn labels(&self) -> &[Option<String>; 5] {
        &self.labels
    }
}
