// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Bring in the builders - Purpose: A model to store
mod common;
// Import the signing pieces - Purpose: Azurite needs a signed request to make a container
use base64::{engine::general_purpose::STANDARD, Engine};
// Import the keyed hash - Purpose: Azure shared key signing
use hmac::{Hmac, KeyInit, Mac};
// Import the network and process pieces - Purpose: Talk to emulators and run the real program
use std::{io::{Read, Write}, net::TcpStream, process::Command};

// Name the public Azurite development account key - Purpose: Published by the emulator for local use only
const AZURITE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called http with a port, method, path, headers and body - Purpose: One small request to a local emulator
fn http(port: u16, method: &str, path: &str, headers: &str, body: &[u8]) -> u16 {
    // Connect to this computer only - Purpose: Never a real cloud
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the emulator does not answer");
    // Send the head - Purpose: The old protocol closes the connection after the answer
    write!(stream, "{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n{headers}\r\n", body.len()).unwrap();
    // Send the body - Purpose: Object content
    stream.write_all(body).unwrap();
    // Read the answer - Purpose: Only the status matters
    let mut answer = Vec::new();
    // Collect it - Purpose: Until the emulator closes
    let _ = stream.read_to_end(&mut answer);
    // Return the status code - Purpose: Second word of the first line
    String::from_utf8_lossy(&answer).split_whitespace().nth(1).and_then(|code| code.parse().ok()).unwrap_or(0)
}

// Define a function called azure with a method, container, blob and body - Purpose: A signed request to Azurite
fn azure(method: &str, container: &str, blob: &str, body: &[u8]) -> u16 {
    // Use a fixed far date - Purpose: Azurite does not check the clock
    let date = "Thu, 24 Dec 2026 00:00:00 GMT";
    // Name the blob kind header - Purpose: Required for uploads
    let kind = if blob.is_empty() { "" } else { "x-ms-blob-type:BlockBlob\n" };
    // Name the length for signing - Purpose: Empty when zero
    let length = if body.is_empty() { String::new() } else { body.len().to_string() };
    // Name the path and query - Purpose: Containers need a query
    let (path, query, signed_query) = if blob.is_empty() { (format!("/devstoreaccount1/{container}"), "?restype=container", "\nrestype:container") } else { (format!("/devstoreaccount1/{container}/{blob}"), "", "") };
    // Build the text to sign - Purpose: The shared key rule
    let text = format!("{method}\n\n\n{length}\n\n\n\n\n\n\n\n\n{kind}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1{path}{signed_query}");
    // Sign it - Purpose: Keyed hash with the development key
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&STANDARD.decode(AZURITE_KEY).unwrap()).unwrap();
    // Feed the text - Purpose: Then finish
    mac.update(text.as_bytes());
    // Build the headers - Purpose: Including the signature
    let headers = format!("x-ms-date: {date}\r\nx-ms-version: 2021-08-06\r\n{}Authorization: SharedKey devstoreaccount1:{}\r\n", kind.replace(':', ": ").replace('\n', "\r\n"), STANDARD.encode(mac.finalize().into_bytes()));
    // Send it - Purpose: Azurite port
    http(10000, method, &format!("{path}{query}"), &headers, body)
}

// Define a function called program with environment pairs and words - Purpose: Run the built program with emulator settings
fn program(environment: &[(&str, &str)], words: &[&str]) -> (i32, String) {
    // Run it - Purpose: The same file a user runs
    let output = Command::new(env!("CARGO_BIN_EXE_model_import_bom_reconciler")).args(words).envs(environment.iter().copied()).output().unwrap();
    // Return the code and both streams - Purpose: For checks and messages
    (output.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

// Define a function called enabled - Purpose: A plain cargo test never uses the network
fn enabled() -> bool {
    // Read the switch - Purpose: Only the value 1 turns them on
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|v| v == "1");
    // Say so when skipped - Purpose: A silent pass would mislead
    if !on { println!("SKIPPED: set EMULATOR_TESTS=1 to run against the local emulators"); }
    // Return the switch - Purpose: The test returns early
    on
}

// Define a function called name - Purpose: A bucket name no other tool or run uses
fn name() -> String { format!("model-import-bom-reconciler-{}", std::process::id()) }

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Amazon form against moto, reading and writing
fn amazon_emulator() {
    // Stop unless switched on - Purpose: Hermetic by default
    if !enabled() { return; }
    // Make the bucket and inputs - Purpose: moto accepts unsigned local requests
    let bucket = name();
    // Create the bucket - Purpose: It must exist
    assert_eq!(http(5001, "PUT", &format!("/{bucket}"), "", b""), 200);
    // Upload the model - Purpose: Unsigned put
    assert_eq!(http(5001, "PUT", &format!("/{bucket}/m.pkl"), "", &common::modern_pickle(&[("numpy", "a")])), 200);
    // Upload the pins - Purpose: Covering
    assert_eq!(http(5001, "PUT", &format!("/{bucket}/requirements.txt"), "", b"numpy==1.0\n"), 200);
    // Name the settings - Purpose: Dummy credentials only
    let environment = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")];
    // Run the check writing to the store - Purpose: Covered
    let (code, text) = program(&environment, &["check", "--model", &format!("s3://{bucket}/m.pkl"), "--lock", &format!("s3://{bucket}/requirements.txt"), "--output", &format!("s3://{bucket}/report.json")]);
    // Require success - Purpose: Show the message on failure
    assert_eq!(code, 0, "{text}");
    // Read the report back as a mapping of the wrong shape - Purpose: Proves the object exists and is read
    let (code, text) = program(&environment, &["check", "--model", &format!("s3://{bucket}/m.pkl"), "--lock", &format!("s3://{bucket}/requirements.txt"), "--mapping", &format!("s3://{bucket}/report.json")]);
    // Require the schema refusal - Purpose: Exit two, not unreadable
    assert_eq!(code, 2, "{text}");
    // Loop block: remove the objects and bucket - Purpose: Leave the emulator clean
    for path in ["/m.pkl", "/requirements.txt", "/report.json", ""] { http(5001, "DELETE", &format!("/{bucket}{path}"), "", b""); }
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Azure form against Azurite, reading and writing
fn azure_emulator() {
    // Stop unless switched on - Purpose: Hermetic by default
    if !enabled() { return; }
    // Make the container and inputs - Purpose: Signed requests
    let container = name();
    // Create the container - Purpose: It must exist
    assert_eq!(azure("PUT", &container, "", b""), 201);
    // Upload the model - Purpose: Signed put
    assert_eq!(azure("PUT", &container, "m.pkl", &common::modern_pickle(&[("numpy", "a")])), 201);
    // Upload the pins - Purpose: Not covering
    assert_eq!(azure("PUT", &container, "requirements.txt", b"scipy==1.0\n"), 201);
    // Name the settings - Purpose: The development account
    let environment = [("AZURE_STORAGE_USE_EMULATOR", "true")];
    // Run the check writing to the store - Purpose: Uncovered
    let (code, text) = program(&environment, &["check", "--model", &format!("abfss://{container}/m.pkl"), "--lock", &format!("abfss://{container}/requirements.txt"), "--output", &format!("abfss://{container}/report.json")]);
    // Require the finding - Purpose: Show the message on failure
    assert_eq!(code, 1, "{text}");
    // Read the written report as pins - Purpose: Proves it was stored
    let (code, text) = program(&environment, &["check", "--model", &format!("abfss://{container}/m.pkl"), "--bom", &format!("abfss://{container}/report.json")]);
    // Require the schema refusal - Purpose: It is JSON but not a bill
    assert_eq!(code, 2, "{text}");
    // Remove the container - Purpose: Leave the emulator clean
    azure("DELETE", &container, "", b"");
}

// Mark the test - Purpose: Run it with cargo
#[test]
// Define the test - Purpose: Google form against fake-gcs-server, reading only, because that emulator refuses the upload
fn google_emulator() {
    // Stop unless switched on - Purpose: Hermetic by default
    if !enabled() { return; }
    // Name the bucket - Purpose: Unique
    let bucket = name();
    // Create the bucket - Purpose: JSON interface
    assert_eq!(http(4443, "POST", "/storage/v1/b?project=test", "Content-Type: application/json\r\n", format!("{{\"name\":\"{bucket}\"}}").as_bytes()), 200);
    // Loop block: upload both inputs - Purpose: Through the emulator's own interface
    for (object, bytes) in [("m.pkl", common::modern_pickle(&[("numpy", "a")])), ("requirements.txt", b"numpy==1.0\n".to_vec())] { assert_eq!(http(4443, "POST", &format!("/upload/storage/v1/b/{bucket}/o?uploadType=media&name={object}"), "", &bytes), 200); }
    // Run the check - Purpose: Covered
    let (code, text) = program(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &["check", "--model", &format!("gs://{bucket}/m.pkl"), "--lock", &format!("gs://{bucket}/requirements.txt")]);
    // Require success - Purpose: Show the message on failure
    assert_eq!(code, 0, "{text}");
    // Loop block: remove the objects and bucket - Purpose: Leave the emulator clean
    for path in ["/o/m.pkl", "/o/requirements.txt", ""] { http(4443, "DELETE", &format!("/storage/v1/b/{bucket}{path}"), "", b""); }
}
