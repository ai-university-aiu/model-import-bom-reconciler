// Import the error helper - Purpose: Setup faults are location errors
use crate::error_model::{error_model_unreadable, Outcome};
// Import the store trait and builder - Purpose: The only place the Azure client is named
use object_store::{azure::MicrosoftAzureBuilder, ObjectStore};
// Import shared pointers - Purpose: Return a shared store
use std::sync::Arc;

// Define a function called platform_microsoft_azure_open_store with a container and an account - Purpose: Open with the standard credential search
pub fn platform_microsoft_azure_open_store(container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Standard settings
    let mut builder = MicrosoftAzureBuilder::from_env().with_container_name(container);
    // Use the account in the address when present - Purpose: Otherwise the standard variable supplies it
    if !account.is_empty() { builder = builder.with_account(account); }
    // Build the store - Purpose: The error text is not copied because it could name a credential file
    let store = builder.build().map_err(|_| error_model_unreadable("the Azure store could not be set up; name the account and check the credentials"))?;
    // Return the store - Purpose: Done
    Ok(Arc::new(store))
}
