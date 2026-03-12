use std::path::Path;

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum Case {
    Lower,
    Title,
    Upper,
}

/// Apply case conversion to a filename, preserving the extension.
/// `delimiter` is used to identify word boundaries.
pub fn apply_case(filename: &str, case: &Case, delimiter: &str) -> String {
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    let converted = if delimiter.is_empty() {
        convert_word(&stem, case)
    } else {
        stem.split(delimiter)
            .map(|word| convert_word(word, case))
            .collect::<Vec<_>>()
            .join(delimiter)
    };

    format!("{converted}{ext}")
}

fn convert_word(word: &str, case: &Case) -> String {
    match case {
        Case::Lower => word.to_lowercase(),
        Case::Upper => word.to_uppercase(),
        Case::Title => {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let upper: String = first.to_uppercase().collect();
                    format!("{upper}{}", chars.as_str().to_lowercase())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_case_with_hyphens() {
        assert_eq!(
            apply_case("python-for-dummies.pdf", &Case::Title, "-"),
            "Python-For-Dummies.pdf"
        );
    }

    #[test]
    fn title_case_with_spaces() {
        assert_eq!(
            apply_case("python for dummies.pdf", &Case::Title, " "),
            "Python For Dummies.pdf"
        );
    }

    #[test]
    fn lower_case() {
        assert_eq!(
            apply_case("Python-For-Dummies.pdf", &Case::Lower, "-"),
            "python-for-dummies.pdf"
        );
    }

    #[test]
    fn upper_case() {
        assert_eq!(
            apply_case("python-for-dummies.pdf", &Case::Upper, "-"),
            "PYTHON-FOR-DUMMIES.pdf"
        );
    }

    #[test]
    fn preserves_extension() {
        assert_eq!(
            apply_case("my-book.epub", &Case::Title, "-"),
            "My-Book.epub"
        );
    }

    #[test]
    fn no_extension() {
        assert_eq!(apply_case("my-book", &Case::Title, "-"), "My-Book");
    }

    #[test]
    fn single_word() {
        assert_eq!(apply_case("python.pdf", &Case::Title, "-"), "Python.pdf");
    }

    #[test]
    fn empty_delimiter() {
        assert_eq!(apply_case("python.pdf", &Case::Upper, ""), "PYTHON.pdf");
    }

    #[test]
    fn underscore_delimiter() {
        assert_eq!(
            apply_case("working_with_python.pdf", &Case::Title, "_"),
            "Working_With_Python.pdf"
        );
    }

    #[test]
    fn already_correct_case() {
        assert_eq!(
            apply_case("Python-For-Dummies.pdf", &Case::Title, "-"),
            "Python-For-Dummies.pdf"
        );
    }
}
