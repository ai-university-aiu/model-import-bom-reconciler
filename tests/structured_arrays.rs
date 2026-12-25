// Import the shared builders - Purpose: Hand-made pickle bytes
mod common;
// Import the builders used here - Purpose: joblib layout and short texts
use common::{joblib_pickle, short_text};
// Import the reader - Purpose: The behaviour under test
use model_import_bom_reconciler::model_reader::model_reader_read_imports;

// Define a function making a structured array file whose data type state states a size - Purpose: The layout joblib writes for decision tree nodes
fn structured(code: &str, stated: u8, data: &[u8]) -> Vec<u8> {
    // Start from the plain layout - Purpose: Shape, data type and alignment
    let mut bytes = joblib_pickle(code, 1, data);
    // Find the end of the data type call - Purpose: The state is applied right after it
    let at = bytes.windows(4).position(|window| window == b"\x89\x88\x87R").expect("call") + 4;
    // Start the state with its version and byte order - Purpose: As numpy writes it
    let mut state = b"(K\x03".to_vec();
    // Add the byte order - Purpose: Not applicable for structures
    state.extend(short_text("|"));
    // Add no sub array, no names, no fields, then size, alignment and flags - Purpose: The size is the sixth item
    state.extend_from_slice(&[b'N', b'N', b'N', b'K', stated, b'K', 1, b'K', 16, b't', b'b']);
    // Insert the state - Purpose: Build the finished file
    bytes.splice(at..at, state);
    // Return the file - Purpose: Hand it to the reader
    bytes
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the structured data test - Purpose: Decision trees and forests saved with joblib must be read
fn structured_array_data_is_stepped_over() {
    // Read a sixteen byte record whose bytes look like opcodes - Purpose: Data must not be read as opcodes
    let scan = model_reader_read_imports(&structured("V16", 16, &[b'c'; 16])).expect("structured");
    // Check the skipped bytes - Purpose: Padding byte, filler and data
    assert_eq!(scan.skipped_array_bytes, 20);
    // Check the imports - Purpose: Wrapper and data type only
    assert_eq!(scan.references.len(), 2);
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the object record test - Purpose: joblib writes records holding objects as a nested pickle, which must not be skipped
fn structured_arrays_holding_a_pickle_are_refused() {
    // Put a nested pickle that imports a module where the data goes, without padding - Purpose: The hidden import case
    let mut bytes = structured("V16", 16, &[]);
    // Drop the padding bytes and the stop - Purpose: The nested pickle starts at once
    bytes.truncate(bytes.len() - 5);
    // Add the nested pickle - Purpose: It would import a module
    bytes.extend(common::modern_pickle(&[("xgboost", "Booster")]));
    // Close the outer pickle - Purpose: A complete file
    bytes.push(b'.');
    // Require a refusal - Purpose: Never skip an import
    assert!(model_reader_read_imports(&bytes).is_err());
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the size change test - Purpose: joblib would skip the size the state sets
fn structured_data_type_that_changes_its_size_is_refused() {
    // Require a refusal when the state disagrees with the code - Purpose: The skip length would be wrong
    assert!(model_reader_read_imports(&structured("V16", 8, &[0; 16])).is_err());
}
