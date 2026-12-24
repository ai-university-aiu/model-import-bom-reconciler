// Import the error helper - Purpose: Setup faults are location errors
use crate::error_model::{error_model_unreadable, Outcome};
// Import the store trait and builder - Purpose: The only place the Amazon client is named
use object_store::{aws::AmazonS3Builder, ObjectStore};
// Import shared pointers - Purpose: Return a shared store
use std::sync::Arc;

// Define a function called platform_amazon_web_services_open_store with a bucket - Purpose: Open with the standard credential search
pub fn platform_amazon_web_services_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build from the environment - Purpose: The error text is not copied because it could name a credential file
    let store = AmazonS3Builder::from_env().with_bucket_name(bucket).build().map_err(|_| error_model_unreadable("the Amazon store could not be set up; check the standard credentials and region"))?;
    // Return the store - Purpose: Done
    Ok(Arc::new(store))
}
