// Bring in the hand-made file builders - Purpose: Inputs for the fake store
mod common;
// Import the command line - Purpose: The part under test
use model_import_bom_reconciler::command_line::command_line_execute;
// Import the error model - Purpose: The fake returns real errors
use model_import_bom_reconciler::error_model::{error_model_unreadable, Outcome};
// Import the storage trait - Purpose: The seam being faked
use model_import_bom_reconciler::storage::StorageAdapter;
// Import interior mutability - Purpose: The fake records calls
use std::cell::RefCell;

// Define the fake store - Purpose: Records every call and serves fixed bytes
struct FakeStore { calls: RefCell<Vec<String>>, written: RefCell<Vec<u8>> }

// Implement the storage trait - Purpose: Stand in for any platform
impl StorageAdapter for FakeStore {
    // Define reading - Purpose: Serve by address
    fn storage_read(&self, address: &str, _limit: u64) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: The test checks it
        self.calls.borrow_mut().push(format!("read {address}"));
        // Conditional block: choose the content - Purpose: One model and one pin file
        match address { "s3://b/m.pkl" => Ok(common::modern_pickle(&[("numpy", "a")])), "gs://b/requirements.txt" => Ok(b"numpy==1.0\n".to_vec()), _ => Err(error_model_unreadable("absent")) }
    }
    // Define writing - Purpose: Capture the report
    fn storage_write(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: The test checks it
        self.calls.borrow_mut().push(format!("write {address}"));
        // Keep the bytes - Purpose: The test reads them
        self.written.borrow_mut().extend_from_slice(bytes);
        // Report success - Purpose: The fake never fails
        Ok(())
    }
}

// Define a function called run with a store and words - Purpose: Run one command and capture the screen
fn run(store: &FakeStore, words: &[&str]) -> (i32, String) {
    // Prepare the screen - Purpose: Collect output
    let mut screen = Vec::new();
    // Run the command - Purpose: Same entry the program uses
    let code = command_line_execute(&[&["model_import_bom_reconciler"], words].concat(), store, &mut screen, &mut Vec::new());
    // Return both - Purpose: The test checks them
    (code, String::from_utf8(screen).unwrap())
}

// Define a function called fresh - Purpose: A new fake for each test
fn fresh() -> FakeStore { FakeStore { calls: RefCell::default(), written: RefCell::default() } }

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Reads go through the adapter and the report is written through it
fn check_reads_two_files_and_writes_one() {
    // Make the fake - Purpose: Fresh record
    let store = fresh();
    // Run the check - Purpose: Covered model
    let (code, screen) = run(&store, &["check", "--model", "s3://b/m.pkl", "--lock", "gs://b/requirements.txt", "--output", "abfss://c/r.json"]);
    // Check the code and quiet screen - Purpose: The report went to the location
    assert_eq!((code, screen.as_str()), (0, ""));
    // Check the calls - Purpose: Exactly these, in this order
    assert_eq!(*store.calls.borrow(), ["read s3://b/m.pkl", "read gs://b/requirements.txt", "write abfss://c/r.json"]);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Each failure has its exit code and writes nothing
fn exit_codes_at_the_boundary() {
    // Make the fake - Purpose: Fresh record
    let store = fresh();
    // Check a missing input - Purpose: Exit three
    assert_eq!(run(&store, &["list_imports", "--model", "nowhere"]).0, 3);
    // Check a missing pin option - Purpose: Exit two
    assert_eq!(run(&store, &["check", "--model", "s3://b/m.pkl"]).0, 2);
    // Check both pin options - Purpose: Exit two
    assert_eq!(run(&store, &["check", "--model", "s3://b/m.pkl", "--lock", "a", "--bom", "b"]).0, 2);
    // Check an unknown command - Purpose: Exit two
    assert_eq!(run(&store, &["explode"]).0, 2);
    // Check that an input is never overwritten - Purpose: Exit two
    assert_eq!(run(&store, &["list_imports", "--model", "s3://b/m.pkl", "--output", "s3://b/m.pkl"]).0, 2);
    // Check help - Purpose: Success
    assert_eq!(run(&store, &["--help"]).0, 0);
    // Check nothing was written - Purpose: Failures leave no file
    assert!(store.written.borrow().is_empty());
}
