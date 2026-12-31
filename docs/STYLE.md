# Prose style

This document owns the repository's prose conventions. Every Markdown paragraph, code comment, and commit-message body follows them. The README carries a pointer and not the rules, because a stranger on the internet does not care how the docs are wrapped.

## Flowing text

Prose in this repo is written as flowing text: one paragraph per line, with no forced 80-column wrapping. Hard wrapping is a typewriter-era habit that hurts reading in an editor and produces noisy diffs. Structural line breaks are kept where they carry meaning: Markdown tables, list items, headings, fenced code blocks, and the blank line between a commit subject and its body. Existing git commit history is left exactly as it is; this convention governs new commits and new edits, never the rewriting of published history.

## Em dashes

Em dashes are the one mark this repo treats as a tell: readers unfamiliar with the project pattern-match them to machine-written prose, warranted or not. The README, being the face strangers see, carries none at all. Elsewhere in the docs they remain a judgment call, never a default, and a sentence that wants two of them wants rewriting instead.