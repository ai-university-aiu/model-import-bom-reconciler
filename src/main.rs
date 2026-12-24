// Import the command line - Purpose: All behavior lives in the library
use model_import_bom_reconciler::command_line::command_line_execute;
// Import the exit type - Purpose: Hand the code to the operating system
use std::process::ExitCode;

// Define the function called main - Purpose: Run one command and turn any crash into exit code four
fn main() -> ExitCode {
    // Collect the arguments, replacing bad text - Purpose: A strange argument must not crash the program
    let words: Vec<String> = std::env::args_os().map(|word| word.to_string_lossy().into_owned()).collect();
    // Run the command inside a crash guard - Purpose: An internal fault has its own exit code
    let outcome = std::panic::catch_unwind(move || {
        // Borrow the words - Purpose: The library takes string slices
        let borrowed: Vec<&str> = words.iter().map(String::as_str).collect();
        // Build the storage adapter for this build - Purpose: Cloud addresses work only with the feature
        #[cfg(feature = "cloud_storage")]
        // Create the cloud adapter - Purpose: It also serves local paths
        let storage = model_import_bom_reconciler::cloud_storage::CloudStorage::cloud_storage_default();
        // Build the local adapter otherwise - Purpose: The default build is local only
        #[cfg(not(feature = "cloud_storage"))]
        // Create the local adapter - Purpose: Plain files
        let storage = model_import_bom_reconciler::storage::LocalStorage;
        // Execute the command - Purpose: Screen and error streams are the real ones
        command_line_execute(&borrowed, &storage, &mut std::io::stdout(), &mut std::io::stderr())
    });
    // Return the code - Purpose: Four means internal error
    ExitCode::from(outcome.map(|code| code as u8).unwrap_or(4))
}
