// Import the shared builders - Purpose: Hand-made pickle bytes
mod common;
// Import the builders used here - Purpose: Imports and short texts
use common::{modern_pickle, short_text};
// Import the reader - Purpose: The behaviour under test
use model_import_bom_reconciler::model_reader::model_reader_read_imports;

// Define a function wrapping a pickle in a frame that claims more bytes than the pickle uses - Purpose: The hostile layout
fn overstated_frame(stop_at: &[u8], extra: &[u8]) -> Vec<u8> {
    // Start with the protocol header - Purpose: Protocol four needs it before a frame
    let mut bytes = vec![0x80, 4];
    // Add the frame header with a length that reaches past the stop - Purpose: One byte more than the pickle itself plus the import that follows
    let claimed = (stop_at.len() + extra.len()) as u64;
    bytes.push(0x95);
    bytes.extend_from_slice(&claimed.to_le_bytes());
    // Add the pickle, which stops on its own - Purpose: Nothing after this is read as its opcodes
    bytes.extend_from_slice(stop_at);
    // Add bytes the frame claims but the pickle does not use - Purpose: A real reader still takes them from the file
    bytes.extend_from_slice(extra);
    // Return the file - Purpose: Hand it to the reader
    bytes
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the hidden import test - Purpose: An import placed after the real stop, inside the claimed frame, must not be missed
fn an_import_hidden_past_the_stop_inside_a_frame_is_refused() {
    // A tiny complete pickle - Purpose: Pushes one value and stops
    let stop_at = [b'N', b'.'];
    // An import that a real reader would still consume from the oversized frame - Purpose: What must not be missed
    let hidden = modern_pickle(&[("hidden_module", "hidden_name")]);
    // Require a refusal - Purpose: Fail closed rather than miss it
    assert!(model_reader_read_imports(&overstated_frame(&stop_at, &hidden)).is_err());
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the nested case test - Purpose: joblib reads an object array as a pickle of its own, inside the same hazard
fn an_import_hidden_past_the_stop_of_an_object_array_is_refused() {
    // Build the array wrapper state - Purpose: An object array with no elements
    let state = [b"(K\x03".to_vec(), short_text("|"), b"NNNJ\xff\xff\xff\xffJ\xff\xff\xff\xffK\x01".to_vec(), b"tb".to_vec()].concat();
    // Build the outer pickle up to the nested pickle - Purpose: Everything before the array data
    let head = [
        b"\x80\x04cjoblib.numpy_pickle\nNumpyArrayWrapper\n)\x81}(".to_vec(),
        short_text("shape"), b"K\x00\x85".to_vec(),
        short_text("dtype"), b"cnumpy\ndtype\n".to_vec(), short_text("O8"), b"\x89\x88\x87R".to_vec(), state,
        short_text("numpy_array_alignment_bytes"), b"K\x10u".to_vec(),
    ].concat();
    // The nested pickle, framed to claim more than it uses - Purpose: A tiny value, then room for a hidden import
    let hidden = modern_pickle(&[("hidden_module", "hidden_name")]);
    let nested = overstated_frame(b"N.", &hidden);
    // Close the outer pickle after the nested one - Purpose: Build, pad, no data, stop
    let bytes = [head, nested, b"b\x01\0.".to_vec()].concat();
    // Require a refusal - Purpose: Fail closed rather than miss the hidden import
    assert!(model_reader_read_imports(&bytes).is_err());
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the honest multi-frame test - Purpose: A real writer's frame always ends exactly at the stop or at the next frame
fn a_frame_that_ends_exactly_at_the_stop_is_read() {
    // A pickle with no frame at all - Purpose: The check must not refuse an ordinary file
    assert!(model_reader_read_imports(&modern_pickle(&[("plain_module", "plain_name")])).is_ok());
    // A pickle whose frame ends exactly where the pickle stops - Purpose: What real writers produce
    assert!(model_reader_read_imports(&overstated_frame(&modern_pickle(&[("framed_module", "framed_name")]), &[])).is_ok());
}
