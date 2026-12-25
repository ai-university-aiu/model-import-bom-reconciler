// Import the error helper - Purpose: Refuse forms that are not read
use crate::error_model::{error_model_unreadable, Outcome};
// Import the machine - Purpose: Reads each pickle
use crate::pickle_machine::{pickle_machine_read, Findings};
// Import the ZIP reader - Purpose: Opens containers
use crate::zip_container::zip_container_members;
// Share the reference type - Purpose: Callers see it here
pub use crate::pickle_machine::ImportReference;

// Name the unpacked size limit - Purpose: Stop decompression bombs
const UNPACKED_LIMIT: usize = 1 << 30;

// Allow printing - Purpose: Tests print it
#[derive(Debug)]
// Define the record called ModelScan - Purpose: What one model file asks to import
pub struct ModelScan {
    // The imports - Purpose: File order
    pub references: Vec<ImportReference>,
    // The joblib bytes stepped over - Purpose: Reported honestly
    pub skipped_array_bytes: u64,
    // The container members parsed - Purpose: Empty for plain files
    pub members_read: Vec<String>,
    // The other members - Purpose: Counted, not examined
    pub members_not_examined: usize,
    // The scikit-learn versions by member, absent when unreadable - Purpose: Compared with the pins
    pub recorded_versions: Vec<(String, Option<String>)>,
    // How many separate estimators recorded a version, by member - Purpose: Tell two estimators that agree apart from one that recorded nothing at all, even inside the same member
    pub version_event_counts: std::collections::BTreeMap<String, usize>,
}

// Define a function called model_reader_compression with the bytes - Purpose: Recognize compressed forms to give a clear message
fn model_reader_compression(bytes: &[u8]) -> bool {
    // Check the known signatures - Purpose: gzip, bzip2, xz, lz4, zstandard and zlib
    [&b"\x1f\x8b"[..], b"BZh", b"\xfd7zXZ", b"\x04\x22\x4d\x18", b"\x28\xb5\x2f\xfd", b"x\x01", b"x\x5e", b"x\x9c", b"x\xda"].iter().any(|magic| bytes.starts_with(magic))
}

// Define a function called model_reader_read_imports with the file - Purpose: Choose the container form and collect every import
pub fn model_reader_read_imports(bytes: &[u8]) -> Outcome<ModelScan> {
    // Refuse an empty file - Purpose: Nothing to check is not a pass
    if bytes.is_empty() { return Err(error_model_unreadable("the model file is empty")); }
    // Refuse compressed files - Purpose: Not read in this version
    if model_reader_compression(bytes) { return Err(error_model_unreadable("compressed model files are not read by this version")); }
    // Prepare the results - Purpose: Shared by all pickles
    let (mut findings, mut members_read, mut others) = (Findings::default(), Vec::new(), 0);
    // Handle a ZIP container - Purpose: PyTorch files are ZIP files
    if bytes.starts_with(b"PK") {
        // Read the pickle members - Purpose: Including repeated names
        let (members, not_examined) = zip_container_members(bytes, UNPACKED_LIMIT)?;
        // Require at least one - Purpose: Otherwise nothing was checked
        if members.is_empty() { return Err(error_model_unreadable("the ZIP container has no .pkl or .pickle member")); }
        // Loop block: for each member, read its pickles - Purpose: All are checked
        for member in &members { pickle_machine_read(&member.bytes, &member.name, &mut findings)?; members_read.push(member.name.clone()); }
        // Keep the other count - Purpose: Reported
        others = not_examined;
    // Otherwise the file is not a container - Purpose: Read it directly
    } else {
        // Read a plain file - Purpose: One or more pickles
        pickle_machine_read(bytes, "", &mut findings)?;
    }
    // Return the scan - Purpose: Done
    Ok(ModelScan { references: findings.references, skipped_array_bytes: findings.skipped_array_bytes, members_read, members_not_examined: others, recorded_versions: findings.recorded_versions.into_iter().collect(), version_event_counts: findings.version_event_counts })
}
