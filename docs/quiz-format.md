# Quiz format — version 1

Quizzes are UTF-8 JSON documents, uploaded or pasted by the host. See the [complete giraffe quiz](../examples/giraffes.json) and the [formal JSON Schema](../schema/quiz-v1.schema.json) (Draft 2020-12).

```json
{
  "schemaVersion": 1,
  "title": "A small experiment",
  "description": "Optional introduction",
  "questions": [
    {
      "question": "How many neck vertebrae does a giraffe have?",
      "timeLimit": 20,
      "points": 1000,
      "answers": ["7", "14", "21", "42"],
      "correctAnswer": 0
    }
  ]
}
```

| Field | Rules |
| --- | --- |
| `schemaVersion` | Required integer, exactly `1` |
| `title` | Required, 1–120 characters |
| `description` | Optional, at most 500 characters |
| `questions` | Required, 1–100 questions |
| `question` | Required, 1–300 characters |
| `timeLimit` | Required integer, 5–120 **seconds** |
| `points` | Required integer, 1–2000 |
| `answers` | Required, 2–4 strings, each 1–160 characters |
| `correctAnswer` | Required, **zero-based** integer index into `answers` |

Titles, question text and answers cannot be whitespace-only or contain control characters. Lengths count Unicode scalar values rather than bytes. Maximum HTTP request size: 256 KiB. Unknown fields are rejected, including misspellings. JSON Schema treats integral decimal numbers as integers; the wire format requires integer tokens for Rust's integer fields (write `20`, not `20.0`).

No Markdown or HTML is interpreted. There is one correct answer per question. Question and answer ordering is preserved. There are deliberately no editor, media or account features.

Validation errors identify the affected field, e.g.:

```text
questions[1].correctAnswer: expected an index from 0 to 3
```

## Generating a quiz with an LLM

Supply the schema and ask for a JSON document conforming to OpenHoot Quiz v1. Explicitly request zero-based correct-answer indices and integer time/point fields. Verify both factual answers and generated JSON before hosting.

Do not host the source quiz JSON at a public URL if participants should not see the answer key. OpenHoot keeps uploaded answer keys server-side and only reveals the current answer when the answering phase ends.
