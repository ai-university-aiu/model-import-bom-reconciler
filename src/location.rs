// Import the error helper - Purpose: Bad addresses are unreadable locations
use crate::error_model::{error_model_unreadable, Outcome};

// Allow comparison and printing - Purpose: Tests and adapters compare platforms
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called LocationPlatform - Purpose: Where an address points
pub enum LocationPlatform {
    // A plain file path - Purpose: The open source baseline
    Local,
    // A gs address - Purpose: Google Cloud Platform
    GoogleCloud,
    // An s3 address - Purpose: Amazon Web Services
    AmazonWebServices,
    // An abfss address - Purpose: Microsoft Azure
    MicrosoftAzure,
}

// Allow printing and comparison - Purpose: Tests compare parsed values
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the record called ParsedLocation - Purpose: The parts of one address
pub struct ParsedLocation {
    // The platform - Purpose: Chooses the adapter
    pub platform: LocationPlatform,
    // The bucket or container - Purpose: Empty for local paths
    pub container: String,
    // The Azure account - Purpose: Empty unless the address names one
    pub account: String,
    // The object path or file path - Purpose: What to read or write
    pub path: String,
}

// Define a function called location_parse with an address - Purpose: Split an address into its parts
pub fn location_parse(address: &str) -> Outcome<ParsedLocation> {
    // Choose the platform by scheme - Purpose: Anything else is a local path
    let (platform, rest) = if let Some(rest) = address.strip_prefix("gs://") { (LocationPlatform::GoogleCloud, rest) } else if let Some(rest) = address.strip_prefix("s3://") { (LocationPlatform::AmazonWebServices, rest) } else if let Some(rest) = address.strip_prefix("abfss://") { (LocationPlatform::MicrosoftAzure, rest) } else { return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: address.to_string() }) };
    // Split the authority from the path - Purpose: The first slash separates them
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split an Azure account from the container - Purpose: The form is container at account host
    let (container, account) = match authority.split_once('@') { Some((container, host)) if platform == LocationPlatform::MicrosoftAzure => (container, host.split('.').next().unwrap_or("")), _ => (authority, "") };
    // Refuse missing or dotted parts - Purpose: Never guess what was meant
    if container.is_empty() || path.is_empty() || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        // Return the refusal - Purpose: Name the problem without echoing the address
        return Err(error_model_unreadable("a cloud address needs a container and a plain object path"));
    }
    // Return the parts - Purpose: Hand them to the adapter
    Ok(ParsedLocation { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() })
}
