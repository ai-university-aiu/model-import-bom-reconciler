// Import the error helper - Purpose: Setup faults are location errors
use crate::error_model::{error_model_unreadable, Outcome};
// Import the store trait and builder - Purpose: The only place the Google client is named
use object_store::{gcp::GoogleCloudStorageBuilder, ObjectStore, StaticCredentialProvider};
// Import the credential type - Purpose: A placeholder for local emulators
use object_store::gcp::GcpCredential;
// Import shared pointers - Purpose: Return a shared store
use std::sync::Arc;

// Define a function called platform_google_cloud_open_store with a bucket - Purpose: Open with the standard credential search or a local emulator
pub fn platform_google_cloud_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Standard settings
    let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(bucket);
    // Read the emulator variable - Purpose: The same name other Google libraries honor, for local tests only
    let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Point at the emulator when set - Purpose: No real credential is searched for or sent
    if !host.trim().is_empty() {
        // Add the scheme when missing - Purpose: A bare host and port is allowed
        let base = if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) };
        // Make a placeholder credential - Purpose: The client's upload path asks for one; this is not a secret
        let placeholder = Arc::new(StaticCredentialProvider::new(GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
        // Apply the emulator settings - Purpose: Unsigned requests to the named host
        builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder);
    }
    // Build the store - Purpose: The error text is not copied because it could name a credential file
    let store = builder.build().map_err(|_| error_model_unreadable("the Google Cloud store could not be set up; check the standard credentials"))?;
    // Return the store - Purpose: Done
    Ok(Arc::new(store))
}
