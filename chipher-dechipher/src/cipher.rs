//! Letter-substitution cipher. For learning only: it is easy to break, so do
//! not use it to protect real passwords.

use std::collections::HashMap;

/// Which character replaces which, in both directions.
#[derive(Debug)]
pub struct Mapping {
    forward: HashMap<char, char>,
    backward: HashMap<char, char>,
}

impl Mapping {
    /// Reads `plain,encrypted` rows. Letters are stored in lowercase, because
    /// capitals follow the same mapping as small letters.
    ///
    /// Returns an error if the mapping could not be reversed when decrypting.
    pub fn parse(csv: &str) -> Result<Mapping, String> {
        let mut forward = HashMap::new();
        let mut backward = HashMap::new();

        // Excel can put an invisible marker (BOM) at the start of a CSV file.
        let csv = csv.trim_start_matches('\u{feff}');

        for (index, line) in csv.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || (index == 0 && line.eq_ignore_ascii_case("plain,encrypted")) {
                continue;
            }

            let (plain, encrypted) =
                parse_row(line).map_err(|error| format!("row {}: {error}", index + 1))?;

            if forward.insert(plain, encrypted).is_some() {
                return Err(format!("row {}: '{plain}' is listed twice", index + 1));
            }
            if let Some(other) = backward.insert(encrypted, plain) {
                return Err(format!(
                    "row {}: '{other}' and '{plain}' both become '{encrypted}'",
                    index + 1
                ));
            }
        }

        if forward.is_empty() {
            return Err("it has no rows yet".to_string());
        }

        // Every replacement needs its own row, or a second iteration would
        // have nothing to look up.
        let mut missing: Vec<char> = backward
            .keys()
            .filter(|encrypted| !forward.contains_key(encrypted))
            .copied()
            .collect();
        missing.sort();
        if let Some(character) = missing.first() {
            return Err(format!(
                "'{character}' is used as a replacement but has no row of its own"
            ));
        }

        Ok(Mapping { forward, backward })
    }

    /// Checks that every character of `text` is in the mapping.
    pub fn check(&self, text: &str) -> Result<(), String> {
        for character in text.chars() {
            if !self.forward.contains_key(&character.to_ascii_lowercase()) {
                return Err(not_in_mapping(character));
            }
        }
        Ok(())
    }

    /// Applies the mapping to each character `code` times.
    pub fn encrypt(&self, password: &str, code: u16) -> Result<String, String> {
        substitute(password, code, &self.forward)
    }

    /// Undoes `encrypt` when given the same `code`.
    pub fn decrypt(&self, text: &str, code: u16) -> Result<String, String> {
        substitute(text, code, &self.backward)
    }
}

fn parse_row(line: &str) -> Result<(char, char), String> {
    let (plain, encrypted) = line
        .split_once(',')
        .ok_or_else(|| format!("expected 'plain,encrypted' but found '{line}'"))?;
    let plain = single_character(plain)?;
    let encrypted = single_character(encrypted)?;

    // 'A' could not stay a capital if it turned into a digit.
    if plain.is_ascii_alphabetic() != encrypted.is_ascii_alphabetic() {
        return Err(format!(
            "'{plain}' becomes '{encrypted}', but letters must become letters"
        ));
    }
    Ok((plain, encrypted))
}

fn single_character(cell: &str) -> Result<char, String> {
    let mut characters = cell.trim().chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) => Ok(character.to_ascii_lowercase()),
        _ => Err(format!("expected one character but found '{cell}'")),
    }
}

fn substitute(text: &str, code: u16, table: &HashMap<char, char>) -> Result<String, String> {
    let mut result = String::new();
    for original in text.chars() {
        let mut current = original.to_ascii_lowercase();
        for _ in 0..code {
            current = *table
                .get(&current)
                .ok_or_else(|| not_in_mapping(original))?;
        }
        if original.is_ascii_uppercase() {
            current = current.to_ascii_uppercase();
        }
        result.push(current);
    }
    Ok(result)
}

fn not_in_mapping(character: char) -> String {
    format!("'{character}' is not in the mapping")
}

#[cfg(test)]
mod tests {
    use super::*;

    // A made-up mapping, used only by these tests: a→q→m→a, and 1→7→1.
    const TEST_CSV: &str = "plain,encrypted\na,q\nq,m\nm,a\n1,7\n7,1\n";

    fn mapping() -> Mapping {
        Mapping::parse(TEST_CSV).unwrap()
    }

    #[test]
    fn code_is_the_number_of_iterations() {
        assert_eq!(mapping().encrypt("a", 1).unwrap(), "q");
        assert_eq!(mapping().encrypt("a", 2).unwrap(), "m");
        assert_eq!(mapping().encrypt("a", 3).unwrap(), "a");
    }

    #[test]
    fn capitals_stay_capitals_and_digits_are_mapped() {
        assert_eq!(mapping().encrypt("AaQ1", 1).unwrap(), "QqM7");
    }

    #[test]
    fn decrypt_reverses_encrypt() {
        for code in [1, 2, 3, 4, 100, u16::MAX] {
            let encrypted = mapping().encrypt("AqM17a", code).unwrap();
            assert_eq!(mapping().decrypt(&encrypted, code).unwrap(), "AqM17a");
        }
    }

    #[test]
    fn unsupported_characters_are_named() {
        let expected = Err("'!' is not in the mapping".to_string());
        assert_eq!(mapping().check("a!"), expected);
        assert_eq!(mapping().encrypt("a!", 1).map(|_| ()), expected);
        assert_eq!(mapping().decrypt("a!", 1).map(|_| ()), expected);
        assert_eq!(mapping().check("Aq1"), Ok(()));
    }

    #[test]
    fn reads_files_exported_by_excel() {
        let mapping = Mapping::parse("\u{feff}plain,encrypted\r\nA,B\r\nB,A\r\n\r\n").unwrap();
        assert_eq!(mapping.encrypt("aB", 1).unwrap(), "bA");
    }

    #[test]
    fn rejects_mappings_that_cannot_be_reversed() {
        let cases = [
            ("plain,encrypted\n", "no rows"),
            ("a,b\na,c\n", "'a' is listed twice"),
            ("a,c\nb,c\n", "'a' and 'b' both become 'c'"),
            ("a,b\n", "'b' is used as a replacement but has no row"),
            ("a,1\n1,a\n", "letters must become letters"),
            ("ab,c\n", "expected one character"),
            ("a,\n", "expected one character"),
            ("a\n", "expected 'plain,encrypted'"),
        ];
        for (csv, expected) in cases {
            let error = Mapping::parse(csv).unwrap_err();
            assert!(error.contains(expected), "{csv:?} gave {error:?}");
        }
    }
}
