// Import the process runner - Purpose: Conformance is checked through the real program
use std::process::Command;

// Define a function called run_case with words - Purpose: Run the program inside the conformance folder
fn run_case(words: &[&str]) -> (i32, String) {
    // Run it - Purpose: Relative paths keep output independent of location
    let output = Command::new(env!("CARGO_BIN_EXE_model_import_bom_reconciler")).args(words).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/conformance")).output().unwrap();
    // Return code and combined streams - Purpose: Exactly one of them is used by any case
    (output.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

// Define a function called schema_check with a schema name and a document - Purpose: Every JSON output must match its published schema
fn schema_check(name: &str, document: &serde_json::Value) {
    // Read the schema - Purpose: The published file
    let schema: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    // Compile it - Purpose: A broken schema fails here
    let validator = jsonschema::validator_for(&schema).unwrap();
    // Collect the faults - Purpose: Show them all
    let faults: Vec<String> = validator.iter_errors(document).map(|e| e.to_string()).collect();
    // Require none - Purpose: The output matches
    assert!(faults.is_empty(), "{name}: {faults:?}");
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Every case gives its exact exit code and bytes, twice, and matches its schema
fn every_case_is_byte_exact() {
    // List the case files - Purpose: One folder of cases
    let mut cases: Vec<_> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/conformance/cases")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Require a real suite - Purpose: An empty folder must not pass
    assert!(cases.len() >= 18, "only {} cases", cases.len());
    // Loop block: for each case, run and compare - Purpose: The contract
    for path in cases {
        // Read the case - Purpose: Arguments and exit code
        let case: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        // Take the words - Purpose: Command line arguments
        let words: Vec<&str> = case["arguments"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
        // Run twice - Purpose: Reports must be identical
        let (first, second) = (run_case(&words), run_case(&words));
        // Read the expected output - Purpose: Stored beside the case
        let expected = std::fs::read_to_string(path.with_extension("expected")).unwrap();
        // Compare the code and bytes - Purpose: Exactness
        assert_eq!(first, (case["exit_code"].as_i64().unwrap() as i32, expected), "{path:?}");
        // Compare the repeat - Purpose: Determinism
        assert_eq!(first, second);
        // Check JSON outputs against a schema - Purpose: Text outputs have none
        if let Ok(document) = serde_json::from_str::<serde_json::Value>(&first.1) {
            // Choose the schema - Purpose: By the shape of the document
            let name = if document.get("error").is_some() { "error_response" } else if document.get("status").is_some() { "check_report" } else { "import_listing" };
            // Validate - Purpose: The published contract
            schema_check(name, &document);
        }
    }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: The shipped mapping file matches its schema and unknown fields do not
fn mapping_file_schema() {
    // Check the shipped mapping file - Purpose: Accepted
    schema_check("mapping_file", &serde_json::from_str(include_str!("../conformance/inputs/mapping.json")).unwrap());
    // Read the schema - Purpose: Check a refusal too
    let schema: serde_json::Value = serde_json::from_str(include_str!("../schemas/mapping_file.schema.json")).unwrap();
    // Require refusal of a misspelled field - Purpose: Same rule as the program
    assert!(!jsonschema::validator_for(&schema).unwrap().is_valid(&serde_json::json!({"schema_version": "1", "mapping": {}})));
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: A file that would run a command when loaded runs nothing
fn hostile_file_is_never_executed() {
    // Run the check on it - Purpose: It names only the standard library, so coverage passes
    let (code, _) = run_case(&["check", "--model", "inputs/runs_a_command.pkl", "--lock", "inputs/requirements_pinned.txt"]);
    // Require the pass - Purpose: Safety is not what this tool judges
    assert_eq!(code, 0);
    // Require no trace of the command - Purpose: Nothing ran
    assert!(!std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/conformance/created_by_the_model")).exists());
}
