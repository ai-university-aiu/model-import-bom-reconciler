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
    Report { summary, covered, uncovered_references: uncovered }
}
