// Define the failure kinds - Purpose: Each kind has one exit code
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called ErrorKind - Purpose: Name the three kinds
pub enum ErrorKind {
    // Bad settings or a malformed pin, bill or mapping file - Purpose: Exit code two
    Schema,
    // An input that cannot be read or parsed - Purpose: Exit code three
    Unreadable,
    // A fault in the program - Purpose: Exit code four
    Internal,
}

// Allow debug printing - Purpose: Tests print failures
#[derive(Debug)]
// Define the record called ToolError - Purpose: A kind and a plain message
pub struct ToolError {
    // The kind - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // The message - Purpose: Tells the user what to fix
    pub message: String,
}

// Define the result type - Purpose: Shorten every signature
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_schema with a message - Purpose: Build a schema error
pub fn error_model_schema(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code two
    ToolError { kind: ErrorKind::Schema, message: message.to_string() }
}

// Define a function called error_model_unreadable with a message - Purpose: Build an unreadable input error
pub fn error_model_unreadable(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code three
    ToolError { kind: ErrorKind::Unreadable, message: message.to_string() }
}

// Define a function called error_model_exit_code with a kind - Purpose: One table of exit codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by kind - Purpose: Match the command line contract
    match kind { ErrorKind::Schema => 2, ErrorKind::Unreadable => 3, ErrorKind::Internal => 4 }
}

// Define a function called error_model_kind_name with a kind - Purpose: A stable word for the error report
pub fn error_model_kind_name(kind: ErrorKind) -> &'static str {
    // Choose by kind - Purpose: Whole words in output
    match kind { ErrorKind::Schema => "configuration_or_schema", ErrorKind::Unreadable => "unreadable_input", ErrorKind::Internal => "internal" }
}
