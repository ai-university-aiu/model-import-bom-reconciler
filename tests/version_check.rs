// Bring in the hand-made file builders - Purpose: Build a ZIP container with more than one estimator member
mod common;
// Import the ZIP builder - Purpose: Several members in one file
use common::stored_zip;
// Import the process runner - Purpose: The check runs through the real program
use std::process::Command;

// Define a function called check with model bytes, a pin file name, its text and extra words - Purpose: Run one check on temporary files
fn check(label: &str, model: &[u8], lock_name: &str, lock: &str, extra: &[&str]) -> (i32, String) {
    // Make a folder for this test - Purpose: Tests run side by side
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(label);
    // Create it - Purpose: It may already exist
    std::fs::create_dir_all(&folder).unwrap();
    // Write the model - Purpose: First input
    std::fs::write(folder.join("model.pkl"), model).unwrap();
    // Write the pins - Purpose: Second input
    std::fs::write(folder.join(lock_name), lock).unwrap();
    // Run the program - Purpose: Relative names keep the output stable
    let output = Command::new(env!("CARGO_BIN_EXE_model_import_bom_reconciler")).args(["check", "--model", "model.pkl", "--lock", lock_name]).args(extra).current_dir(&folder).output().unwrap();
    // Return the code and text - Purpose: Both are asserted
    (output.status.code().unwrap(), String::from_utf8(output.stdout).unwrap())
}

// Define a function called versions with a report - Purpose: Short expected values
fn versions(report: &str) -> Vec<String> {
    // Parse the report - Purpose: It is JSON
    let document: serde_json::Value = serde_json::from_str(report).unwrap();
    // Format each version check - Purpose: Recorded, result and reason
    document["version_checks"].as_array().expect("version_checks").iter().map(|c| format!("{} {} {} {}", c["recorded_version"].as_str().unwrap_or("-"), c["result"].as_str().unwrap(), c["not_checked_reason"].as_str().unwrap_or("-"), c["file"].as_str().unwrap())).collect()
}

// Define a function called old_pickle with a version - Purpose: A protocol zero state that records one version
fn old_pickle(version: &str) -> Vec<u8> {
    // Write the import, the state dictionary and the build - Purpose: The oldest form sets one entry at a time
    format!("csklearn.svm\nSVC\n)R(dV_sklearn_version\nV{version}\nsb.").into_bytes()
}

// Name the two version fixture - Purpose: Three estimators, two distinct versions
const TWO: &[u8] = include_bytes!("../conformance/inputs/sklearn_two_versions.pkl");

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Every recorded version is compared and a difference fails
fn every_recorded_version_is_checked() {
    // Run with one exact pin - Purpose: One version matches and one differs
    let (code, out) = check("two", TWO, "requirements.txt", "scikit-learn==1.7.2\n", &[]);
    // Require the finding - Purpose: Exit code one
    assert_eq!(code, 1, "{out}");
    // Require both results, each once - Purpose: Repeats add nothing
    assert_eq!(versions(&out), ["1.6.1 version_differs - model.pkl", "1.7.2 matches - model.pkl"]);
    // Require both versions in the finding - Purpose: The person sees what to change
    assert!(out.contains("\"status\": \"version_differs\"") && out.contains("\"pinned_versions\""), "{out}");
    // Check the text form - Purpose: Both versions and the file are named
    assert!(check("two_text", TWO, "requirements.txt", "scikit-learn===1.7.2\n", &["--output_format", "text"]).1.contains("version_differs: scikit-learn recorded 1.6.1, pinned 1.7.2, in model.pkl"));
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Equal versions pass in every pin form and spelling
fn matching_versions_pass() {
    // Write a lock entry - Purpose: Poetry and uv share it
    let lock = "version = 1\n[[package]]\nname = \"scikit_learn\"\nversion = \"1.5.0\"\n";
    // Loop block: for each pin form, require a pass - Purpose: A trailing zero changes nothing
    for (name, text) in [("requirements.txt", "scikit-learn==1.5\n"), ("poetry.lock", lock), ("uv.lock", lock)] {
        // Run it - Purpose: Protocol zero records the version too
        let (code, out) = check(name, &old_pickle("1.5.0"), name, text, &[]);
        // Require the match - Purpose: No finding
        assert_eq!((code, versions(&out)), (0, vec!["1.5.0 matches - model.pkl".to_string()]), "{name} {out}");
    }
    // Check a lock with two versions - Purpose: Either may be installed
    assert_eq!(check("either", &old_pickle("1.6.1"), "requirements.txt", "scikit-learn==1.6.1 ; python_version < '3.10'\nscikit-learn==1.7.2 ; python_version >= '3.10'\n", &[]).0, 0);
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: What cannot be compared is said, and does not fail by itself
fn not_checked_is_reported() {
    // Check a file with no recorded version - Purpose: It passes and says so
    let (code, out) = check("unrecorded", b"csklearn.svm\nSVC\n.", "requirements.txt", "scikit-learn==1.7.2\n", &[]);
    // Require the note - Purpose: Never a silent pass
    assert_eq!((code, versions(&out)), (0, vec!["- not_checked no_recorded_version model.pkl".to_string()]), "{out}");
    // Check a range - Purpose: Coverage fails as before, the version is only not checked
    let (code, out) = check("range", &old_pickle("1.6.1"), "requirements.txt", "scikit-learn>=1.0\n", &[]);
    // Require the note - Purpose: No version finding
    assert_eq!((code, versions(&out)), (1, vec!["1.6.1 not_checked no_exact_pin model.pkl".to_string()]), "{out}");
    // Require the old status - Purpose: The failure is about coverage
    assert!(out.contains("\"status\": \"uncovered\""), "{out}");
    // Check a version that cannot be read - Purpose: An escaped text is not guessed
    assert_eq!(versions(&check("escaped", &old_pickle("1\\u002e6"), "requirements.txt", "scikit-learn==1.7.2\n", &[]).1), ["- not_checked unreadable_version model.pkl"]);
    // Check another library - Purpose: Nothing is claimed about it
    assert!(versions(&check("other", b"cnumpy\nndarray\n.", "requirements.txt", "numpy==2.3.5\n", &[]).1).is_empty());
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: A second member with no recorded version is not merged away by the first member's own entry
fn a_second_member_with_no_recorded_version_is_still_reported() {
    // Build a container where one member records a version and the other records none - Purpose: Neither member's finding may hide the other's
    let zip = stored_zip(&[("a.pkl", &old_pickle("1.7.2")), ("b.pkl", b"csklearn.svm\nSVC\n.")]);
    // Run the check - Purpose: Both members must appear
    let (code, out) = check("two_members", &zip, "requirements.txt", "scikit-learn==1.7.2\n", &[]);
    // Require both findings, one per member - Purpose: A matching member never excuses silence about another
    assert_eq!((code, versions(&out)), (0, vec!["1.7.2 matches - model.pkl".to_string(), "- not_checked no_recorded_version model.pkl".to_string()]), "{out}");
    // Require the member names apart from the shared file name - Purpose: Each finding still names its own member
    let document: serde_json::Value = serde_json::from_str(&out).unwrap();
    let members: Vec<&str> = document["version_checks"].as_array().unwrap().iter().map(|c| c["member"].as_str().unwrap()).collect();
    assert_eq!(members, ["a.pkl", "b.pkl"], "{out}");
}

// Define a test called two_estimators_sharing_one_member_are_both_reported - Purpose: A sibling in the SAME member must not hide behind the one that did record a version
#[test]
fn two_estimators_sharing_one_member_are_both_reported() {
    // Build a plain file holding two concatenated pickles, the same member name for both - Purpose: One records a version, the other never does
    let model = [old_pickle("1.7.2"), b"csklearn.linear_model\nLogisticRegression\n.".to_vec()].concat();
    // Run the check - Purpose: Both estimators must appear even though they share one member
    let (code, out) = check("shared_member", &model, "requirements.txt", "scikit-learn==1.7.2\n", &[]);
    // Require both findings - Purpose: The matching estimator never excuses silence about its sibling
    assert_eq!((code, versions(&out)), (0, vec!["1.7.2 matches - model.pkl".to_string(), "- not_checked no_recorded_version model.pkl".to_string()]), "{out}");
}

// Define a test called two_estimators_sharing_one_member_with_the_same_version_are_not_doubled - Purpose: Agreement between siblings must not be mistaken for one of them missing
#[test]
fn two_estimators_sharing_one_member_with_the_same_version_are_not_doubled() {
    // Build a plain file holding two concatenated pickles that both record the same version - Purpose: Neither is missing anything
    let model = [old_pickle("1.7.2"), b"csklearn.linear_model\nLogisticRegression\n)R(dV_sklearn_version\nV1.7.2\nsb.".to_vec()].concat();
    // Run the check - Purpose: One matching entry only, no spurious placeholder
    let (code, out) = check("shared_member_agree", &model, "requirements.txt", "scikit-learn==1.7.2\n", &[]);
    // Require exactly one entry - Purpose: Two estimators that agree are not two findings
    assert_eq!((code, versions(&out)), (0, vec!["1.7.2 matches - model.pkl".to_string()]), "{out}");
}
