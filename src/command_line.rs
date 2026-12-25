// Import the error model - Purpose: Failures and exit codes
use crate::error_model::{error_model_exit_code, error_model_kind_name, error_model_schema, Outcome};
// Import the table - Purpose: Join rules
use crate::mapping_table::MappingTable;
// Import the reader - Purpose: Model files
use crate::model_reader::model_reader_read_imports;
// Import the pin parsers - Purpose: Declared versions
use crate::pin_sources::{pin_sources_parse, PinFormat};
// Import the join - Purpose: The check
use crate::reconciliation::reconciliation_check;
// Import the writers - Purpose: Output
use crate::report_writer::{report_writer_check, report_writer_listing};
// Import the storage seam - Purpose: All reading and writing
use crate::storage::StorageAdapter;
// Import the argument parser - Purpose: Commands and options
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the writing trait - Purpose: Screen output
use std::io::Write;

// Name the pin and mapping size limit - Purpose: These files are small in practice
const TEXT_FILE_LIMIT: u64 = 32 * 1024 * 1024;

// Describe the program - Purpose: The parser builds help from this
#[derive(Parser)]
// Name the program - Purpose: Help and version text
#[command(name = "model_import_bom_reconciler", version, about = "Check that every module a model file imports is pinned, without loading the file.")]
// Define the record called Arguments - Purpose: One command
struct Arguments {
    // The command - Purpose: check or list_imports
    #[command(subcommand)]
    // Field holding the command - Purpose: Chosen by the first word
    command: Command,
}

// Describe the commands - Purpose: The contract
#[derive(Subcommand)]
// Define the list called Command - Purpose: Two commands
enum Command {
    // Check coverage of a model by one pin file - Purpose: The main job
    #[command(name = "check")]
    // The check variant - Purpose: Its options
    Check {
        // Options shared with listing - Purpose: Model and output
        #[command(flatten)]
        // Field holding them - Purpose: One definition
        common: Common,
        // A requirements or lock file - Purpose: One source of pins
        #[arg(long = "lock", conflicts_with = "bom", required_unless_present = "bom")]
        // Field holding it - Purpose: Optional when a bill is given
        lock: Option<String>,
        // A CycloneDX bill of materials - Purpose: The other source
        #[arg(long = "bom")]
        // Field holding it - Purpose: Optional when a lock is given
        bom: Option<String>,
        // The lock file form - Purpose: The file name decides by default
        #[arg(long = "lock_format", value_enum, conflicts_with = "bom")]
        // Field holding it - Purpose: Optional
        lock_format: Option<LockFormat>,
        // A user mapping file - Purpose: Extend the table
        #[arg(long = "mapping")]
        // Field holding it - Purpose: Optional
        mapping: Option<String>,
    },
    // List the imports of a model - Purpose: See what a file asks for
    #[command(name = "list_imports")]
    // The listing variant - Purpose: Its options
    ListImports {
        // Options shared with checking - Purpose: Model and output
        #[command(flatten)]
        // Field holding them - Purpose: One definition
        common: Common,
    },
}

// Describe the shared options - Purpose: Both commands take them
#[derive(Args)]
// Define the record called Common - Purpose: Model and output settings
struct Common {
    // The model file - Purpose: Required
    #[arg(long = "model")]
    // Field holding it - Purpose: A path or address
    model: String,
    // Where to write - Purpose: The screen by default
    #[arg(long = "output")]
    // Field holding it - Purpose: Optional
    output: Option<String>,
    // The output form - Purpose: JSON by default
    #[arg(long = "output_format", value_enum, default_value = "json")]
    // Field holding it - Purpose: json or text
    output_format: OutputFormat,
    // The model size limit - Purpose: Protect memory
    #[arg(long = "maximum_model_bytes", default_value_t = 512 * 1024 * 1024)]
    // Field holding it - Purpose: In bytes
    maximum_model_bytes: u64,
}

// Allow copying and parsing - Purpose: An option value
#[derive(Clone, Copy, ValueEnum)]
// Define the list called OutputFormat - Purpose: Two output forms
enum OutputFormat {
    // Machine readable - Purpose: The contract
    Json,
    // Human readable - Purpose: A short summary
    Text,
}

// Allow copying and parsing - Purpose: An option value
#[derive(Clone, Copy, ValueEnum)]
// Define the list called LockFormat - Purpose: Three lock forms
enum LockFormat {
    // pip requirements - Purpose: Default for unknown names
    Requirements,
    // Poetry - Purpose: poetry.lock
    Poetry,
    // uv - Purpose: uv.lock
    Uv,
}

// Define a function called command_line_lock_format with a choice and an address - Purpose: Pick the lock form
fn command_line_lock_format(choice: Option<LockFormat>, address: &str) -> PinFormat {
    // Take the file name - Purpose: It decides by default
    let name = address.rsplit(['/', '\\']).next().unwrap_or("");
    // Choose - Purpose: An explicit option wins
    match choice { Some(LockFormat::Requirements) => PinFormat::Requirements, Some(LockFormat::Poetry) => PinFormat::Poetry, Some(LockFormat::Uv) => PinFormat::Uv, None if name == "poetry.lock" => PinFormat::Poetry, None if name == "uv.lock" => PinFormat::Uv, None => PinFormat::Requirements }
}

// Define a function called command_line_guard with an output and inputs - Purpose: Never overwrite an input with the report
fn command_line_guard(output: Option<&str>, inputs: &[Option<&str>]) -> Outcome<()> {
    // Resolve a local name to its real file - Purpose: Two spellings may name one file
    let real = |address: &str| std::fs::canonicalize(address).ok();
    // Look for a clash - Purpose: Same text or same real file
    let clash = output.is_some_and(|out| inputs.iter().flatten().any(|input| *input == out || (real(out).is_some() && real(out) == real(input))));
    // Refuse a clash - Purpose: Exit code two
    if clash { return Err(error_model_schema("the output location is one of the inputs")); }
    // Report success - Purpose: Safe to write
    Ok(())
}

// Define a function called command_line_emit with text, a location, storage and screen - Purpose: Send the report where asked
fn command_line_emit(text: &str, output: Option<&str>, storage: &dyn StorageAdapter, screen: &mut dyn Write) -> Outcome<()> {
    // Write to the location when given - Purpose: Through the adapter
    if let Some(address) = output { return storage.storage_write(address, text.as_bytes()); }
    // Write to the screen - Purpose: A closed pipe is an unwritable location
    screen.write_all(text.as_bytes()).map_err(|_| crate::error_model::error_model_unreadable("cannot write to the screen"))
}

// Define a function called command_line_run with a command, storage and screen - Purpose: Carry out one command and return its exit code
fn command_line_run(command: Command, storage: &dyn StorageAdapter, screen: &mut dyn Write) -> Outcome<i32> {
    // Choose by command - Purpose: Two cases
    match command {
        // Listing - Purpose: Read and write
        Command::ListImports { common } => {
            // Protect the input - Purpose: Before any work
            command_line_guard(common.output.as_deref(), &[Some(&common.model)])?;
            // Read the model - Purpose: Bytes only
            let scan = model_reader_read_imports(&storage.storage_read(&common.model, common.maximum_model_bytes)?)?;
            // Write the list - Purpose: In the chosen form
            command_line_emit(&report_writer_listing(&scan, matches!(common.output_format, OutputFormat::Text)), common.output.as_deref(), storage, screen)?;
            // Return success - Purpose: Listing has no finding
            Ok(0)
        }
        // Checking - Purpose: Read, join and write
        Command::Check { common, lock, bom, lock_format, mapping } => {
            // Protect the inputs - Purpose: Before any work
            command_line_guard(common.output.as_deref(), &[Some(&common.model), lock.as_deref(), bom.as_deref(), mapping.as_deref()])?;
            // Read the model - Purpose: Bytes only
            let scan = model_reader_read_imports(&storage.storage_read(&common.model, common.maximum_model_bytes)?)?;
            // Choose the pin source - Purpose: The parser ensured exactly one
            let (address, format) = match (&lock, &bom) { (Some(path), _) => (path, command_line_lock_format(lock_format, path)), (None, Some(path)) => (path, PinFormat::CycloneDx), _ => return Err(error_model_schema("give a lock file or a bill of materials")) };
            // Read the pins - Purpose: Declared versions
            let pins = pin_sources_parse(&storage.storage_read(address, TEXT_FILE_LIMIT)?, format)?;
            // Start the table - Purpose: Bundled rules
            let mut table = MappingTable::mapping_table_default();
            // Add the user's rules - Purpose: When given
            if let Some(path) = &mapping { table.mapping_table_extend(&storage.storage_read(path, TEXT_FILE_LIMIT)?)?; }
            // Join - Purpose: The check itself
            let report = reconciliation_check(&scan, &pins, &table);
            // Name the pin form - Purpose: Shown in the report
            let source = match format { PinFormat::Requirements => "requirements", PinFormat::Poetry => "poetry", PinFormat::Uv => "uv", PinFormat::CycloneDx => "cyclonedx" };
            // Write the report - Purpose: In the chosen form
            command_line_emit(&report_writer_check(&scan, &report, source, &common.model, &pins.warnings, matches!(common.output_format, OutputFormat::Text)), common.output.as_deref(), storage, screen)?;
            // Return the verdict - Purpose: One means uncovered or a differing version
            Ok(if report.report_status() == "covered" { 0 } else { 1 })
        }
    }
}

// Define a function called command_line_execute with words, storage, screen and error stream - Purpose: The whole program as a callable function
pub fn command_line_execute(words: &[&str], storage: &dyn StorageAdapter, screen: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    // Parse the words - Purpose: Help and version are successes
    let arguments = match Arguments::try_parse_from(words) {
        // Parsed - Purpose: Continue
        Ok(arguments) => arguments,
        // Not parsed - Purpose: Show the message on the right stream
        Err(message) => {
            // Write a usage fault to the error stream - Purpose: Usage faults are configuration errors
            if message.use_stderr() { let _ = write!(errors, "{message}"); return 2; }
            // Write help or version to the screen - Purpose: A failed write changes nothing
            let _ = write!(screen, "{message}");
            // Return success - Purpose: Asking for help is not a fault
            return 0;
        }
    };
    // Run the command - Purpose: Turn a failure into its report and code
    command_line_run(arguments.command, storage, screen).unwrap_or_else(|failure| {
        // Write the error document - Purpose: Machine readable failure
        let _ = writeln!(errors, "{}", serde_json::json!({"schema_version": "1", "error": {"kind": error_model_kind_name(failure.kind), "message": failure.message}}));
        // Return the exit code - Purpose: Match the kind
        error_model_exit_code(failure.kind)
    })
}
