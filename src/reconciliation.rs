// Import the table - Purpose: Module names to distributions
use crate::mapping_table::MappingTable;
// Import the scan - Purpose: The references
use crate::model_reader::ModelScan;
// Import the pins - Purpose: The declared versions
use crate::pin_sources::PinList;
// Import serialization - Purpose: The report is JSON
use serde::Serialize;
// Import ordered collections - Purpose: Stable output
use std::collections::{BTreeMap, BTreeSet};

// Allow JSON output and printing - Purpose: Part of the report
#[derive(Debug, Serialize)]
// Define the record called Covered - Purpose: A reference with its pin
pub struct Covered {
    // The module - Purpose: What is imported
    pub module: String,
    // The name - Purpose: What is imported from it
    pub name: String,
    // The distribution that covers it - Purpose: What installs it
    pub distribution: String,
    // The pinned versions - Purpose: A lock may hold more than one
    pub versions: Vec<String>,
    // The environment markers - Purpose: Pins may be conditional
    pub markers: Vec<String>,
}

// Allow JSON output and printing - Purpose: Part of the report
#[derive(Debug, Serialize)]
// Define the record called Uncovered - Purpose: A reference without a pin
pub struct Uncovered {
    // The module, empty when unresolved - Purpose: What is imported
    pub module: String,
    // The name - Purpose: What is imported from it
    pub name: String,
    // Why it is not covered - Purpose: Tells the user what to do
    pub reason: String,
    // The distributions that would cover it - Purpose: A hint
    pub candidates: Vec<String>,
    // The opcode - Purpose: How it was imported
    pub opcode: &'static str,
    // The container member - Purpose: Where it is
    pub member: String,
    // The byte position - Purpose: Where it is
    pub offset: u64,
}

// Allow JSON output and printing - Purpose: Part of the report
#[derive(Debug, Serialize)]
// Define the record called VersionCheck - Purpose: One recorded scikit-learn version against the pins
pub struct VersionCheck {
    // The distribution - Purpose: Only scikit-learn is checked
    pub distribution: &'static str,
    // The container member - Purpose: Empty for a plain file
    pub member: String,
    // The version the file records, absent when none can be read - Purpose: What saved the estimator
    pub recorded_version: Option<String>,
    // The exact pinned versions - Purpose: What would be installed
    pub pinned_versions: Vec<String>,
    // matches, version_differs or not_checked - Purpose: The verdict
    pub result: &'static str,
    // Why nothing was compared - Purpose: Absent when a comparison was made
    pub not_checked_reason: Option<&'static str>,
}

// Allow JSON output and printing - Purpose: The counts
#[derive(Debug, Default, Serialize)]
// Define the record called Summary - Purpose: Counts of distinct references
pub struct Summary {
    // All distinct references - Purpose: Total
    pub references: usize,
    // Covered by a pin - Purpose: Count
    pub covered: usize,
    // From the standard library - Purpose: Count
    pub standard_library: usize,
    // The user's own modules - Purpose: Count
    pub first_party: usize,
    // Not covered - Purpose: Count
    pub uncovered: usize,
}

// Allow printing - Purpose: Tests print it
#[derive(Debug)]
// Define the record called Report - Purpose: The outcome of one check
pub struct Report {
    // The counts - Purpose: At a glance
    pub summary: Summary,
    // Covered references - Purpose: Sorted
    pub covered: Vec<Covered>,
    // Uncovered references - Purpose: Sorted
    pub uncovered_references: Vec<Uncovered>,
    // Recorded scikit-learn versions - Purpose: Sorted by member and version
    pub version_checks: Vec<VersionCheck>,
}

// Implement the report - Purpose: One rule for the verdict
impl Report {
    // Define a function called report_status - Purpose: The status word, also the source of the exit code
    pub fn report_status(&self) -> &'static str {
        // Name coverage first, then versions - Purpose: A missing pin is the larger fault
        if !self.uncovered_references.is_empty() { "uncovered" } else if self.version_checks.iter().any(|c| c.result == "version_differs") { "version_differs" } else { "covered" }
    }
}

// Define a function called reconciliation_is_dynamic with a module and a name - Purpose: Recognize calls that can import what the file does not name
fn reconciliation_is_dynamic(module: &str, name: &str) -> bool {
    // Take the first part of a dotted name - Purpose: Attribute paths start with it
    let head = name.split('.').next().unwrap_or("");
    // Choose by module - Purpose: A fixed visible list
    match module {
        // Built in functions that run code - Purpose: Both Python spellings
        "builtins" | "__builtin__" => ["__import__", "eval", "exec", "compile"].contains(&head),
        // The import system - Purpose: Any function in it
        "importlib" | "runpy" => true,
        // Locators by dotted text - Purpose: They import by name
        "pydoc" => head == "locate",
        // Name resolution - Purpose: Imports by text
        "pkgutil" => head == "resolve_name",
        // Inner pickles - Purpose: Their imports are not visible
        "pickle" | "_pickle" | "cPickle" => ["load", "loads", "Unpickler"].contains(&head),
        // Submodules of the import system - Purpose: Same rule
        _ => module.starts_with("importlib."),
    }
}

// Define a function called reconciliation_comparable with a version and a flag - Purpose: One spelling for versions that name the same release
fn reconciliation_comparable(version: &str, keep_local: bool) -> String {
    // Lower the case and drop a leading letter v - Purpose: Both spellings are allowed
    let text = version.to_ascii_lowercase();
    // Take the text without the letter - Purpose: It carries no meaning
    let text = text.strip_prefix('v').unwrap_or(&text);
    // Drop the local label when asked - Purpose: A pin without one accepts any
    let text = if keep_local { text } else { text.split('+').next().unwrap_or("") };
    // Find where the release numbers end - Purpose: Suffixes such as rc1 stay as written
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    // Split off the numbers and remove a dot that belongs to the suffix - Purpose: As in 1.8.dev0
    let (mut release, suffix) = (text[..end].trim_end_matches('.'), text[end..].trim_start_matches('.'));
    // Loop block: while the release ends in zero, shorten it - Purpose: 1.7 and 1.7.0 are one release
    while let Some(shorter) = release.strip_suffix(".0") { release = shorter; }
    // Join the parts - Purpose: Ready to compare
    format!("{release}|{suffix}")
}

// Define a function called reconciliation_versions with a scan and pins - Purpose: Compare each recorded scikit-learn version with the exact pins
fn reconciliation_versions(scan: &ModelScan, pins: &PinList) -> Vec<VersionCheck> {
    // Gather the exact scikit-learn pins - Purpose: Ranges and wildcards have no version here
    let pinned: BTreeSet<&str> = pins.pins.iter().filter(|p| p.distribution == "scikit-learn").filter_map(|p| p.version.as_deref()).collect();
    // Start with what the file records, each one truly read even when unreadable - Purpose: Tell these apart from a member with no entry at all
    let mut recorded: Vec<(String, Option<String>, bool)> = scan.recorded_versions.iter().cloned().map(|(member, version)| (member, version, true)).collect();
    // Count every sklearn reference, by member - Purpose: Two estimators sharing one member each need their own answer, not just the member as a whole
    let mut reference_counts: BTreeMap<&str, usize> = BTreeMap::new();
    // Loop block: for each sklearn reference, count it against its member - Purpose: A sibling estimator with nothing recorded must not hide behind one that did record something
    for reference in scan.references.iter().filter(|r| r.module == "sklearn" || r.module.starts_with("sklearn.")) { *reference_counts.entry(reference.member.as_str()).or_insert(0) += 1; }
    // Add one placeholder for every reference beyond what that member actually recorded - Purpose: Each missing estimator is reported, not merged away behind a sibling's own entry
    for (member, references) in reference_counts { let recorded_here = scan.version_event_counts.get(member).copied().unwrap_or(0); for _ in 0..references.saturating_sub(recorded_here) { recorded.push((member.to_string(), None, false)); } }
    // Judge each one - Purpose: One entry per member and version
    recorded.into_iter().map(|(member, version, was_recorded)| {
        // Choose the verdict - Purpose: Compare only when both sides have a version
        let (result, not_checked_reason) = match &version {
            // Nothing to read - Purpose: Say which way, for this member on its own
            None => ("not_checked", Some(if was_recorded { "unreadable_version" } else { "no_recorded_version" })),
            // No exact pin - Purpose: Coverage reports that separately
            Some(_) if pinned.is_empty() => ("not_checked", Some("no_exact_pin")),
            // The same release as one pin - Purpose: A lock may hold several
            Some(saved) if pinned.iter().any(|pin| reconciliation_comparable(pin, pin.contains('+')) == reconciliation_comparable(saved, pin.contains('+'))) => ("matches", None),
            // Otherwise - Purpose: The finding
            Some(_) => ("version_differs", None),
        };
        // Return the entry - Purpose: With every pinned version
        VersionCheck { distribution: "scikit-learn", member, recorded_version: version, pinned_versions: pinned.iter().map(|v| v.to_string()).collect(), result, not_checked_reason }
    }).collect()
}

// Define a function called reconciliation_check with a scan, pins and a table - Purpose: Join every distinct reference to the pins
pub fn reconciliation_check(scan: &ModelScan, pins: &PinList, table: &MappingTable) -> Report {
    // Index the pins by distribution - Purpose: One lookup per candidate
    let mut index: BTreeMap<&str, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
    // Loop block: for each pin, add its version and marker - Purpose: Several entries may name one distribution
    for pin in &pins.pins { let entry = index.entry(pin.distribution.as_str()).or_default(); if let Some(version) = &pin.version { entry.0.insert(version); if let Some(marker) = &pin.marker { entry.1.insert(marker); } } }
    // Keep the first of each distinct reference in sorted order - Purpose: Repeats add nothing
    let mut distinct = BTreeMap::new();
    // Loop block: for each reference, keep the first - Purpose: Unresolved ones stay separate by place
    for reference in &scan.references { let place = if reference.module.is_empty() { (reference.member.as_str(), reference.offset) } else { ("", 0) }; distinct.entry((reference.module.as_str(), reference.name.as_str(), place)).or_insert(reference); }
    // Prepare the results - Purpose: Filled below
    let (mut summary, mut covered, mut uncovered) = (Summary { references: distinct.len(), ..Summary::default() }, Vec::new(), Vec::new());
    // Loop block: for each distinct reference, decide its fate - Purpose: The rules in order
    for reference in distinct.into_values() {
        // Name the parts - Purpose: Shorter rules
        let (module, name) = (reference.module.as_str(), reference.name.as_str());
        // Define the record of a failure - Purpose: One shape for every reason
        let mut fail = |reason: &str, candidates: &[String]| uncovered.push(Uncovered { module: module.to_string(), name: name.to_string(), reason: reason.to_string(), candidates: candidates.to_vec(), opcode: reference.opcode, member: reference.member.clone(), offset: reference.offset });
        // Report unresolved imports - Purpose: Never ignore them
        if module.is_empty() { fail("unresolved_import", &[]); continue; }
        // Report dynamic imports - Purpose: They can import anything
        if reconciliation_is_dynamic(module, name) { fail("dynamic_import", &[]); continue; }
        // Skip the standard library - Purpose: No pin needed
        if table.mapping_table_is_standard(module) { summary.standard_library += 1; continue; }
        // Skip the user's own modules - Purpose: Only when named in the mapping file
        if table.mapping_table_is_first_party(module) { summary.first_party += 1; continue; }
        // Report the main script - Purpose: No package provides it
        if module == "__main__" { fail("main_module", &[]); continue; }
        // Find the candidates - Purpose: Unknown modules fail visibly
        let Some(candidates) = table.mapping_table_lookup(module) else { fail("unmapped_module", &[]); continue };
        // Find a candidate with an exact version - Purpose: That is coverage
        let pinned = candidates.iter().find_map(|c| index.get(c.as_str()).filter(|entry| !entry.0.is_empty()).map(|entry| (c, entry)));
        // Record the outcome - Purpose: Covered, listed without a version, or missing
        match pinned {
            // Covered - Purpose: Show the versions
            Some((distribution, (versions, markers))) => covered.push(Covered { module: module.to_string(), name: name.to_string(), distribution: distribution.clone(), versions: versions.iter().map(|v| v.to_string()).collect(), markers: markers.iter().map(|m| m.to_string()).collect() }),
            // Not covered - Purpose: Tell the two cases apart
            None => fail(if candidates.iter().any(|c| index.contains_key(c.as_str())) { "not_pinned" } else { "not_listed" }, candidates),
        }
    }
    // Finish the counts - Purpose: After sorting every reference
    (summary.covered, summary.uncovered) = (covered.len(), uncovered.len());
    // Return the report - Purpose: Done
    Report { summary, covered, uncovered_references: uncovered, version_checks: reconciliation_versions(scan, pins) }
}
