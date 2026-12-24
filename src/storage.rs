// Import the error helpers - Purpose: Map file failures to exit code three
use crate::error_model::{error_model_unreadable, Outcome};
// Import the location parser - Purpose: Recognize cloud addresses
use crate::location::{location_parse, LocationPlatform};
// Import the reading trait - Purpose: Read with a limit
use std::io::Read;

// Define the trait called StorageAdapter - Purpose: The seam between the core and any platform
pub trait StorageAdapter {
    // Declare reading with a size limit - Purpose: Huge inputs are refused, not loaded
    fn storage_read(&self, address: &str, limit: u64) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Reports may go to a location
    fn storage_write(&self, address: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the record called LocalStorage - Purpose: Plain files on the user's machine
pub struct LocalStorage;

// Define a function called storage_local_path with an address - Purpose: Refuse cloud addresses in a local only build
fn storage_local_path(address: &str) -> Outcome<String> {
    // Parse the address - Purpose: Find the platform
    let parsed = location_parse(address)?;
    // Refuse a cloud platform - Purpose: Say which feature is missing
    if parsed.platform != LocationPlatform::Local { return Err(error_model_unreadable("cloud addresses need a build with the feature cloud_storage")); }
    // Return the path - Purpose: A plain file path
    Ok(parsed.path)
}

// Implement the adapter for local files - Purpose: The open source baseline
impl StorageAdapter for LocalStorage {
    // Define reading - Purpose: Stop at the limit
    fn storage_read(&self, address: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Find the path - Purpose: Local only
        let path = storage_local_path(address)?;
        // Look at the file first - Purpose: Devices and folders are not inputs
        let metadata = std::fs::metadata(&path).map_err(|_| error_model_unreadable(&format!("cannot open the input {path:?}")))?;
        // Refuse anything that is not a regular file - Purpose: A device could never end
        if !metadata.is_file() { return Err(error_model_unreadable(&format!("the input {path:?} is not a regular file"))); }
        // Prepare the buffer - Purpose: Collect the content
        let mut bytes = Vec::new();
        // Read one byte past the limit - Purpose: Detect oversize without reading everything
        std::fs::File::open(&path).and_then(|file| file.take(limit.saturating_add(1)).read_to_end(&mut bytes)).map_err(|_| error_model_unreadable(&format!("cannot read the input {path:?}")))?;
        // Refuse oversize input - Purpose: Protect memory
        if bytes.len() as u64 > limit { return Err(error_model_unreadable(&format!("the input {path:?} is larger than the size limit of {limit} bytes"))); }
        // Return the content - Purpose: Hand it to the caller
        Ok(bytes)
    }

    // Define writing - Purpose: Write the whole report
    fn storage_write(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Find the path - Purpose: Local only
        let path = storage_local_path(address)?;
        // Write the file - Purpose: Failure is an unreachable location
        std::fs::write(&path, bytes).map_err(|_| error_model_unreadable(&format!("cannot write the output {path:?}")))
    }
}
