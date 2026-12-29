# Core questionnaire model

`survey-core` is a Rust library with no dependency on the web server, browser,
database or serialization format. It models questionnaire definitions and checks
participant responses. No files or network services are required to use it.

## Question and answer types

| Question kind | Answer |
| --- | --- |
| Text (fill-in) | String |
| Single choice | One option ID |
| Multiple choice | List of distinct option IDs |
| Boolean (true/false) | Boolean |
| Phone | String, with phone syntax validation |
| Email | String, with email syntax validation |
| Date | `chrono::NaiveDate` |
| Rating | `RatingValue`, an integer enum from 1 to 5 |

Every question has an ID, prompt, required flag and one kind. Survey IDs,
question IDs and option IDs have distinct Rust types. IDs are nonempty and
cannot contain whitespace or control characters. Question IDs are unique in
a questionnaire and option IDs are unique within their choice set. Questions
and choices preserve their display order. Answer identities remain unchanged
if choices are reordered or labels are edited; labels are not IDs.

An empty questionnaire can be represented as a draft. An individual choice
question must have at least one choice. Titles, prompts and provided labels
cannot be blank. A rating uses five optional label slots indexed by its actual
numeric value, not its display text. Zero and six are invalid ratings.

Text, phone and email share optional length constraints, measured in Unicode
scalar values. In addition, a phone value must contain 7–15 ASCII digits with
an optional initial `+`; a number prefixed with `+` cannot begin with zero.
This deliberately checks syntax without verifying telephone ownership or country
rules. An email uses ordinary mailbox syntax, including common international
letters and plus tags; it is not an RFC-complete parser and does not verify
that the mailbox exists. Neither specialized text validator silently
normalizes the original answer. Definitions with impossible length bounds are
rejected for both required and optional questions: a phone can be 7–16
characters including its optional international prefix, and a supported email
is at least three characters (for example, `a@b`).

A missing answer is represented by `None`. Blank text and an empty multiple
selection are also treated as missing for validation. They are allowed only
for optional questions. False, a real calendar date and rating 1 are valid
answers, not missing values. Option IDs must exist in the question, and
multiple-choice answers cannot select the same ID twice.

## Example

```rust
use survey_core::{Answer, Question, QuestionId, QuestionKind};

let question = Question::new(
    QuestionId::new("consent")?,
    "Do you agree to participate?",
    true,
    QuestionKind::Boolean,
)?;

question.validate_answer(Some(&Answer::Boolean(false)))?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The result checks the answer against the question definition, not whether a
participant selected a desired response. Serialization and storage are
separate layers.
