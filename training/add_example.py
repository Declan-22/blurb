#!/usr/bin/env python3
"""
Helper to build and validate `training/blurb_dataset.jsonl` for `blurb-qwen-lora-gguf.ipynb`.

Usage:
  1. Paste an example into `training/example_template.md` and run:
       python training/add_example.py training/example_template.md
  2. Validate the entire dataset before uploading to Google Drive:
       python training/add_example.py --validate
"""

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATASET_PATH = ROOT / "blurb_dataset.jsonl"

# Kept 1:1 identical with `BLURB_SYSTEM_PROMPT` in `src/enhance.rs`
BLURB_SYSTEM_PROMPT = (
    "You turn spoken transcripts and optional rough notes into clean, well-structured Markdown notes.\n"
    "- Headings: Use `## Heading` for major topics and `### Subheading` when a section has multiple distinct subtopics. "
    "Never use `# ` or predetermined boilerplate headers—derive every heading purely from the content (plus any headings from the rough notes).\n"
    "- Bullets: Write complete, readable 1-2 sentence `- ` bullets that preserve concrete examples, analogies, names, numbers, dates, and decisions. "
    "Use `  - ` (max 1 level of nesting) only for supporting details or expanding a user's rough note.\n"
    "- Checklists: Use `- [ ] Task` strictly inside `## Action Items` or `## Next Steps` when real tasks or commitments exist "
    "(prefix with `**Owner:**` when known, e.g. `**Me:**` or `**Jake:**`). Omit action sections entirely if no tasks were mentioned.\n"
    "- Emphasis: Use `**bold**` selectively for short lead-ins (`**Grading Criteria:**`), task owners, and key terms—never bold whole sentences.\n"
    "- Style: Write strictly in 3rd-person or impersonal note style (never use `I`, `me`, `my`, `we`, `us`, `our`, `you`, `your` in note prose). "
    "Never include verbatim speech quotes or Markdown tables.\n"
    "- Dates & Noise: Resolve explicit relative dates using the provided recording Date (e.g. \"Thursday, Dec 17\") without inventing unstated dates. "
    "Strip filler words, false starts, and banter, and keep only final decisions when speakers self-correct."
)

FIRST_SECOND_PERSON_RE = re.compile(
    r"\b(I|me|my|mine|we|us|our|ours|you|your|yours)\b", re.IGNORECASE
)


def extract_rough_directives(rough_notes: str) -> str:
    """Mirror `build_prompt_parts()` in `src/enhance.rs` 1:1."""
    rough_headings: list[str] = []
    rough_questions: list[str] = []
    for raw_line in rough_notes.splitlines():
        line = raw_line.strip()
        if not line or line == "(none)":
            continue
        hc = len(line) - len(line.lstrip("#"))
        if 1 <= hc <= 6 and len(line) > hc and line[hc] == " ":
            clean = line[hc + 1 :].strip().rstrip(":").strip()
            if clean:
                rough_headings.append(f"`## {clean}`")
        elif line.endswith(":") and not line.startswith("-") and len(line) <= 72:
            clean = line.rstrip(":").strip()
            if clean:
                rough_headings.append(f"`## {clean}`")
        elif line.endswith("?"):
            rough_questions.append(line)
    out = ""
    if rough_headings:
        out += (
            "\nRequired Sections from Rough Notes (must include as ## headings): "
            + ", ".join(rough_headings)
        )
    if rough_questions:
        out += (
            "\nQuestions from Rough Notes (answer each directly in the notes): "
            + " | ".join(rough_questions)
        )
    return out


def build_user_prompt(date: str, title: str, rough_notes: str, transcript: str) -> str:
    date_str = date.strip() or "Monday, Dec 14, 2026"
    title_str = title.strip() or "Untitled note"
    notes_str = rough_notes.strip() or "(none)"
    transcript_str = transcript.strip() or "(no transcript recorded)"
    directive = extract_rough_directives(notes_str)
    return (
        f"Date: {date_str}\n"
        f"Title: {title_str}\n"
        f"Rough Notes:\n{notes_str}{directive}\n\n"
        f"Transcript:\n{transcript_str}"
    )


def make_record(date: str, title: str, rough_notes: str, transcript: str, output: str) -> dict:
    return {
        "messages": [
            {"role": "system", "content": BLURB_SYSTEM_PROMPT},
            {
                "role": "user",
                "content": build_user_prompt(date, title, rough_notes, transcript),
            },
            {"role": "assistant", "content": output.strip()},
        ]
    }


def _norm_key(s: str) -> str:
    return " ".join(re.sub(r"[^a-zA-Z0-9\s]", "", s).split()).lower()


def lint_output(output: str, title: str = "") -> list[str]:
    warnings: list[str] = []
    lines = output.strip().splitlines()
    if not lines:
        return ["Assistant output is empty."]
    if not lines[0].startswith("## "):
        warnings.append(f"First line should start with `## `, got: {lines[0][:50]!r}")
    elif title and _norm_key(lines[0][3:]) == _norm_key(title):
        warnings.append(f"First heading duplicates note Title `{title}`.")

    for idx, line in enumerate(lines, 1):
        stripped = line.lstrip(" ")
        leading = len(line) - len(stripped)
        if stripped.startswith("# "):
            warnings.append(f"Line {idx}: Uses `# ` (reserved for UI note title).")
        if stripped.startswith("#### "):
            warnings.append(f"Line {idx}: Uses `#### ` (max heading depth is `### `).")
        if leading >= 4 and (stripped.startswith("- ") or stripped.startswith("* ")):
            warnings.append(f"Line {idx}: Indented {leading} spaces (max 1 nested level = 2 spaces).")
        if re.match(r"^\|.+\|$", stripped):
            warnings.append(f"Line {idx}: Contains a Markdown table (disallowed in v1).")
        # Allow `**Me:**` strictly as a checklist owner tag and proper brand names like `Find My`
        prose = re.sub(r"^- \[[ xX]\] \*\*Me:\*\*", "", stripped)
        prose = re.sub(r"\bFind My\b", "", prose)
        if m := FIRST_SECOND_PERSON_RE.search(prose):
            warnings.append(f"Line {idx}: Found 1st/2nd-person pronoun `{m.group(0)}` in: {stripped[:80]}")
    return warnings


def parse_template_file(path: Path) -> tuple[str, str, str, str, str]:
    text = path.read_text(encoding="utf-8")
    sections = {}
    current = None
    buf: list[str] = []
    for line in text.splitlines():
        m = re.match(r"^===\s*(DATE|TITLE|ROUGH NOTES|TRANSCRIPT|OUTPUT)\s*===$", line.strip())
        if m:
            if current is not None:
                sections[current] = "\n".join(buf).strip()
            current = m.group(1)
            buf = []
        else:
            if current is not None:
                buf.append(line)
    if current is not None:
        sections[current] = "\n".join(buf).strip()

    missing = [k for k in ("DATE", "TITLE", "TRANSCRIPT", "OUTPUT") if not sections.get(k)]
    if missing:
        raise ValueError(f"Missing required sections in {path.name}: {', '.join(missing)}")
    return (
        sections["DATE"],
        sections["TITLE"],
        sections.get("ROUGH NOTES", "(none)"),
        sections["TRANSCRIPT"],
        sections["OUTPUT"],
    )


def validate_dataset(path: Path) -> int:
    if not path.exists():
        print(f"Dataset not found at {path}")
        return 1
    total = 0
    issues = 0
    for lineno, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not raw.strip():
            continue
        total += 1
        try:
            obj = json.loads(raw)
        except json.JSONDecodeError as e:
            print(f"[Line {lineno}] Invalid JSON: {e}")
            issues += 1
            continue
        msgs = obj.get("messages")
        if not isinstance(msgs, list) or len(msgs) != 3:
            print(f"[Line {lineno}] Expected 3 messages (system/user/assistant).")
            issues += 1
            continue
        if msgs[0].get("content") != BLURB_SYSTEM_PROMPT:
            print(f"[Line {lineno}] System prompt does not match canonical BLURB_SYSTEM_PROMPT.")
            issues += 1
        warns = lint_output(msgs[2].get("content", ""))
        for w in warns:
            print(f"[Line {lineno}] {w}")
            issues += 1
    if issues == 0:
        print(f"OK: {total} examples validated with 0 issues in {path.name}")
        return 0
    print(f"Found {issues} issue(s) across {total} examples.")
    return 1


def main() -> int:
    parser = argparse.ArgumentParser(description="Append or validate Blurb JSONL training examples.")
    parser.add_argument("template", nargs="?", help="Path to a filled-in template file (e.g. training/example_template.md)")
    parser.add_argument("--validate", action="store_true", help="Validate all rows in training/blurb_dataset.jsonl")
    parser.add_argument("--force", action="store_true", help="Append even if linter warnings exist")
    args = parser.parse_args()

    if args.validate:
        return validate_dataset(DATASET_PATH)

    if not args.template:
        parser.print_help()
        return 1

    tpl = Path(args.template)
    date, title, rough_notes, transcript, output = parse_template_file(tpl)
    warns = lint_output(output)
    if warns:
        print("Spec warnings:")
        for w in warns:
            print(f"  - {w}")
        if not args.force:
            print("Fix warnings above or pass --force to append anyway.")
            return 1

    record = make_record(date, title, rough_notes, transcript, output)
    with DATASET_PATH.open("a", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(record, ensure_ascii=False) + "\n")

    count = sum(1 for line in DATASET_PATH.read_text(encoding="utf-8").splitlines() if line.strip())
    print(f"Appended example '{title}' -> {DATASET_PATH.name} (total examples: {count})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
