// Import the error helpers - Purpose: Every cloud failure is an unreadable location
use crate::error_model::{error_model_unreadable, Outcome, ToolError};
// Import the location parser - Purpose: Choose the platform
use crate::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the seam and the local adapter - Purpose: Local paths behave as in the default build
use crate::storage::{LocalStorage, StorageAdapter};
// Import the store pieces - Purpose: One open source interface for all three platforms
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Read in pieces so the limit can stop early
use futures::TryStreamExt;
// Import shared pointers - Purpose: Stores are shared values
use std::sync::Arc;

// Define the type called StoreFactory - Purpose: The seam where tests supply an in memory store
pub type StoreFactory = fn(&ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;

// Define a function called cloud_storage_open_store with a location - Purpose: Choose the platform file by the address
pub fn cloud_storage_open_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Choose by platform - Purpose: Only the platform files name vendor clients
    match location.platform {
        // Google Cloud - Purpose: gs addresses
        LocationPlatform::GoogleCloud => crate::platform_google_cloud::platform_google_cloud_open_store(&location.container),
        // Amazon Web Services - Purpose: s3 addresses
        LocationPlatform::AmazonWebServices => crate::platform_amazon_web_services::platform_amazon_web_services_open_store(&location.container),
        // Microsoft Azure - Purpose: abfss addresses
        LocationPlatform::MicrosoftAzure => crate::platform_microsoft_azure::platform_microsoft_azure_open_store(&location.container, &location.account),
        // Local paths never arrive here - Purpose: A fault would be internal
        LocationPlatform::Local => Err(error_model_unreadable("a local path has no cloud store")),
    }
}

// Define the record called CloudStorage - Purpose: Serves local paths and the three cloud forms
pub struct CloudStorage {
    // Where stores come from - Purpose: Real or fake
    pub factory: StoreFactory,
}

// Define a function called cloud_storage_failure with a store error - Purpose: Say what went wrong without copying text that could carry tokens
fn cloud_storage_failure(error: object_store::Error) -> ToolError {
    // Choose a plain reason - Purpose: Three reasons are enough
    let reason = match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", _ => "the store could not be reached or refused the request" };
    // Return the error - Purpose: Exit code three
    error_model_unreadable(reason)
}

// Define a function called cloud_storage_wait with a future - Purpose: Run one asynchronous call to its end
fn cloud_storage_wait<T>(work: impl std::future::Future<Output = Outcome<T>>) -> Outcome<T> {
    // Build a small runtime - Purpose: The store client is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_unreadable("cannot start the network runtime"))?;
    // Run the call - Purpose: Block until it ends
    runtime.block_on(work)
}

// Implement the helpers - Purpose: Keep the adapter methods short
impl CloudStorage {
    // Define a function called cloud_storage_default - Purpose: The real stores
    pub fn cloud_storage_default() -> Self {
        // Return the adapter - Purpose: Standard credential search per platform
        CloudStorage { factory: cloud_storage_open_store }
    }

    // Define a function called cloud_storage_target with a parsed location - Purpose: The store and object path
    fn cloud_storage_target(&self, location: &ParsedLocation) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
        // Parse the object path - Purpose: Refuse odd paths
        let path = ObjectPath::parse(&location.path).map_err(|_| error_model_unreadable("the object path is not usable"))?;
        // Return both - Purpose: Ready for a call
        Ok(((self.factory)(location)?, path))
    }
}

// Implement the adapter - Purpose: One door for every address
impl StorageAdapter for CloudStorage {
    // Define reading - Purpose: Stop at the limit
    fn storage_read(&self, address: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Parse the address - Purpose: Find the platform
        let location = location_parse(address)?;
        // Read local files the plain way - Purpose: Same behavior as the default build
        if location.platform == LocationPlatform::Local { return LocalStorage.storage_read(address, limit); }
        // Open the store - Purpose: Per container
        let (store, path) = self.cloud_storage_target(&location)?;
        // Read the object in pieces - Purpose: A huge object is refused early
        cloud_storage_wait(async move {
            // Start the download - Purpose: One request
            let mut stream = store.get(&path).await.map_err(cloud_storage_failure)?.into_stream();
            // Prepare the buffer - Purpose: Collect pieces
            let mut bytes: Vec<u8> = Vec::new();
            // Loop block: for each piece, add it within the limit - Purpose: Protect memory
            while let Some(piece) = stream.try_next().await.map_err(cloud_storage_failure)? {
                // Refuse oversize content - Purpose: Same rule as local files
                if (bytes.len() + piece.len()) as u64 > limit { return Err(error_model_unreadable("the object is larger than the size limit")); }
                // Append the piece - Purpose: In order
                bytes.extend_from_slice(&piece);
            }
            // Return the content - Purpose: Done
            Ok(bytes)
        })
    }

    // Define writing - Purpose: Put the whole report
    fn storage_write(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the address - Purpose: Find the platform
        let location = location_parse(address)?;
        // Write local files the plain way - Purpose: Same behavior as the default build
        if location.platform == LocationPlatform::Local { return LocalStorage.storage_write(address, bytes); }
        // Open the store - Purpose: Per container
        let (store, path) = self.cloud_storage_target(&location)?;
        // Copy the content - Purpose: The call owns it
        let payload = object_store::PutPayload::from(bytes.to_vec());
        // Upload - Purpose: One request
        cloud_storage_wait(async move { store.put(&path, payload).await.map(|_| ()).map_err(cloud_storage_failure) })
    }
}
