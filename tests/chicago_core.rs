// Bring in the hand-made file builders - Purpose: No test ever loads a model
mod common;
// Import the builders - Purpose: Make pickles from bytes
use common::{joblib_pickle, modern_pickle, short_text, stored_zip};
// Import the error kinds - Purpose: Check which failure happened
use model_import_bom_reconciler::error_model::ErrorKind;
// Import the mapping table - Purpose: Join modules to distributions
use model_import_bom_reconciler::mapping_table::MappingTable;
// Import the reader - Purpose: The part under test
use model_import_bom_reconciler::model_reader::model_reader_read_imports;
// Import the pin parsers - Purpose: The part under test
use model_import_bom_reconciler::pin_sources::{pin_sources_parse, PinFormat};
// Import the reconciliation - Purpose: The part under test
use model_import_bom_reconciler::reconciliation::reconciliation_check;

// Define a function called imports with model bytes - Purpose: List imports as dotted words
fn imports(bytes: &[u8]) -> Vec<String> {
    // Read and format each reference - Purpose: Short expected values
    model_reader_read_imports(bytes).unwrap().references.iter().map(|r| format!("{}.{}", r.module, r.name)).collect()
}

// Define a function called reasons with a model, a pin text and a format - Purpose: Run the whole join and list why references are uncovered
fn reasons(model: &[u8], pins: &str, format: PinFormat) -> Vec<String> {
    // Read the model - Purpose: First input
    let scan = model_reader_read_imports(model).unwrap();
    // Read the pins - Purpose: Second input
    let pins = pin_sources_parse(pins.as_bytes(), format).unwrap();
    // Reconcile and format - Purpose: Short expected values
    reconciliation_check(&scan, &pins, &MappingTable::mapping_table_default()).uncovered_references.iter().map(|u| format!("{}:{}", u.module, u.reason)).collect()
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Every import opcode form is found
fn every_import_opcode_is_found() {
    // Check the modern form - Purpose: STACK_GLOBAL
    assert_eq!(imports(&modern_pickle(&[("sklearn.tree", "Tree")])), ["sklearn.tree.Tree"]);
    // Check the old form - Purpose: GLOBAL in protocol zero
    assert_eq!(imports(b"cnumpy\nndarray\n."), ["numpy.ndarray"]);
    // Check the instance form - Purpose: INST
    assert_eq!(imports(b"(ipandas\nDataFrame\n."), ["pandas.DataFrame"]);
    // Check the object form - Purpose: OBJ uses an already imported class
    assert_eq!(imports(b"(cscipy\nsparse\no."), ["scipy.sparse"]);
    // Check memo reuse - Purpose: The module text is fetched from memory
    assert_eq!(imports(b"\x80\x04]\x94(\x8c\x02os\x94\x8c\x01a\x94\x93h\x01\x8c\x01b\x94\x93e."), ["os.a", "os.b"]);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Unknown names are never dropped
fn unresolved_imports_are_reported() {
    // Check an extension code - Purpose: Named only by number
    assert_eq!(reasons(b"\x80\x02\x82\x01.", "", PinFormat::Requirements), [":unresolved_import"]);
    // Check a computed operand - Purpose: A number is not a module name
    assert_eq!(reasons(b"\x80\x04K\x01K\x02\x93.", "", PinFormat::Requirements), [":unresolved_import"]);
    // Check a dynamic import - Purpose: It can import anything
    assert_eq!(reasons(&modern_pickle(&[("importlib", "import_module")]), "", PinFormat::Requirements), ["importlib:dynamic_import"]);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Anything unexplained stops the run
fn unreadable_models_are_refused() {
    // Loop block: for each broken input, expect refusal - Purpose: Fail closed
    for bytes in [&b""[..], b"cnumpy\nndarray\n", b"N.garbage", b"\x1f\x8b\x08\x00", b"x\x9c\x00", b"N N.", b"(.", b"\x80\x04\x94."] {
        // Check the kind - Purpose: Exit code three
        assert_eq!(model_reader_read_imports(bytes).unwrap_err().kind, ErrorKind::Unreadable, "{bytes:?}");
    }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Several pickles in a row are all read
fn consecutive_pickles_are_all_read() {
    // Join two pickles - Purpose: The second must not be missed
    let bytes = [modern_pickle(&[("numpy", "a")]), modern_pickle(&[("torch", "b")])].concat();
    // Check both - Purpose: Both imports found
    assert_eq!(imports(&bytes), ["numpy.a", "torch.b"]);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: joblib array data is stepped over
fn joblib_raw_arrays_are_skipped() {
    // Read a two element array whose bytes look like opcodes - Purpose: Data must not be read as opcodes
    let scan = model_reader_read_imports(&joblib_pickle("f8", 2, &[b'c'; 16])).unwrap();
    // Check the count of skipped bytes - Purpose: Padding byte, filler and data
    assert_eq!(scan.skipped_array_bytes, 20);
    // Check the imports - Purpose: Wrapper and data type only
    assert_eq!(scan.references.len(), 2);
    // Check an object array - Purpose: Its inner pickle is read
    assert!(imports(&{ let mut b = joblib_pickle("O8", 1, &[]); b.truncate(b.len() - 5); b.extend(modern_pickle(&[("xgboost", "Booster")])); b.push(b'.'); b }).contains(&"xgboost.Booster".to_string()));
    // Check an unknown type - Purpose: Its size cannot be trusted, so it is refused
    assert!(model_reader_read_imports(&joblib_pickle("Q8", 1, &[0; 8])).is_err());
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: ZIP containers are opened
fn zip_members_are_read() {
    // Build a container with two members of one name - Purpose: Neither may hide the other
    let zip = stored_zip(&[("m/data.pkl", &modern_pickle(&[("torch", "a")])), ("m/data.pkl", &modern_pickle(&[("numpy", "b")])), ("m/version", b"3")]);
    // Read it - Purpose: Both pickle members
    let scan = model_reader_read_imports(&zip).unwrap();
    // Check the references - Purpose: Both found
    assert_eq!(scan.references.len(), 2);
    // Check the count of other members - Purpose: Reported honestly
    assert_eq!((scan.members_read.len(), scan.members_not_examined), (2, 1));
    // Check a container with no pickle - Purpose: Nothing to check is an error
    assert!(model_reader_read_imports(&stored_zip(&[("a.txt", b"x")])).is_err());
    // Check a truncated container - Purpose: Fail closed
    assert!(model_reader_read_imports(&zip[..zip.len() - 5]).is_err());
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Only exact pins cover
fn requirements_file_coverage() {
    // Build a model with five imports - Purpose: One for each outcome
    let model = modern_pickle(&[("sklearn.tree", "T"), ("numpy", "a"), ("cv2", "c"), ("mystery", "m"), ("__main__", "M")]);
    // Write the pins - Purpose: A range, a pin with a hash, and nothing for cv2
    let pins = "# c\nscikit-learn>=1.0\nNumPy[extra] == 2.0.1 \\\n  --hash=sha256:ab  # why\n-r other.txt\n";
    // Check the reasons - Purpose: Sorted by module
    assert_eq!(reasons(&model, pins, PinFormat::Requirements), ["__main__:main_module", "cv2:not_listed", "mystery:unmapped_module", "sklearn.tree:not_pinned"]);
    // Check wildcards - Purpose: A wildcard is not exact
    assert_eq!(reasons(&modern_pickle(&[("numpy", "a")]), "numpy==1.*\n", PinFormat::Requirements), ["numpy:not_pinned"]);
    // Check the standard library - Purpose: Never needs a pin
    assert!(reasons(&modern_pickle(&[("collections", "OrderedDict"), ("__builtin__", "set"), ("copy_reg", "_reconstructor")]), "", PinFormat::Requirements).is_empty());
    // Check a bad line - Purpose: Schema error
    assert_eq!(pin_sources_parse(b"numpy ==\n", PinFormat::Requirements).unwrap_err().kind, ErrorKind::Schema);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: The other three pin formats work
fn lock_files_and_bills_of_materials() {
    // Build the model - Purpose: One third party import
    let model = modern_pickle(&[("sklearn", "a")]);
    // Write a lock entry - Purpose: Shared by both lock formats
    let lock = "version = 1\n[[package]]\nname = \"scikit_learn\"\nversion = \"1.5.0\"\n";
    // Check the poetry form - Purpose: Covered
    assert!(reasons(&model, lock, PinFormat::Poetry).is_empty());
    // Check the uv form - Purpose: Covered
    assert!(reasons(&model, lock, PinFormat::Uv).is_empty());
    // Write a nested bill of materials - Purpose: Components may nest
    let bom = r#"{"bomFormat":"CycloneDX","components":[{"name":"x","components":[{"name":"scikit-learn","version":"1.5.0","purl":"pkg:pypi/scikit-learn@1.5.0"}]}]}"#;
    // Check it - Purpose: Covered
    assert!(reasons(&model, bom, PinFormat::CycloneDx).is_empty());
    // Check another ecosystem - Purpose: An npm package does not count
    assert_eq!(reasons(&model, r#"{"bomFormat":"CycloneDX","components":[{"name":"scikit-learn","version":"1","purl":"pkg:npm/scikit-learn@1"}]}"#, PinFormat::CycloneDx), ["sklearn:not_listed"]);
    // Loop block: for each bad file, expect a schema error - Purpose: Exit code two
    for (text, format) in [("{}", PinFormat::CycloneDx), (r#"{"bomFormat":"CycloneDX","bomFormat":"CycloneDX"}"#, PinFormat::CycloneDx), ("a = 1", PinFormat::Poetry), ("[[package]]\nversion='1'", PinFormat::Uv)] {
        // Check the kind - Purpose: Refused
        assert_eq!(pin_sources_parse(text.as_bytes(), format).unwrap_err().kind, ErrorKind::Schema, "{text}");
    }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Users may extend the table
fn user_mapping_file() {
    // Start from the default - Purpose: Then extend
    let mut table = MappingTable::mapping_table_default();
    // Add a mapping and a first party module - Purpose: Both features
    table.mapping_table_extend(br#"{"schema_version":"1","mappings":{"mystery":["My_Dist"]},"first_party_modules":["mycode"]}"#).unwrap();
    // Read a model - Purpose: Both modules
    let scan = model_reader_read_imports(&modern_pickle(&[("mystery", "a"), ("mycode.net", "b")])).unwrap();
    // Reconcile - Purpose: Both satisfied
    assert!(reconciliation_check(&scan, &pin_sources_parse(b"my-dist==1", PinFormat::Requirements).unwrap(), &table).uncovered_references.is_empty());
    // Check an unknown field - Purpose: A misspelled field must not pass silently
    assert!(table.mapping_table_extend(br#"{"schema_version":"1","mapping":{}}"#).is_err());
    // Keep the helper used - Purpose: The text builder is shared
    assert_eq!(short_text("a").len(), 4);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Protocol zero writes accented text as single bytes, which is not UTF-8
fn protocol_zero_latin_text_is_accepted() {
    // Read a unicode line and a string line with high bytes before an import - Purpose: Real writers produce these
    assert_eq!(imports(b"(lV\xe9\naS'\xe9'\nacnumpy\nndarray\na."), ["numpy.ndarray"]);
    // Check a module name with such a byte - Purpose: A name is never guessed
    assert!(model_reader_read_imports(b"cn\xe9\nx\n.").is_err());
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: The large ZIP form is read, and a directory that hides entries is refused
fn large_zip_form_and_hidden_entries() {
    // Build a two member container - Purpose: One is a pickle
    let zip = stored_zip(&[("a.pkl", &modern_pickle(&[("numpy", "a")])), ("b.pkl", &modern_pickle(&[("torch", "b")]))]);
    // Check the large form - Purpose: Both members read
    assert_eq!(imports(&common::large_form_zip(&zip)), ["numpy.a", "torch.b"]);
    // Find the end record - Purpose: It is last
    let end = zip.len() - 22;
    // Copy the file - Purpose: Then understate the directory
    let mut hidden = zip.clone();
    // Claim one entry - Purpose: The second would be hidden
    (hidden[end + 8], hidden[end + 10]) = (1, 1);
    // Claim the size of one entry - Purpose: Sizes agree with the count
    hidden[end + 12] = 46 + 5;
    // Require refusal - Purpose: Nothing may be hidden
    assert!(model_reader_read_imports(&hidden).is_err());
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Address lines are warned about and deep nesting never crashes
fn addresses_and_deep_nesting() {
    // Read address lines - Purpose: They pin nothing
    let list = pin_sources_parse(b"git+https://example.invalid/x.git@v1#egg=x\nhttps://example.invalid/y.whl\nz @ https://example.invalid/z.whl\n", PinFormat::Requirements).unwrap();
    // Check the warnings and the listed name - Purpose: Two unread, one listed without a version
    assert_eq!((list.warnings.len(), list.pins.len(), list.pins[0].version.is_none()), (2, 1, true));
    // Build a very deep tuple - Purpose: Would overflow a naive reader
    let deep = [&b"N"[..], &vec![0x85; 2_000_000], b"."].concat();
    // Read it - Purpose: No crash
    assert!(model_reader_read_imports(&deep).unwrap().references.is_empty());
    // Build deep bill and lock text - Purpose: Parsers must refuse, not crash
    let (bom, lock) = ("[".repeat(100_000), format!("version = {}", "[".repeat(100_000)));
    // Require errors - Purpose: Refused
    assert!(pin_sources_parse(bom.as_bytes(), PinFormat::CycloneDx).is_err() && pin_sources_parse(lock.as_bytes(), PinFormat::Poetry).is_err());
}

// Define a function called wrapper with the bytes before the build, the bytes after it and a data type code - Purpose: Hand-make an array wrapper of one element with no alignment padding
fn wrapper(before_build: &[u8], after_build: &[u8], code: &str) -> Vec<u8> {
    // Start with the protocol and the wrapper instance - Purpose: The same opening joblib writes
    let mut bytes = b"\x80\x04cjoblib.numpy_pickle\nNumpyArrayWrapper\n)\x81}(".to_vec();
    // Add the shape and data type entries - Purpose: One element
    bytes.extend([short_text("shape"), b"K\x01\x85".to_vec(), short_text("dtype"), b"cnumpy\ndtype\n".to_vec(), short_text(code), b"\x89\x88\x87R".to_vec()].concat());
    // Close the dictionary, build and add what follows - Purpose: The caller chooses the rest
    bytes.extend([before_build, b"ub", after_build].concat());
    // Return the bytes - Purpose: Hand back the file
    bytes
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: No file may hide an import between the joblib reading and the plain pickle reading
fn joblib_files_cannot_hide_imports() {
    // Write eight data bytes that a plain pickle load would read as an import - Purpose: Harmless names that are never loaded
    let hidden = wrapper(b"", b"cevil\nx\n.", "f8");
    // Write a build inside a frame - Purpose: joblib would go on reading the frame as opcodes
    let framed = { let mut b = b"\x80\x04\x95\xc8\0\0\0\0\0\0\0".to_vec(); b.extend_from_slice(&wrapper(b"", b"\x00\0\0\0\0\0\0\0.", "f8")[2..]); b };
    // Write an object array whose inner pickle means something else to a plain load - Purpose: Saved values are numbered differently
    let memory = { let mut b = wrapper(b"", b"", "O8"); b.splice(2..2, [short_text("evil"), b"0".to_vec()].concat()); b.extend([&b"\x80\x04"[..], &short_text("numpy"), b"0h\x00", &short_text("a"), b"\x93..."].concat()); b.pop(); b };
    // Write a wrapper made through a helper function - Purpose: The reader would not know it is a wrapper
    let indirect = b"ccopy_reg\n_reconstructor\n(cjoblib.numpy_pickle\nNumpyArrayWrapper\nc__builtin__\nobject\nNtR.".to_vec();
    // Write the class under another spelling - Purpose: The same class by a dotted name
    let spelled = b"cjoblib\nnumpy_pickle.NumpyArrayWrapper\n)\x81.".to_vec();
    // Write a text type whose state changes its element size - Purpose: joblib would skip a different length
    let resized = wrapper(b"", b"\x00\0\0\0.", "U1");
    // Insert the state before the dictionary is closed - Purpose: Element size four hundred instead of four
    let resized = { let mut b = resized; let at = b.windows(4).position(|w| w == b"\x89\x88\x87R").unwrap() + 4; b.splice(at..at, b"(K\x03\x8c\x01<NNNM\x90\x01K\x04K\x00tb".to_vec()); b };
    // Write a second shape under an escaped spelling - Purpose: A key the reader cannot decode must not be dropped
    let escaped = wrapper(b"S'sh\\x61pe'\nK\x02\x85", b"\x00\0\0\0\0\0\0\0.", "f8");
    // Loop block: for each crafted file, require refusal - Purpose: Fail closed
    for (name, bytes) in [("hidden", hidden), ("framed", framed), ("memory", memory), ("indirect", indirect), ("spelled", spelled), ("resized", resized), ("escaped", escaped)] {
        // Check the kind - Purpose: Exit code three
        assert_eq!(model_reader_read_imports(&bytes).map(|s| s.references.len()).map_err(|e| e.kind), Err(ErrorKind::Unreadable), "{name}");
    }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Once a plain load must already have stopped, a later object array cannot hide anything
fn object_array_after_numeric_data_is_read() {
    // Build a numeric wrapper then an object wrapper that fetches a saved value - Purpose: The order real writers often produce
    let first = wrapper(b"", b"", "f8");
    // Build the object wrapper with its nested pickle - Purpose: The nested pickle numbers its own saved values from zero
    let second = [wrapper(b"", b"", "O8")[2..].to_vec(), b"\x80\x04".to_vec(), short_text("numpy"), b"0h\x00".to_vec(), short_text("a"), b"\x93.".to_vec()].concat();
    // Join them in a list with eight data bytes after the first - Purpose: One stream
    let bytes = [&b"\x80\x04]("[..], &first[2..], &[0; 8], &second, b"e."].concat();
    // Require the nested import - Purpose: Read as joblib reads it
    assert!(imports(&bytes).contains(&"numpy.a".to_string()));
}

// Define a function called word with a text - Purpose: Encode a short text that saves no value
fn word(text: &str) -> Vec<u8> {
    // Drop the save opcode from the usual form - Purpose: Saved value numbers stay where the test put them
    short_text(text)[..text.len() + 2].to_vec()
}

// Define a function called names_first with the opcodes that make saved value three and the opcodes that follow the object array - Purpose: Hand-make joblib's layout for an object that holds a text array before other data
fn names_first(third: &[u8], rest: &[u8]) -> Vec<u8> {
    // Start with the protocol and import a class, filling saved values zero to two - Purpose: The opening joblib writes for an estimator
    let mut bytes = [&b"\x80\x04"[..], &short_text("sklearn.linear_model"), &short_text("LinearRegression"), b"\x93\x94"].concat();
    // Add the opcodes that make saved value three - Purpose: The nested pickle's fetch lands here under a plain load
    bytes.extend_from_slice(third);
    // Add the object array wrapper without its protocol header - Purpose: joblib puts the nested pickle right after it
    bytes.extend_from_slice(&wrapper(b"", b"", "O8")[2..]);
    // Write the nested pickle's first import, filling its values zero to two - Purpose: As numpy does
    let nested = [&b"\x80\x05"[..], &short_text("numpy._core.multiarray"), &short_text("_reconstruct"), b"\x93\x94"].concat();
    // Save the word numpy as value three and fetch it for a second import - Purpose: The exact reuse real files contain
    bytes.extend([&nested[..], b"0", &short_text("numpy"), b"0h\x03", &short_text("dtype"), b"\x93."].concat());
    // Add what follows and pair the two values - Purpose: One value remains at the stop
    bytes.extend([rest, b"\x86."].concat());
    // Return the bytes - Purpose: Hand back the file
    bytes
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: A text array stored first is read when a plain load must stop without importing
fn joblib_text_array_first_is_read() {
    // Make an empty text from the text class - Purpose: Python refuses an empty module name
    let empty = [&b"0"[..], &word("builtins"), &word("str"), b"\x93)\x81\x94"].concat();
    // Loop block: for an object made with no arguments, a tuple, a number, the empty value and an empty text - Purpose: None of these can name a module
    for third in [&b")\x81\x94"[..], b"0)\x94", b"0K\x07\x94", b"0N\x94", &empty] {
        // Require the nested import - Purpose: Read as joblib reads it
        assert!(imports(&names_first(third, b"")).contains(&"numpy.dtype".to_string()), "{third:?}");
    }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Once a plain load has ended at the first object array, a later one cannot mislead it
fn joblib_second_object_array_is_read() {
    // Add a second object array that fetches a saved value - Purpose: A plain load never gets this far
    let second = [wrapper(b"", b"", "O8")[2..].to_vec(), b"\x80\x04".to_vec(), short_text("numpy"), b"0h\x00".to_vec(), short_text("a"), b"\x93.\x86".to_vec()].concat();
    // Require both imports - Purpose: joblib's reading is unchanged
    assert!(imports(&names_first(b")\x81\x94", &second)).contains(&"numpy.a".to_string()));
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Anything that could be a module name under a plain load is still refused
fn joblib_text_array_first_cannot_hide_imports() {
    // Start the text class after discarding the unused class, saving nothing - Purpose: Saved value three must be the crafted value
    let text_class = [&b"0"[..], &word("builtins"), &word("str"), b"\x93"].concat();
    // Make saved value three a text - Purpose: A plain load would import it
    let text = names_first(&[&b"0"[..], &word("evil"), b"\x94"].concat(), b"");
    // Make it by calling a function - Purpose: The result could be a text
    let called = names_first(&[&text_class[..], &word("evil"), b"\x85R\x94"].concat(), b"");
    // Make a text object from an argument - Purpose: A plain load would get that text
    let argued = names_first(&[&text_class[..], &word("evil"), b"\x85\x81\x94"].concat(), b"");
    // Make it with keyword arguments - Purpose: They could set the text
    let keyword = names_first(b")}\x92\x94", b"");
    // Import a value that is not the array wrapper - Purpose: A module can export a text
    let exported = names_first(&[&b"0"[..], &word("os"), &word("sep"), b"\x93\x94"].concat(), b"");
    // Fetch an unknown value from outside the file - Purpose: It could be anything
    let outside = names_first(&[&b"0"[..], &word("id"), b"Q\x94"].concat(), b"");
    // Write a long text that is not kept - Purpose: It is still a text
    let long = names_first(&[&b"0X\x01\x04\0\0"[..], &[b'a'; 1025], b"\x94"].concat(), b"");
    // Apply state to the class before making an object from it - Purpose: The class could then make a text
    let altered = names_first(b"N}\x86b)\x81\x94", b"");
    // Take the accepted form - Purpose: The next file changes only one thing
    let mut early = names_first(b")\x81\x94", b"");
    // Find the end of the nested pickle's first import - Purpose: An extra import goes right after it
    let at = early.windows(7).position(|w| w == b"\x93\x940\x8c\x05nu").unwrap() + 2;
    // Import with a module saved outside, which only a plain load can fill - Purpose: Stopping later must not excuse it
    early.splice(at..at, b"h\x00\x8c\x01y\x930".iter().copied());
    // Loop block: for each crafted file, require refusal - Purpose: Fail closed
    for (name, bytes) in [("text", text), ("called", called), ("argued", argued), ("keyword", keyword), ("exported", exported), ("outside", outside), ("long", long), ("altered", altered), ("early", early)] {
        // Read the crafted file - Purpose: It must fail
        let error = model_reader_read_imports(&bytes).expect_err(name);
        // Check the kind and the reason - Purpose: Refused by the comparison, not by some damage in the test file
        assert!(error.kind == ErrorKind::Unreadable && error.message.contains("imports something else under a plain load"), "{name}: {}", error.message);
    }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: The comparison must not stop at this tool's own size limit and call that a plain stop
fn joblib_comparison_limit_is_refused() {
    // Fill two and a half million saved values outside the array - Purpose: Below the limit on its own
    let outer = [&b"\x80\x04"[..], &short_text("evil"), b"N", &[0x94; 2_500_000], b"0"].concat();
    // Fill two million more inside and then fetch saved value zero - Purpose: Together they pass the limit
    let nested = [&b"\x80\x04N"[..], &[0x94; 2_000_000], b"0", &short_text("numpy"), b"0h\x00", &short_text("a"), b"\x93."].concat();
    // Join the file - Purpose: A real plain load has no such limit and would import the outside text
    let bytes = [&outer[..], &wrapper(b"", b"", "O8")[2..], &nested, b"\x86."].concat();
    // Require refusal - Purpose: Fail closed
    assert_eq!(model_reader_read_imports(&bytes).map(|s| s.references.len()).map_err(|e| e.kind), Err(ErrorKind::Unreadable));
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: A name that Python decodes differently is never reported as read here
fn old_unicode_name_outside_plain_letters_is_unresolved() {
    // Read a module name with two bytes outside plain letters - Purpose: Python reads them as two characters, not one
    let found = imports(b"\x80\x04Vcaf\xc3\xa9\nVx\n\x93.");
    // Require an unresolved reference - Purpose: Fail closed
    assert_eq!(found, ["."]);
}
