// Import the error helper - Purpose: A malformed pin file is a schema error
use crate::error_model::{error_model_schema, Outcome};
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json_checking::strict_json_checking_parse;
// Import the JSON value - Purpose: Walk bills of materials
use serde_json::Value;

// Allow copying and comparison - Purpose: Commands pass it around
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called PinFormat - Purpose: The four pin file forms
pub enum PinFormat {
    // A pip requirements file - Purpose: The common form
    Requirements,
    // A Poetry lock file - Purpose: TOML packages
    Poetry,
    // A uv lock file - Purpose: TOML packages
    Uv,
    // A CycloneDX bill of materials - Purpose: JSON components
    CycloneDx,
}

// Allow printing - Purpose: Tests print it
#[derive(Debug)]
// Define the record called Pin - Purpose: One listed distribution
pub struct Pin {
    // The normalized name - Purpose: Matching ignores case and separators
    pub distribution: String,
    // The exact version, if any - Purpose: Absent means listed but not pinned
    pub version: Option<String>,
    // The environment marker, if any - Purpose: Shown so a person can judge it
    pub marker: Option<String>,
}

// Allow printing and empty creation - Purpose: Parsers fill it
#[derive(Debug, Default)]
// Define the record called PinList - Purpose: All pins and any warnings
pub struct PinList {
    // The pins - Purpose: In file order
    pub pins: Vec<Pin>,
    // The warnings - Purpose: Lines that could not count
    pub warnings: Vec<String>,
}

// Define a function called pin_sources_normalize with a name - Purpose: The Python packaging rule for comparing names
pub fn pin_sources_normalize(name: &str) -> String {
    // Split at separators and join with hyphens - Purpose: Runs of separators become one
    name.to_ascii_lowercase().split(['-', '_', '.']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

// Define a function called pin_sources_exact with a version - Purpose: Say whether a text names one version
fn pin_sources_exact(version: &str) -> bool {
    // Refuse empty text, ranges and wildcards - Purpose: Only one plain version counts
    !version.is_empty() && version.chars().all(|c| c.is_ascii_alphanumeric() || "._+!-".contains(c))
}

// Define a function called pin_sources_requirement with a line and results - Purpose: Read one requirement
fn pin_sources_requirement(line: &str, number: usize, list: &mut PinList) -> Outcome<()> {
    // Define the fault - Purpose: Name the line, not its content
    let fault = || error_model_schema(&format!("line {number} of the requirements file cannot be understood"));
    // Split off the marker - Purpose: A semicolon starts it
    let (body, marker) = match line.split_once(';') { Some((body, marker)) => (body.trim(), Some(marker.trim().to_string())), None => (line, None) };
    // Find the end of the name - Purpose: Names use letters, digits, dot, hyphen and underscore
    let end = body.find(|c: char| !(c.is_ascii_alphanumeric() || "._-".contains(c))).unwrap_or(body.len());
    // Require a name - Purpose: Starting with a letter or digit
    if !body.starts_with(|c: char| c.is_ascii_alphanumeric()) { return Err(fault()); }
    // Split the name from the rest - Purpose: Extras and versions follow
    let (name, mut rest) = (&body[..end], body[end..].trim_start());
    // Skip extras - Purpose: They do not change the distribution
    if let Some(after) = rest.strip_prefix('[') { rest = after.split_once(']').ok_or_else(fault)?.1.trim_start(); }
    // Remove optional parentheses - Purpose: An older spelling
    let rest = rest.strip_prefix('(').and_then(|r| r.trim_end().strip_suffix(')')).unwrap_or(rest).trim();
    // Prepare the version - Purpose: Absent unless exact
    let mut version = None;
    // Read version clauses unless this is a direct address - Purpose: An address is not a pinned version
    if !rest.is_empty() && !rest.starts_with('@') {
        // Loop block: for each clause, check its operator - Purpose: Find an exact one
        for clause in rest.split(',').map(str::trim) {
            // Find the operator - Purpose: Longest spellings first
            let operator = ["===", "==", "!=", "~=", ">=", "<=", ">", "<"].into_iter().find(|o| clause.starts_with(o)).ok_or_else(fault)?;
            // Take the version text - Purpose: After the operator
            let text = clause[operator.len()..].trim();
            // Require a version - Purpose: A bare operator is malformed
            if text.is_empty() || text.contains(char::is_whitespace) { return Err(fault()); }
            // Keep an exact version - Purpose: Wildcards do not count
            if operator.starts_with("==") && pin_sources_exact(text) { version = Some(text.to_string()); }
        }
    }
    // Record the pin - Purpose: Listed, with or without a version
    list.pins.push(Pin { distribution: pin_sources_normalize(name), version, marker });
    // Report success - Purpose: Continue
    Ok(())
}

// Define a function called pin_sources_requirements with the text - Purpose: Read a requirements file
fn pin_sources_requirements(text: &str) -> Outcome<PinList> {
    // Prepare results and the joined line - Purpose: A backslash continues a line
    let (mut list, mut joined, mut first) = (PinList::default(), String::new(), 1);
    // Loop block: for each line, join, clean and read it - Purpose: One requirement at a time
    for (index, raw) in text.lines().enumerate() {
        // Remember the first line of a joined run - Purpose: Messages point there
        if joined.is_empty() { first = index + 1; }
        // Continue a line - Purpose: Comment lines do not continue
        if let Some(head) = raw.strip_suffix('\\') && !raw.trim_start().starts_with('#') { joined.push_str(head); joined.push(' '); continue; }
        // Complete the line - Purpose: Take the joined text
        joined.push_str(raw);
        // Take it - Purpose: Start fresh next time
        let full = std::mem::take(&mut joined);
        // Remove comments - Purpose: A hash at the start or after a space
        let cut = full.char_indices().find(|(at, c)| *c == '#' && full[..*at].chars().last().is_none_or(char::is_whitespace)).map_or(full.len(), |(at, _)| at);
        // Remove hash options - Purpose: They follow the requirement
        let line = full[..cut].split(" --").next().unwrap_or("").trim();
        // Skip empty lines - Purpose: Nothing to read
        if line.is_empty() { continue; }
        // Warn about lines that pull in other files or addresses - Purpose: They do not count as pins
        let unread = ["-r", "-c", "-e", "--requirement", "--constraint", "--editable"].iter().any(|o| line.starts_with(o)) || line.starts_with(['.', '/']) || line.split_once("://").is_some_and(|(head, _)| !head.contains('@'));
        // Record the warning - Purpose: Say what was not followed
        if unread { list.warnings.push(format!("line {first} names another file, folder or address that was not read")); continue; }
        // Ignore other options - Purpose: Index settings pin nothing
        if line.starts_with('-') { continue; }
        // Read the requirement - Purpose: A malformed line stops the run
        pin_sources_requirement(line, first, &mut list)?;
    }
    // Return the list - Purpose: Done
    Ok(list)
}

// Define a function called pin_sources_lock with the text - Purpose: Read a Poetry or uv lock file
fn pin_sources_lock(text: &str) -> Outcome<PinList> {
    // Parse the TOML - Purpose: Repeated keys are refused by the parser
    let table: toml::Table = text.parse().map_err(|_| error_model_schema("the lock file is not valid TOML"))?;
    // Require lock file shape - Purpose: An unrelated TOML file must not look empty and fine
    if !table.contains_key("package") && !table.contains_key("metadata") && !table.contains_key("version") { return Err(error_model_schema("the file is not a lock file")); }
    // Take the packages - Purpose: A lock with no dependencies has none
    let packages = match table.get("package") { None => &[][..], Some(value) => value.as_array().ok_or_else(|| error_model_schema("package is not a list"))?.as_slice() };
    // Prepare the results - Purpose: One pin per package
    let mut list = PinList::default();
    // Loop block: for each package, record it - Purpose: Name is required
    for package in packages {
        // Read the name - Purpose: Required
        let name = package.get("name").and_then(toml::Value::as_str).ok_or_else(|| error_model_schema("a package has no name"))?;
        // Read the version - Purpose: The project itself may have none
        let version = package.get("version").and_then(toml::Value::as_str).filter(|v| pin_sources_exact(v)).map(str::to_string);
        // Record the pin - Purpose: Lock entries are exact
        list.pins.push(Pin { distribution: pin_sources_normalize(name), version, marker: None });
    }
    // Return the list - Purpose: Done
    Ok(list)
}

// Define a function called pin_sources_components with a list value and results - Purpose: Walk components at any depth
fn pin_sources_components(components: &Value, list: &mut PinList) -> Outcome<()> {
    // Require a list - Purpose: The format says so
    let items = components.as_array().ok_or_else(|| error_model_schema("components is not a list"))?;
    // Loop block: for each component, record it and its children - Purpose: Nesting is allowed
    for item in items {
        // Require an object with a name - Purpose: The format says so
        let name = item.get("name").and_then(Value::as_str).ok_or_else(|| error_model_schema("a component has no name"))?;
        // Read the package address - Purpose: It names the ecosystem
        let address = item.get("purl").and_then(Value::as_str);
        // Read the Python package name and version from it - Purpose: Other ecosystems give nothing
        let python = address.and_then(|a| a.strip_prefix("pkg:pypi/")).map(|a| a.split(['?', '#']).next().unwrap_or(""));
        // Split name and version - Purpose: An at sign separates them
        let (address_name, address_version) = match python { Some(p) => p.split_once('@').map_or((Some(p), None), |(n, v)| (Some(n), Some(v))), None => (None, None) };
        // Count only Python or unaddressed components - Purpose: An npm package covers nothing here
        if address.is_none() || python.is_some() {
            // Choose the version - Purpose: The version field wins over the address
            let version = item.get("version").and_then(Value::as_str).or(address_version).filter(|v| pin_sources_exact(v)).map(str::to_string);
            // Record the pin - Purpose: Name from the address when present
            list.pins.push(Pin { distribution: pin_sources_normalize(address_name.unwrap_or(name)), version, marker: None });
        }
        // Walk any children - Purpose: Nested components count
        if let Some(children) = item.get("components") { pin_sources_components(children, list)?; }
    }
    // Report success - Purpose: Done
    Ok(())
}

// Define a function called pin_sources_parse with bytes and a format - Purpose: Read any of the four forms
pub fn pin_sources_parse(bytes: &[u8], format: PinFormat) -> Outcome<PinList> {
    // Handle bills of materials - Purpose: JSON
    if format == PinFormat::CycloneDx {
        // Parse strictly - Purpose: Repeated keys are refused
        let document = strict_json_checking_parse(bytes).map_err(|e| error_model_schema(&format!("the bill of materials is not acceptable JSON: {e}")))?;
        // Require the format mark - Purpose: Other JSON must not look empty and fine
        if document.get("bomFormat").and_then(Value::as_str) != Some("CycloneDX") { return Err(error_model_schema("the bill of materials is not CycloneDX JSON")); }
        // Prepare the results - Purpose: Filled by the walk
        let mut list = PinList::default();
        // Walk the components - Purpose: A bill may list none
        if let Some(components) = document.get("components") { pin_sources_components(components, &mut list)?; }
        // Return the list - Purpose: Done
        return Ok(list);
    }
    // Decode the text - Purpose: The other forms are text
    let text = std::str::from_utf8(bytes).map_err(|_| error_model_schema("the pin file is not UTF-8 text"))?;
    // Remove a byte order mark - Purpose: Some editors add one
    let text = text.trim_start_matches('\u{feff}');
    // Read by format - Purpose: Two lock forms share a reader
    if format == PinFormat::Requirements { pin_sources_requirements(text) } else { pin_sources_lock(text) }
}
