# Prose style

This document owns the repository's prose conventions. Every Markdown paragraph, code comment, and commit-message body follows them. The README carries a pointer and not the rules, because a stranger on the internet does not care how the docs are wrapped.

## Flowing text

Prose in this repo is written as flowing text: one paragraph per line, with no forced 80-column wrapping. Hard wrapping is a typewriter-era habit that hurts reading in an editor and produces noisy diffs. Structural line breaks are kept where they carry meaning: Markdown tables, list items, headings, fenced code blocks, and the blank line between a commit subject and its body. Existing git commit history is left exactly as it is; this convention governs new commits and new edits, never the rewriting of published history.

## Em dashes

Em dashes are the one mark this repo treats as a tell: readers unfamiliar with the project pattern-match them to machine-written prose, warranted or not. The README, being the face strangers see, carries none at all. Elsewhere in the docs they remain a judgment call, never a default, and a sentence that wants two of them wants rewriting instead.

## Interface prose

Interface text follows three classes, each with its own contract. The rule comes from the KDE Human Interface Guidelines, which reserve sentence case and a terminal period for text that is clearly a sentence or that is a subtitle, tooltip, transient status message, or placeholder, and reserve title case for everything else (https://develop.kde.org/hig/text_and_labels/). Labels and headings name things: short, title case, no terminal punctuation, as in "Model capabilities" and "In effect". Values and status tokens answer questions: short, possibly a single word or a list, no sentence grammar, as in "text, image", "Unknown", and "ALIGNED". Explanations speak to the reader: full sentences with a capital first word, a complete clause, and a terminal period; hints, subtitles, tooltips, warnings, and status explanations belong here. A fragment in an explanation slot, or a sentence in a value slot, is a class error, and it reads as carelessness in a tool whose whole job is care.

Two rules ride along with the classes. Modal verbs match what the CLI can prove: "will" only for arithmetic the CLI owns exactly, a plain statement of the proven fact when the consequence depends on a quantity nobody has measured, never "might" where there is no "might", and never an invented "will" where proof stops. And a reassurance line never sits beside a danger banner; reassurance appears only as its own gate-pass line in the absence of any danger banner. The strings that carry these classes are owned by the CLI and displayed verbatim by the GUI, so the polish lives on the side of the code that owns the meaning.
