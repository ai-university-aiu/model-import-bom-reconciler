// Import the error helpers - Purpose: A damaged container is unreadable
use crate::error_model::{error_model_unreadable, Outcome};

// Define the record called ZipMember - Purpose: One member that was read
pub struct ZipMember {
    // The member name - Purpose: Shown in reports
    pub name: String,
    // The content - Purpose: The pickle bytes
    pub bytes: Vec<u8>,
}

// Define a function called zip_container_broken - Purpose: One message for every structural fault
fn zip_container_broken() -> crate::error_model::ToolError {
    // Return the error - Purpose: Exit code three
    error_model_unreadable("the ZIP container is damaged or uses a form this tool does not read")
}

// Define a function called zip_container_number with bytes, a position and a width - Purpose: Read a little endian number with bounds checking
fn zip_container_number(bytes: &[u8], at: usize, width: usize) -> Outcome<u64> {
    // Take the slice - Purpose: Out of range means damage
    let slice = at.checked_add(width).and_then(|end| bytes.get(at..end)).ok_or_else(zip_container_broken)?;
    // Combine the bytes - Purpose: Lowest byte first
    Ok(slice.iter().rev().fold(0u64, |total, byte| (total << 8) | u64::from(*byte)))
}

// Define a function called zip_container_index with a position value - Purpose: Convert a stored offset safely
fn zip_container_index(value: u64) -> Outcome<usize> {
    // Convert - Purpose: Huge offsets are damage
    usize::try_from(value).map_err(|_| zip_container_broken())
}

// Define a function called zip_container_adjacent with the directory fields and the end record position - Purpose: No entry may sit between the stated directory and the end record
fn zip_container_adjacent(fields: (u64, u64, u64), end: u64) -> Outcome<(u64, u64, u64)> {
    // Require the directory to touch the end record - Purpose: An understated size would hide members
    if fields.1.checked_add(fields.2) != Some(end) { return Err(zip_container_broken()); }
    // Return the fields - Purpose: They are consistent
    Ok(fields)
}

// Define a function called zip_container_directory with the file - Purpose: Find the entry count, size and start of the central directory
fn zip_container_directory(bytes: &[u8]) -> Outcome<(u64, u64, u64)> {
    // Find the end record from the back - Purpose: A comment of up to 65535 bytes may follow it
    let end = (bytes.len().saturating_sub(65557)..=bytes.len().saturating_sub(22)).rev().find(|at| bytes.get(*at..*at + 4) == Some(b"PK\x05\x06")).ok_or_else(zip_container_broken)?;
    // Require the comment to reach the end exactly - Purpose: No unexplained trailing bytes
    if end as u64 + 22 + zip_container_number(bytes, end + 20, 2)? != bytes.len() as u64 { return Err(zip_container_broken()); }
    // Read the classic fields - Purpose: Count, size and start
    let classic = (zip_container_number(bytes, end + 10, 2)?, zip_container_number(bytes, end + 12, 4)?, zip_container_number(bytes, end + 16, 4)?);
    // Check for a large form locator - Purpose: PyTorch writes the ZIP64 records
    if end < 20 || bytes.get(end - 20..end - 16) != Some(b"PK\x06\x07") { return zip_container_adjacent(classic, end as u64); }
    // Find the large end record - Purpose: The locator holds its position
    let large = zip_container_index(zip_container_number(bytes, end - 12, 8)?)?;
    // Require its signature - Purpose: Otherwise the file is damaged
    if bytes.get(large..large.saturating_add(4)) != Some(b"PK\x06\x06") { return Err(zip_container_broken()); }
    // Return the large fields - Purpose: They replace the classic ones
    zip_container_adjacent((zip_container_number(bytes, large + 32, 8)?, zip_container_number(bytes, large + 40, 8)?, zip_container_number(bytes, large + 48, 8)?), large as u64)
}

// Define a function called zip_container_members with the file and a total limit - Purpose: Read every pickle member, including repeated names, and count the others
pub fn zip_container_members(bytes: &[u8], limit: usize) -> Outcome<(Vec<ZipMember>, usize)> {
    // Find the directory - Purpose: It lists the members
    let (count, size, start) = zip_container_directory(bytes)?;
    // Prepare the position and results - Purpose: Walk the entries in order
    let (mut at, mut members, mut others, mut total) = (zip_container_index(start)?, Vec::new(), 0usize, 0usize);
    // Remember where the directory must end - Purpose: Hidden extra entries are refused
    let finish = at.checked_add(zip_container_index(size)?).ok_or_else(zip_container_broken)?;
    // Loop block: for each entry, read it if it is a pickle - Purpose: Nothing is skipped by name collision
    for _ in 0..count {
        // Require the entry signature - Purpose: Detect damage
        if bytes.get(at..at.saturating_add(4)) != Some(b"PK\x01\x02") { return Err(zip_container_broken()); }
        // Read flags and method - Purpose: Encryption and compression
        let (flags, method) = (zip_container_number(bytes, at + 8, 2)?, zip_container_number(bytes, at + 10, 2)?);
        // Read the sizes and offset - Purpose: May be placeholders for the large form
        let mut fields = [zip_container_number(bytes, at + 24, 4)?, zip_container_number(bytes, at + 20, 4)?, zip_container_number(bytes, at + 42, 4)?];
        // Read the three lengths - Purpose: Name, extra and comment
        let (name_length, extra_length, comment_length) = (zip_container_number(bytes, at + 28, 2)? as usize, zip_container_number(bytes, at + 30, 2)? as usize, zip_container_number(bytes, at + 32, 2)? as usize);
        // Take the name - Purpose: Decide whether to read the member
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name_length).ok_or_else(zip_container_broken)?).into_owned();
        // Walk the extra fields - Purpose: Field one holds the large values
        let (mut extra, extra_end) = (at + 46 + name_length, at + 46 + name_length + extra_length);
        // Loop block: for each extra field, apply the large values - Purpose: Replace placeholders in order
        while extra + 4 <= extra_end {
            // Read the identifier and length - Purpose: Header of the field
            let (identifier, length) = (zip_container_number(bytes, extra, 2)?, zip_container_number(bytes, extra + 2, 2)? as usize);
            // Handle the large size field - Purpose: Only placeholders are replaced
            if identifier == 1 {
                // Start after the header - Purpose: Values are packed
                let mut value_at = extra + 4;
                // Loop block: for each placeholder, read its large value - Purpose: Order is size, packed size, offset
                for field in fields.iter_mut().filter(|field| **field == 0xffff_ffff) { *field = zip_container_number(bytes, value_at, 8)?; value_at += 8; }
            }
            // Move to the next field - Purpose: Fields are back to back
            extra += 4 + length;
        }
        // Move to the next entry - Purpose: Skip name, extra and comment
        at = extra_end + comment_length;
        // Count other members without reading them - Purpose: The report says they were not examined
        if !(name.ends_with(".pkl") || name.ends_with(".pickle")) { others += 1; continue; }
        // Refuse encryption - Purpose: The content cannot be seen
        if flags & 1 != 0 { return Err(zip_container_broken()); }
        // Unpack the values - Purpose: Name them
        let [unpacked, packed, offset] = fields;
        // Enforce the total limit - Purpose: Stop decompression bombs
        total = usize::try_from(unpacked).ok().and_then(|n| total.checked_add(n)).filter(|n| *n <= limit).ok_or_else(|| error_model_unreadable("the ZIP members are larger than the size limit"))?;
        // Find the local header - Purpose: The data follows it
        let local = zip_container_index(offset)?;
        // Require its signature - Purpose: Detect damage
        if bytes.get(local..local.saturating_add(4)) != Some(b"PK\x03\x04") { return Err(zip_container_broken()); }
        // Find the data start - Purpose: After the local name and extra
        let data = local + 30 + zip_container_number(bytes, local + 26, 2)? as usize + zip_container_number(bytes, local + 28, 2)? as usize;
        // Take the packed bytes - Purpose: Bounds checked
        let raw = data.checked_add(zip_container_index(packed)?).and_then(|end| bytes.get(data..end)).ok_or_else(zip_container_broken)?;
        // Unpack by method - Purpose: Stored and deflate only
        let content = match method { 0 => raw.to_vec(), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, unpacked as usize).map_err(|_| zip_container_broken())?, _ => return Err(zip_container_broken()) };
        // Require the stated size - Purpose: A mismatch is damage
        if content.len() as u64 != unpacked { return Err(zip_container_broken()); }
        // Keep the member - Purpose: It will be parsed
        members.push(ZipMember { name, bytes: content });
    }
    // Require the directory to end where stated - Purpose: A short count would hide members
    if at != finish { return Err(zip_container_broken()); }
    // Return the members and the other count - Purpose: Done
    Ok((members, others))
}
