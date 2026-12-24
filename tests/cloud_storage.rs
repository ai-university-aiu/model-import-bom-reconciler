// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Bring in the builders - Purpose: A model to store
mod common;
// Import the adapter - Purpose: The part under test
use model_import_bom_reconciler::cloud_storage::CloudStorage;
// Import the command line - Purpose: Run whole commands
use model_import_bom_reconciler::command_line::command_line_execute;
// Import the outcome type - Purpose: The factory signature
use model_import_bom_reconciler::error_model::Outcome;
// Import the location type - Purpose: The factory receives it
use model_import_bom_reconciler::location::ParsedLocation;
// Import the seam - Purpose: Call the adapter
use model_import_bom_reconciler::storage::StorageAdapter;
// Import the in memory store - Purpose: Stands in for every cloud
use object_store::{memory::InMemory, ObjectStore};
// Import shared pointers - Purpose: One store for the whole test run
use std::sync::{Arc, LazyLock};

// Hold one shared memory store - Purpose: A write is visible to the next read
static STORE: LazyLock<Arc<InMemory>> = LazyLock::new(Arc::default);

// Define a function called memory_factory with a location - Purpose: Give every address the same memory store
fn memory_factory(_location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Ok(STORE.clone()) }

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: All three address forms read and write through the adapter with the size limit
fn every_cloud_form_reads_writes_and_limits() {
    // Make the adapter - Purpose: With the fake factory
    let storage = CloudStorage { factory: memory_factory };
    // Loop block: for each form, write, read, limit and run a check - Purpose: Equal behavior
    for (index, base) in ["gs://bucket/", "s3://bucket/", "abfss://box@account.dfs.core.windows.net/"].iter().enumerate() {
        // Name the objects - Purpose: Distinct per form
        let (model, lock, report) = (format!("{base}{index}/m.pkl"), format!("{base}{index}/requirements.txt"), format!("{base}{index}/r.json"));
        // Store the inputs - Purpose: Through the adapter
        storage.storage_write(&model, &common::modern_pickle(&[("numpy", "a")])).unwrap();
        // Store the pins - Purpose: A missing pin
        storage.storage_write(&lock, b"").unwrap();
        // Run a check - Purpose: Uncovered gives one
        assert_eq!(command_line_execute(&["x", "check", "--model", &model, "--lock", &lock, "--output", &report], &storage, &mut Vec::new(), &mut Vec::new()), 1);
        // Read the report - Purpose: It was written
        assert!(String::from_utf8(storage.storage_read(&report, 1 << 20).unwrap()).unwrap().contains("not_listed"));
        // Check the limit - Purpose: Oversize is refused
        assert!(storage.storage_read(&model, 3).is_err());
        // Check a missing object - Purpose: Unreadable
        assert!(storage.storage_read(&format!("{base}absent"), 10).is_err());
    }
}
