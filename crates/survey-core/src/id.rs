use crate::ModelError;
use std::fmt;

// Distinct ID types prevent accidentally substituting a question ID for a choice
// ID. Identity is supplied by the caller and never derived from a label or index.
macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident, $kind:literal) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Accepts a non-empty identifier without whitespace or control
            /// characters. The original identifier is retained exactly.
            pub fn new(value: impl Into<String>) -> Result<Self, ModelError> {
                let value = value.into();
                if value.is_empty() || value.chars().any(|c| c.is_whitespace() || c.is_control()) {
                    return Err(ModelError::InvalidId { kind: $kind });
                }
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl std::str::FromStr for $name {
            type Err = ModelError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }
    };
}

id_type!(
    /// Stable identifier for a questionnaire.
    SurveyId,
    "survey"
);
id_type!(
    /// Stable identifier for a question within a questionnaire.
    QuestionId,
    "question"
);
id_type!(
    /// Stable identifier for an option within one choice question.
    OptionId,
    "option"
);
