// Import the scan - Purpose: Listing output
use crate::model_reader::ModelScan;
// Import the report - Purpose: Check output
use crate::reconciliation::Report;
// Import the JSON builder - Purpose: Ordered documents
use serde_json::{json, Value};

// Define a function called report_writer_json with a document - Purpose: One stable spelling of JSON
fn report_writer_json(document: Value) -> String {
    // Write with indentation and a final newline - Purpose: Readable and byte stable
    format!("{document:#}\n")
}

// Define a function called report_writer_safe with a text - Purpose: File content must not control the terminal
fn report_writer_safe(text: &str) -> String {
    // Escape control and unusual characters - Purpose: Only visible characters are printed
    text.escape_default().to_string()
}

// Define a function called report_writer_check with a scan, report, format name, model address, warnings and text choice - Purpose: Write the check report
pub fn report_writer_check(scan: &ModelScan, report: &Report, source: &str, file: &str, warnings: &[String], as_text: bool) -> String {
    // Choose the status word - Purpose: Matches the exit code
    let status = report.report_status();
    // Write JSON unless text was asked for - Purpose: JSON is the contract
    if !as_text {
        // Name the model file in each version check - Purpose: A finding says where it is
        let versions: Vec<Value> = report.version_checks.iter().map(|c| json!({"distribution": c.distribution, "file": file, "member": c.member, "recorded_version": c.recorded_version, "pinned_versions": c.pinned_versions, "result": c.result, "not_checked_reason": c.not_checked_reason})).collect();
        // Return the document - Purpose: Keys are written in sorted order
        return report_writer_json(json!({"schema_version": "1", "tool": "model_import_bom_reconciler", "tool_version": env!("CARGO_PKG_VERSION"), "status": status, "pin_source_format": source, "checked_declared_file_only": true, "summary": report.summary, "covered": report.covered, "uncovered_references": report.uncovered_references, "version_checks": versions, "warnings": warnings, "skipped_array_bytes": scan.skipped_array_bytes, "members_read": scan.members_read, "members_not_examined": scan.members_not_examined}));
    }
    // Start the text with the status and counts - Purpose: The answer first
    let mut out = format!("status: {status}\nreferences: {}, covered: {}, standard library: {}, first party: {}, uncovered: {}\n", report.summary.references, report.summary.covered, report.summary.standard_library, report.summary.first_party, report.summary.uncovered);
    // Loop block: for each uncovered reference, write one line - Purpose: What to fix
    for item in &report.uncovered_references { out.push_str(&format!("uncovered: {} {} ({}) {}\n", report_writer_safe(&item.module), report_writer_safe(&item.name), item.reason, item.candidates.join(" or "))); }
    // Loop block: for each version check that did not match, write one line - Purpose: Differences and gaps are both shown
    for item in &report.version_checks {
        // Name the file and member - Purpose: Text from the file is escaped
        let place = if item.member.is_empty() { report_writer_safe(file) } else { format!("{} member {}", report_writer_safe(file), report_writer_safe(&item.member)) };
        // Spell the recorded version - Purpose: Text from the file is escaped
        let recorded = item.recorded_version.as_deref().map_or("none".to_string(), report_writer_safe);
        // Write a difference - Purpose: Both versions and the file
        if item.result == "version_differs" { out.push_str(&format!("version_differs: {} recorded {recorded}, pinned {}, in {place}\n", item.distribution, item.pinned_versions.join(" or "))); }
        // Write a gap - Purpose: Not checked is not a pass
        if let Some(reason) = item.not_checked_reason { out.push_str(&format!("version not checked: {} recorded {recorded} ({reason}), in {place}\n", item.distribution)); }
    }
    // Loop block: for each warning, write one line - Purpose: Nothing is hidden
    for warning in warnings { out.push_str(&format!("warning: {warning}\n")); }
    // State the limit of the check - Purpose: The installed environment was not examined
    out.push_str("checked the declared file only\n");
    // Return the text - Purpose: Done
    out
}

// Define a function called report_writer_listing with a scan and text choice - Purpose: Write the import list
pub fn report_writer_listing(scan: &ModelScan, as_text: bool) -> String {
    // Write text when asked - Purpose: One line per import
    if as_text { return scan.references.iter().map(|r| format!("{} {} {} {}\n", r.opcode, report_writer_safe(&r.module), report_writer_safe(&r.name), r.offset)).collect(); }
    // Build the entries - Purpose: File order
    let entries: Vec<Value> = scan.references.iter().map(|r| json!({"module": r.module, "name": r.name, "opcode": r.opcode, "member": r.member, "offset": r.offset})).collect();
    // Return the document - Purpose: Stable spelling
    report_writer_json(json!({"schema_version": "1", "tool": "model_import_bom_reconciler", "tool_version": env!("CARGO_PKG_VERSION"), "import_references": entries, "skipped_array_bytes": scan.skipped_array_bytes, "members_read": scan.members_read, "members_not_examined": scan.members_not_examined}))
}
