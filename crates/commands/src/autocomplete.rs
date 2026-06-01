use super::parser::CommandParser;

pub fn complete(parser: &CommandParser, input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let suggestions = parser.fuzzy_suggest(trimmed);
    suggestions.first().cloned()
}
