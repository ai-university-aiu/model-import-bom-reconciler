// Import the shared builders - Purpose: Hand-made pickle bytes
mod common;
// Import the builders used here - Purpose: joblib layout and short texts
use common::{joblib_pickle, short_text};
// Import the reader - Purpose: The behaviour under test
use model_import_bom_reconciler::model_reader::model_reader_read_imports;

// Define a function finding where the data type call ends - Purpose: Data type settings are applied right there
fn after_data_type(bytes: &[u8]) -> usize {
    // Find the end of the call - Purpose: Same arguments in every built file
    bytes.windows(4).position(|window| window == b"\x89\x88\x87R").expect("call") + 4
}

// Define a function applying settings to the data type of a file - Purpose: Build one hostile variant
fn with_settings(code: &str, items: &[u8]) -> Vec<u8> {
    // Find the element size - Purpose: The data must match it
    let size = code[1..].parse().expect("size");
    // Start from the plain layout - Purpose: One element of that size
    let mut bytes = joblib_pickle(code, 1, &vec![0; size]);
    // Find the insertion point - Purpose: After the constructor call
    let at = after_data_type(&bytes);
    // Wrap the items as a tuple and apply them - Purpose: The state opcode sequence
    let state = [b"(".as_slice(), items, b"tb"].concat();
    // Insert it - Purpose: Finish the file
    bytes.splice(at..at, state);
    // Hand it back - Purpose: To the reader
    bytes
}

// Define a function making the usual eight settings with a size and flags - Purpose: What numpy writes
fn settings(size: u8, flags: u8) -> Vec<u8> {
    // Version and byte order - Purpose: First two items
    let mut items = [b"K\x03".to_vec(), short_text("|")].concat();
    // Sub array, names, fields, size, alignment and flags - Purpose: The other six
    items.extend_from_slice(&[b'N', b'N', b'N', b'K', size, b'K', 1, b'K', flags]);
    // Hand them back - Purpose: Ready to wrap
    items
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the older layout test - Purpose: numpy reads the size from another place in a six item state
fn an_older_settings_layout_is_refused() {
    // Version one holds sub array, fields, size and alignment - Purpose: numpy would use eight bytes per element
    let items = [b"K\x01".to_vec(), short_text("|"), b"NNK\x08K\x10".to_vec()].concat();
    // Loop block: for a record type and a text type - Purpose: Both take their size from the state
    for code in ["V16", "S16"] {
        // Require a refusal - Purpose: The skipped length would be wrong
        assert!(model_reader_read_imports(&with_settings(code, &items)).is_err(), "{code}");
    }
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the object flag test - Purpose: The flags decide whether numpy reads raw bytes or a pickle
fn flags_that_disagree_with_the_data_type_are_refused() {
    // A number type claiming to hold objects - Purpose: joblib would read a pickle
    assert!(model_reader_read_imports(&with_settings("f8", &settings(8, 63))).is_err());
    // An object type claiming to hold none - Purpose: joblib would read raw bytes
    assert!(model_reader_read_imports(&with_settings("O8", &settings(8, 0))).is_err());
    // An ordinary number type is still read - Purpose: What numpy really writes
    assert!(model_reader_read_imports(&with_settings("f8", &settings(8, 0))).is_ok());
}

// Define a function making an array file with extra opcodes around the description - Purpose: Hostile reuse of the wrapper or its dictionary
fn reused(before_entries_end: &[u8], after_entries: &[u8]) -> Vec<u8> {
    // Start from the plain layout without data - Purpose: The data is added below
    let mut bytes = joblib_pickle("f8", 1, &[]);
    // Remove the build and stop - Purpose: Opcodes are added before them
    bytes.truncate(bytes.len() - 7);
    // Save the dictionary as modern pickles do - Purpose: It can be reached again
    let at = bytes.windows(3).position(|window| window == b"\x81}(").expect("dictionary") + 2;
    // Add the save opcode - Purpose: Slot zero
    bytes.insert(at, 0x94);
    // Add the caller's entries - Purpose: Before the dictionary is closed
    bytes.extend_from_slice(before_entries_end);
    // Close the dictionary - Purpose: Entries are stored
    bytes.push(b'u');
    // Add the caller's trick - Purpose: Before the build
    bytes.extend_from_slice(after_entries);
    // Build, pad, give eight data bytes and stop - Purpose: A complete file
    bytes.extend_from_slice(b"b\x01\x00\0\0\0\0\0\0\0\0.");
    // Hand it back - Purpose: To the reader
    bytes
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the shared dictionary test - Purpose: A change through a second reference is invisible to a reader that copies
fn a_description_changed_through_a_second_reference_is_refused() {
    // Write a new shape of zero elements - Purpose: The hidden change
    let change = [b"(".to_vec(), short_text("shape"), b"K\x00\x85u0".to_vec()].concat();
    // Loop block: for a fetched copy and a duplicate - Purpose: Both reach the same dictionary
    for reach in [b"h\x00".as_slice(), b"2"] {
        // Require a refusal - Purpose: The reader cannot know the real shape
        assert!(model_reader_read_imports(&reused(b"", &[reach, &change].concat())).is_err());
    }
    // The unchanged file is read - Purpose: The builder itself is sound
    model_reader_read_imports(&reused(b"", b"")).expect("unchanged");
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the unexpected entry test - Purpose: An entry can replace the method that reads the data
fn an_unexpected_description_entry_is_refused() {
    // Replace the reading method with a harmless builtin - Purpose: joblib would then skip nothing
    let entry = [short_text("read"), b"cbuiltins\nid\n".to_vec()].concat();
    // Require a refusal - Purpose: Fail closed
    assert!(model_reader_read_imports(&reused(&entry, b"")).is_err());
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the wrapper reuse test - Purpose: joblib writes each wrapper once and never fetches it
fn a_saved_array_wrapper_cannot_be_reached_again() {
    // Make a file whose wrapper is saved as it is made - Purpose: Slot one
    let mut bytes = joblib_pickle("f8", 1, &[0; 8]);
    // Find the making of the wrapper - Purpose: Save right after it
    let at = bytes.windows(2).position(|window| window == b")\x81").expect("wrapper") + 2;
    // Save it in a numbered slot - Purpose: Fetchable later
    bytes.splice(at..at, *b"q\x07");
    // Drop the stop, fetch the wrapper and discard it - Purpose: A second reference
    bytes.pop();
    // Fetch, discard and stop - Purpose: A complete file
    bytes.extend_from_slice(b"h\x070.");
    // Require a refusal - Purpose: Its settings could be changed
    assert!(model_reader_read_imports(&bytes).is_err());
}
