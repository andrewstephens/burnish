use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub filename: String,
}

pub fn scan_candidates(dir: &Path, recursive: bool) -> Result<Vec<Candidate>> {
    let mut candidates = Vec::new();
    scan_dir(dir, recursive, &mut candidates)?;
    Ok(candidates)
}

fn scan_dir(dir: &Path, recursive: bool, candidates: &mut Vec<Candidate>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;

        if file_type.is_symlink() {
            continue;
        }

        if file_type.is_dir() && recursive {
            scan_dir(&entry.path(), true, candidates)?;
        } else if file_type.is_file() {
            let filename = entry.file_name().to_string_lossy().to_string();
            let stem = Path::new(&filename)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();

            if is_candidate(&stem) {
                candidates.push(Candidate {
                    path: entry.path(),
                    filename,
                });
            }
        }
    }
    Ok(())
}

fn is_candidate(stem: &str) -> bool {
    if stem.len() < 8 {
        return false;
    }

    // Skip all-uppercase names (e.g. "README", "LICENSE")
    if stem.chars().all(|c| c.is_uppercase() || !c.is_alphabetic()) {
        return false;
    }

    let delimiter_count = stem
        .chars()
        .filter(|&c| c == ' ' || c == '-' || c == '_' || c == '.')
        .count();

    // Already well-delimited: average segment length is reasonable
    // e.g. "python-for-dummies" has 3 delimiters, len 18 -> ~4.5 chars per segment
    // e.g. "visualizinggenerativeai_howaipaintswritesandassists" has 1 delimiter, len 51 -> ~25 chars per segment
    if delimiter_count > 0 {
        let avg_segment_len = stem.len() / (delimiter_count + 1);
        avg_segment_len > 12
    } else {
        // No delimiters at all — candidate if long enough (already checked >= 8)
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_rejected() {
        assert!(!is_candidate("foo"));
        assert!(!is_candidate("abc"));
        assert!(!is_candidate("hello"));
        assert!(!is_candidate("1234567")); // 7 chars
    }

    #[test]
    fn long_no_delimiters_is_candidate() {
        assert!(is_candidate("pythonfordummies"));
        assert!(is_candidate("introductiontoalgorithms"));
        assert!(is_candidate("learningrustandgolang"));
    }

    #[test]
    fn well_delimited_names_rejected() {
        assert!(!is_candidate("python-for-dummies"));
        assert!(!is_candidate("learn_rust_today"));
        assert!(!is_candidate("my cool book name"));
        assert!(!is_candidate("intro.to.algorithms"));
    }

    #[test]
    fn under_delimited_long_names_are_candidates() {
        // One underscore but very long segments
        assert!(is_candidate(
            "visualizinggenerativeai_howaipaintswritesandassists"
        ));
    }

    #[test]
    fn all_uppercase_rejected() {
        assert!(!is_candidate("READMEFILE"));
        assert!(!is_candidate("CHANGELOG"));
        assert!(!is_candidate("LICENSEINFO"));
    }

    #[test]
    fn mixed_case_with_numbers_accepted() {
        assert!(is_candidate("python3forbeginners"));
        assert!(is_candidate("chapter01introduction"));
    }

    #[test]
    fn exactly_eight_chars_no_delimiters() {
        assert!(is_candidate("abcdefgh"));
    }

    #[test]
    fn all_uppercase_with_numbers_rejected() {
        assert!(!is_candidate("ABC12345"));
    }
}
