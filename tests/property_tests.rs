// Bring in the hand-made file builders - Purpose: Mutate real shapes too
mod common;
// Import the reader - Purpose: The part under test
use model_import_bom_reconciler::model_reader::model_reader_read_imports;
// Import the pin parsers - Purpose: The part under test
use model_import_bom_reconciler::pin_sources::{pin_sources_parse, PinFormat};
// Import the property testing tools - Purpose: Random inputs
use proptest::prelude::*;

// Start the property block - Purpose: Many random cases per property
proptest! {
    // Set the case count - Purpose: Enough to find easy crashes quickly
    #![proptest_config(ProptestConfig::with_cases(3000))]

    // Mark the test - Purpose: Run it with cargo
    #[test]
    // Define the property - Purpose: Random bytes never crash the reader
    fn random_model_bytes_never_crash(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        // Read and ignore the answer - Purpose: Only a panic fails
        let _ = model_reader_read_imports(&bytes);
    }

    // Mark the test - Purpose: Run it with cargo
    #[test]
    // Define the property - Purpose: Damaged real shapes never crash
    fn damaged_files_never_crash(position in 0usize..400, value in any::<u8>(), kind in 0usize..3) {
        // Pick a shape - Purpose: Pickle, joblib or ZIP
        let mut bytes = match kind { 0 => common::modern_pickle(&[("numpy", "a")]), 1 => common::joblib_pickle("f8", 2, &[0; 16]), _ => common::stored_zip(&[("a.pkl", &common::modern_pickle(&[("numpy", "a")]))]) };
        // Damage one byte - Purpose: Hit lengths and offsets
        let at = position % bytes.len();
        // Store the new value - Purpose: The damage itself
        bytes[at] = value;
        // Read and ignore the answer - Purpose: Only a panic fails
        let _ = model_reader_read_imports(&bytes);
    }

    // Mark the test - Purpose: Run it with cargo
    #[test]
    // Define the property - Purpose: Random pin text never crashes
    fn random_pin_text_never_crashes(text in "\\PC{0,200}") {
        // Loop block: for each format, parse - Purpose: Every parser
        for format in [PinFormat::Requirements, PinFormat::Poetry, PinFormat::Uv, PinFormat::CycloneDx] { let _ = pin_sources_parse(text.as_bytes(), format); }
    }

    // Mark the test - Purpose: Run it with cargo
    #[test]
    // Define the property - Purpose: Every import written is found
    fn every_written_import_is_found(names in proptest::collection::vec("[a-z]{1,12}", 1..20)) {
        // Pair each name with itself - Purpose: Build the pickle
        let pairs: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
        // Read it back - Purpose: Count and order preserved
        let found: Vec<String> = model_reader_read_imports(&common::modern_pickle(&pairs)).unwrap().references.into_iter().map(|r| r.module).collect();
        // Compare - Purpose: Nothing lost
        prop_assert_eq!(found, names);
    }
}
