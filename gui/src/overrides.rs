//! The machine-local secrets file the CLI sources as its configuration
//! layer 2: `${XDG_CONFIG_HOME:-$HOME/.config}/strata-dsh-corridor/user-overrides.env`.
//!
//! The GUI is the file's editor. It reads the current Strata API key on the
//! settings page and writes it back on save, owner-only, so the secret the
//! CLI needs is managed from inside the app instead of by hand-editing a
//! text file. The path resolution mirrors the CLI's own layer-2 rule; that
//! is tool identity, not a corridor fact, so the facade rule does not reach
//! it.
//!
//! Plaintext at rest is a deliberate posture, not an oversight. The secret
//! guards a loopback engine endpoint on a single-user machine, Strata itself
//! keeps the same gateway key in its instance files (DECISIONS D8), and the
//! CLI-secrets norm (~/.netrc, ~/.npmrc, ~/.aws/credentials) is plaintext
//! with permission bits. The security that carries weight here is therefore
//! the bits and the borders: 0600 on the file, forced on every write and
//! asserted by the tests below; the file outside the repository; the key
//! never entering logs, receipts, or git. An OS-keyring transport would need
//! a secret-tool dependency in the bash CLI and a second reader convention
//! in the GUI, and Strata's own plaintext copy would remain; it is a
//! deliberate follow-up, not a smuggled-in default.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The layer-2 file path: `${XDG_CONFIG_HOME:-$HOME/.config}` joined with the
/// fixed subpath, mirroring the CLI's layer-2 resolution. `None` only when
/// neither variable is set, which no normal desktop session allows.
pub(crate) fn overrides_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))?;
    Some(base.join("strata-dsh-corridor").join("user-overrides.env"))
}

/// Read the current `STRATA_API_KEY`, if the file carries one. The file is
/// sourced by bash, so a bare, single-quoted, or double-quoted value and an
/// `export` prefix are all legal there and all read here. When a file
/// carries the assignment more than once, the last one wins, because that
/// is what sourcing executes.
pub(crate) fn read_api_key(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let mut found = None;
    for line in text.lines() {
        let mut rest = line.trim_start();
        if let Some(r) = rest.strip_prefix("export ") {
            rest = r.trim_start();
        }
        if let Some(value) = rest.strip_prefix("STRATA_API_KEY=") {
            found = Some(unescape_value(value.trim_end()));
        }
    }
    found
}

/// Strip one layer of quoting. Single quotes carry the shell's standard
/// `'\''` escape for an embedded quote; double quotes carry none here, so
/// they are stripped as written.
fn unescape_value(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() >= 2 {
        if chars.first() == Some(&'\'') && chars.last() == Some(&'\'') {
            let inner: String = chars[1..chars.len() - 1].iter().collect();
            return inner.replace(r"'\''", "'");
        }
        if chars.first() == Some(&'"') && chars.last() == Some(&'"') {
            return chars[1..chars.len() - 1].iter().collect();
        }
    }
    raw.to_string()
}

/// Quote a value for bash sourcing. Single-quote wrapping is the only fully
/// safe form; the one character it cannot carry is itself, expressed as the
/// standard close-escape-reopen sequence.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

/// Write `STRATA_API_KEY` into the layer-2 file, preserving every other
/// line, and force the result to owner-only permissions. An empty value
/// writes an empty string: the CLI reads that as "no key set" and falls back
/// to keyless, and the line stays so the file's shape is stable across
/// saves. A second assignment elsewhere in the file is dropped, because a
/// sourced file would let it win and silently override the save. The parent
/// directory is tightened to 0700 only when this call creates it; an
/// existing directory keeps the owner's chosen permissions.
pub(crate) fn write_api_key(path: &Path, value: &str) -> io::Result<()> {
    let parent = path.parent();
    let parent_existed = parent.map(|p| p.exists()).unwrap_or(true);
    if let Some(p) = parent {
        if !parent_existed {
            fs::create_dir_all(p)?;
        }
    }

    let line = format!("STRATA_API_KEY={}", shell_quote(value));
    let existing: Vec<String> = fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default();

    let mut out: Vec<String> = Vec::with_capacity(existing.len() + 1);
    let mut replaced = false;
    for entry in existing {
        let mut probe = entry.trim_start();
        if let Some(rest) = probe.strip_prefix("export ") {
            probe = rest.trim_start();
        }
        if probe.starts_with("STRATA_API_KEY=") {
            if !replaced {
                out.push(line.clone());
                replaced = true;
            }
            continue;
        }
        out.push(entry);
    }
    if !replaced {
        out.push(line);
    }

    let mut text = out.join("\n");
    text.push('\n');
    fs::write(path, text)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        if !parent_existed {
            if let Some(p) = parent {
                fs::set_permissions(p, fs::Permissions::from_mode(0o700))?;
            }
        }
    }
    Ok(())
}

/// What a typed key prepares to become when the owner presses Save.
#[derive(Debug)]
pub(crate) enum Prepared {
    /// A value to write to the file.
    Set(String),
    /// The owner typed nothing: the save removes the stored key, which the
    /// CLI reads as keyless.
    Clear,
    /// The value is its own first half repeated, the signature of a paste
    /// landing twice in one field. Refused rather than written: a doubled
    /// key is an invalid key, and writing it would turn a clear mistake
    /// into a confusing 401 later.
    Doubled,
}

/// Prepare a typed key for the file: trim surrounding whitespace (a paste
/// artifact; keys carry none), then refuse a value that is its own first
/// half twice over. The caller reports the trim so nothing touches the
/// secret silently.
pub(crate) fn prepare_key(raw: &str) -> Prepared {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Prepared::Clear;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len().is_multiple_of(2) && bytes[..bytes.len() / 2] == bytes[bytes.len() / 2..] {
        return Prepared::Doubled;
    }
    Prepared::Set(trimmed.to_string())
}

/// A non-disclosing summary of a stored key: its length and last four
/// characters, enough to tell two keys apart without rendering the secret
/// on screen.
pub(crate) fn describe_key(value: &str) -> String {
    if value.is_empty() {
        return "empty".to_string();
    }
    let chars: Vec<char> = value.chars().collect();
    let tail: String = chars[chars.len().saturating_sub(4)..].iter().collect();
    format!("{} chars, ends {tail}", chars.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("corridor-key-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn key_round_trips_and_other_lines_survive() {
        let dir = scratch("roundtrip");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("user-overrides.env");
        fs::write(&path, "# a comment\nOTHER_VAR=keep-me\n").unwrap();

        write_api_key(&path, "abc123").unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some("abc123"));

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# a comment"), "comments survive a save");
        assert!(
            text.contains("OTHER_VAR=keep-me"),
            "other variables survive a save"
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_second_save_replaces_the_line_and_never_duplicates_it() {
        let dir = scratch("replace");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("user-overrides.env");

        write_api_key(&path, "first").unwrap();
        write_api_key(&path, "second").unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some("second"));

        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.matches("STRATA_API_KEY=").count(),
            1,
            "one key line only"
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hand_written_quoted_exported_and_duplicate_forms_follow_the_source() {
        let dir = scratch("quoted");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("user-overrides.env");

        fs::write(
            &path,
            "export STRATA_API_KEY=\"dquoted\"\nSTRATA_API_KEY='squoted'\n",
        )
        .unwrap();
        assert_eq!(
            read_api_key(&path).as_deref(),
            Some("squoted"),
            "the last assignment wins, as sourcing executes"
        );

        fs::write(&path, "STRATA_API_KEY='it'\\''s'\n").unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some("it's"));

        fs::write(
            &path,
            "STRATA_API_KEY=old-one\nOTHER=keep\nSTRATA_API_KEY=old-two\n",
        )
        .unwrap();
        write_api_key(&path, "new").unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some("new"));
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("STRATA_API_KEY=").count(), 1);
        assert!(text.contains("OTHER=keep"));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_empty_value_means_keyless_and_reads_back_empty() {
        let dir = scratch("empty");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("user-overrides.env");

        write_api_key(&path, "").unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some(""));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn the_saved_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("perms");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("user-overrides.env");
        // A hand-made file might be world-readable; a save must tighten it.
        fs::write(&path, "STRATA_API_KEY=old\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        write_api_key(&path, "new").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "a save tightens the file to owner-only");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_file_is_no_key_not_an_error() {
        let dir = scratch("missing");
        let path = dir.join("user-overrides.env");
        assert!(read_api_key(&path).is_none());

        write_api_key(&path, "fresh").unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some("fresh"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "a created directory is private");
        }

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn prepare_trims_and_refuses_a_doubled_paste() {
        assert!(matches!(prepare_key(""), Prepared::Clear));
        assert!(matches!(prepare_key("   "), Prepared::Clear));
        match prepare_key("  abc123  ") {
            Prepared::Set(v) => assert_eq!(v, "abc123"),
            other => panic!("expected Set, got {other:?}"),
        }
        assert!(matches!(prepare_key("abab"), Prepared::Doubled));
        assert!(matches!(prepare_key("abcabc"), Prepared::Doubled));
        // An even length that is not two equal halves is a normal key.
        match prepare_key("abcd") {
            Prepared::Set(v) => assert_eq!(v, "abcd"),
            other => panic!("expected Set, got {other:?}"),
        }
        // Odd lengths cannot be exactly doubled.
        match prepare_key("abcabca") {
            Prepared::Set(v) => assert_eq!(v, "abcabca"),
            other => panic!("expected Set, got {other:?}"),
        }
    }

    #[test]
    fn describe_key_never_renders_the_secret() {
        assert_eq!(describe_key("abcd1234efgh"), "12 chars, ends efgh");
        assert_eq!(describe_key("ab"), "2 chars, ends ab");
        assert_eq!(describe_key(""), "empty");
    }
}
