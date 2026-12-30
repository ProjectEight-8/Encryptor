mod cipher;

use cipher::Mapping;
use std::io::{self, Write};

// The Excel sheet, saved as CSV. It is built into the program, so run
// `cargo build` again after changing it.
const MAPPING_CSV: &str = include_str!("../mapping.csv");

enum Mode {
    Cipher,
    Decipher,
}

fn main() {
    let mapping = match Mapping::parse(MAPPING_CSV) {
        Ok(mapping) => mapping,
        Err(error) => {
            eprintln!("Cannot use mapping.csv: {error}");
            std::process::exit(1);
        }
    };

    if run(&mapping).is_none() {
        println!("\nNo more input, goodbye.");
    }
}

/// Asks for everything needed and prints the result. Returns `None` if the
/// input ends early, for example with Ctrl+D.
fn run(mapping: &Mapping) -> Option<()> {
    let mode = ask("Enter the mode (cipher/decipher): ", parse_mode)?;

    let password_prompt = match mode {
        Mode::Cipher => "Enter the plain password: ",
        Mode::Decipher => "Enter the encrypted password: ",
    };
    let password = ask(password_prompt, |input| {
        if input.is_empty() {
            return Err("the password is empty".to_string());
        }
        mapping.check(input)?;
        Ok(input.to_string())
    })?;

    let code = ask("Enter the encryption code (1-65535): ", parse_code)?;

    let result = match mode {
        Mode::Cipher => mapping.encrypt(&password, code),
        Mode::Decipher => mapping.decrypt(&password, code),
    };
    match (mode, result) {
        (_, Err(error)) => println!("Error: {error}"),
        (Mode::Decipher, Ok(plain)) => println!("Plain password: {plain}"),
        (Mode::Cipher, Ok(encrypted)) => {
            println!("Encrypted password: {encrypted}");
            if encrypted == password {
                println!("Warning: code {code} leaves this password unchanged. Try another code.");
            }
        }
    }
    Some(())
}

/// Repeats the question until `parse` accepts the answer.
fn ask<T>(prompt: &str, parse: impl Fn(&str) -> Result<T, String>) -> Option<T> {
    loop {
        print!("{prompt}");
        io::stdout().flush().expect("Failed to write to the screen");

        let mut line = String::new();
        let bytes_read = io::stdin()
            .read_line(&mut line)
            .expect("Failed to read line");
        if bytes_read == 0 {
            return None;
        }

        // Remove only the line ending, so a space in a password is noticed.
        match parse(line.trim_end_matches(['\r', '\n'])) {
            Ok(value) => return Some(value),
            Err(error) => println!("Please try again: {error}."),
        }
    }
}

fn parse_mode(input: &str) -> Result<Mode, String> {
    match input.trim().to_lowercase().as_str() {
        "cipher" => Ok(Mode::Cipher),
        "decipher" => Ok(Mode::Decipher),
        _ => Err("type cipher or decipher".to_string()),
    }
}

fn parse_code(input: &str) -> Result<u16, String> {
    match input.trim().parse() {
        Ok(code) if code > 0 => Ok(code),
        _ => Err("the code must be a whole number from 1 to 65535".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_mapping_covers_letters_and_digits_and_can_be_reversed() {
        let mapping = Mapping::parse(MAPPING_CSV).unwrap();
        let all = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        for code in (1..=100).chain([u16::MAX]) {
            let encrypted = mapping.encrypt(all, code).unwrap();
            assert_eq!(mapping.decrypt(&encrypted, code).unwrap(), all);
        }
    }

    #[test]
    fn web_page_uses_the_same_mapping() {
        let page = include_str!("../web/index.html");
        let (_, rest) = page
            .split_once(r#"<script type="text/csv" id="mapping">"#)
            .expect("web/index.html has no mapping");
        let (web_mapping, _) = rest.split_once("</script>").unwrap();
        let rows = |csv: &str| csv.trim().lines().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(
            rows(web_mapping),
            rows(MAPPING_CSV),
            "copy mapping.csv into web/index.html"
        );
    }

    #[test]
    fn code_must_be_from_1_to_65535() {
        assert_eq!(parse_code("1"), Ok(1));
        assert_eq!(parse_code(" 65535 "), Ok(65535));
        for input in ["0", "-1", "65536", "abc", "1.5", ""] {
            assert!(parse_code(input).is_err(), "{input:?} was accepted");
        }
    }

    #[test]
    fn mode_ignores_capitals_and_spaces() {
        assert!(matches!(parse_mode("Cipher "), Ok(Mode::Cipher)));
        assert!(matches!(parse_mode("DECIPHER"), Ok(Mode::Decipher)));
        assert!(parse_mode("chipher").is_err());
    }
}
