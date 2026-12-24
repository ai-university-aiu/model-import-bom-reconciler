// Declare the command line module - Purpose: Arguments and commands
pub mod command_line;
// Declare the cloud module only with its feature - Purpose: The default build has no cloud code
#[cfg(feature = "cloud_storage")]
// Declare the cloud adapter module - Purpose: The three cloud address forms
pub mod cloud_storage;
// Declare the error module - Purpose: Failure kinds and exit codes
pub mod error_model;
// Declare the location module - Purpose: Parse addresses
pub mod location;
// Declare the table module - Purpose: Module names to distributions
pub mod mapping_table;
// Declare the reader module - Purpose: Choose the container form
pub mod model_reader;
// Declare the machine module - Purpose: Read opcodes without running them
pub mod pickle_machine;
// Declare the pin module - Purpose: Lock files and bills of materials
pub mod pin_sources;
// Declare the join module - Purpose: References against pins
pub mod reconciliation;
// Declare the writer module - Purpose: JSON and text reports
pub mod report_writer;
// Declare the storage module - Purpose: The adapter seam and local files
pub mod storage;
// Declare the strict JSON module - Purpose: Refuse repeated keys
pub mod strict_json_checking;
// Declare the ZIP module - Purpose: Open containers
pub mod zip_container;
// Declare the Amazon file only with the cloud feature - Purpose: Vendor code stays in one file
#[cfg(feature = "cloud_storage")]
// Declare the Amazon module - Purpose: Open its stores
pub mod platform_amazon_web_services;
// Declare the Google Cloud file only with the cloud feature - Purpose: Vendor code stays in one file
#[cfg(feature = "cloud_storage")]
// Declare the Google Cloud module - Purpose: Open its stores
pub mod platform_google_cloud;
// Declare the Azure file only with the cloud feature - Purpose: Vendor code stays in one file
#[cfg(feature = "cloud_storage")]
// Declare the Azure module - Purpose: Open its stores
pub mod platform_microsoft_azure;
