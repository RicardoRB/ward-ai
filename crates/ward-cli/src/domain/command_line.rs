//! Splits a configured command string into an argument vector. This is not a shell: only
//! whitespace and single or double quotes are understood, with no expansion, pipe, redirection,
//! glob or variable.

use crate::domain::config::WardError;

pub fn tokenize(command_line: &str) -> Result<Vec<String>, WardError> {
    let mut values: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    for c in command_line.chars() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), c) => current.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                in_token = true;
            }
            (None, c) if c.is_whitespace() => {
                if in_token {
                    values.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            (None, c) => {
                current.push(c);
                in_token = true;
            }
        }
    }
    if quote.is_some() {
        return Err(WardError::new(format!("Unterminated quote in command: {command_line}")));
    }
    if in_token {
        values.push(current);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(line: &str) -> Vec<String> {
        tokenize(line).unwrap()
    }

    #[test]
    fn whitespace_separates_and_quotes_group() {
        assert_eq!(tokens("a  b\tc"), ["a", "b", "c"]);
        assert_eq!(tokens("sh -c 'echo  a; exit 1'"), ["sh", "-c", "echo  a; exit 1"]);
        assert_eq!(tokens("x \"a 'b' c\""), ["x", "a 'b' c"]);
        assert_eq!(tokens("a\"b c\"d"), ["ab cd"]);
    }

    #[test]
    fn an_empty_quoted_argument_is_kept_and_shell_syntax_is_plain_text() {
        assert_eq!(tokens("a '' b"), ["a", "", "b"]);
        assert_eq!(tokens("echo $HOME | wc"), ["echo", "$HOME", "|", "wc"]);
        assert!(tokens("   ").is_empty());
    }

    #[test]
    fn an_unterminated_quote_is_an_error() {
        assert_eq!(tokenize("echo 'a").unwrap_err().to_string(), "Unterminated quote in command: echo 'a");
    }
}
