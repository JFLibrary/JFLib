// shell_arg -- a value as one literal argument of the shell the user pastes a command into (the
// pairing command of the agent wizard: the server's address and the code come from the server)

use alloc::format;
use alloc::string::String;

/// `value` quoted so that the shell takes it as it is, nothing in it run or expanded:
/// PowerShell '...' with every single quote doubled -- also the typographic ones (U+2018,
/// U+2019, U+201A, U+201B), which PowerShell's lexer takes as quotes too; POSIX sh '...' with
/// each ' written as '"'"'
pub fn quote_arg(value: &str, powershell: bool) -> String {
    if powershell {
        let mut quoted = String::from("'");
        for c in value.chars() {
            quoted.push(c);
            if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
                quoted.push(c);
            }
        }
        quoted.push('\'');
        quoted
    } else {
        format!("'{}'", value.replace('\'', "'\"'\"'"))
    }
}
