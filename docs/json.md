# Questionnaire JSON (version 1)

A researcher can create a UTF-8 JSON questionnaire by editing the sample
[`examples/questionnaires/all-types.json`](../examples/questionnaires/all-types.json).
It contains all eight supported question types. The versioned format stores a
questionnaire definition, not participant responses or database records.

## Top-level fields

Required fields:

- `schema_version`: integer `1`.
- `id`: stable, nonblank questionnaire ID with no whitespace or control characters.
- `title`: nonblank displayed title.
- `questions`: ordered array of question objects (empty is allowed for a draft).

Every question requires `id` (unique within the questionnaire), `prompt`
(nonblank text), `required` (Boolean) and `kind` (a tagged object).

## Question kinds

| `kind.type` | Additional fields |
| --- | --- |
| `text` | Optional integer `min_length`, `max_length` |
| `single_choice` | Nonempty `options` array of objects with `id`, `label` |
| `multiple_choice` | Same ordered `options` array |
| `boolean` | None |
| `phone` | Same optional text length bounds; 7–15 digits, optional international + prefix |
| `email` | Same optional text length bounds; mailbox syntax validation |
| `date` | None; core answers use a calendar date (no time zone) |
| `rating` | Optional `labels` array of objects with integer `value` (1–5) and nonblank `label` |

Text bounds count Unicode scalar values. Omitted or null bounds are unbounded
subject to the kind's own syntax requirements. IDs are not display labels or
array indices. Changing the order of options does not change which answer
represents which option. Rating labels may appear in any order on import; each
numeric value appears at most once, and omitted values remain unlabeled.

## Rust API

```rust
use survey_core::{export_json_file, import_json_file};

let survey = import_json_file("examples/questionnaires/all-types.json")?;
export_json_file("questionnaire-copy.json", &survey)?;
# Ok::<(), survey_core::JsonError>(())
```

Use `import_json(&str)` and `export_json(&Survey)` for in-memory strings.
All imports use the validated core constructors. Unsupported schema versions,
unknown fields or kinds (including conditional questions), duplicate IDs,
invalid rating labels, contradictions in question constraints, and malformed
JSON produce errors rather than silently dropping data. File I/O errors are
returned separately. Export creates/replaces a file; it is not atomic storage.
It preserves question and option order and emits rating labels in numeric order.
Export/import round trips preserve the questionnaire model, not the original
JSON whitespace, object field order, or optional-null field spelling.

See [core types and answer validation](core.md) for the underlying model.
