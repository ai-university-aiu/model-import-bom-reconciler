// Allow unused helpers - Purpose: Each test file uses only some of them
#![allow(dead_code)]

// Define a function called short_text with a word - Purpose: Encode a short text opcode followed by the memo opcode, as modern pickles do
pub fn short_text(word: &str) -> Vec<u8> {
    // Start with the opcode and length - Purpose: The short form holds up to 255 bytes
    let mut bytes = vec![0x8c, word.len() as u8];
    // Add the text - Purpose: The payload follows the length
    bytes.extend_from_slice(word.as_bytes());
    // Add the memo opcode - Purpose: Match what real writers emit
    bytes.push(0x94);
    // Return the bytes - Purpose: Hand back the encoded opcode
    bytes
}

// Define a function called modern_pickle with a list of module and name pairs - Purpose: Hand-make a protocol four pickle that imports each pair and keeps them in a list
pub fn modern_pickle(pairs: &[(&str, &str)]) -> Vec<u8> {
    // Start with the protocol, an empty list and a mark - Purpose: Open the list that receives the imports
    let mut bytes = vec![0x80, 4, b']', b'('];
    // Loop block: for each pair, write two texts and the import opcode - Purpose: One import per pair
    for (module, name) in pairs {
        // Write the module text - Purpose: First operand of the import
        bytes.extend(short_text(module));
        // Write the name text - Purpose: Second operand of the import
        bytes.extend(short_text(name));
        // Write the import opcode - Purpose: Import the pair from the stack
        bytes.push(0x93);
    }
    // Close the list and stop - Purpose: A well formed pickle leaves one value
    bytes.extend_from_slice(b"e.");
    // Return the bytes - Purpose: Hand back the pickle
    bytes
}

// Define a function called joblib_pickle with a data type code, an element count and the array bytes - Purpose: Hand-make the layout joblib uses, with raw array data between opcodes
pub fn joblib_pickle(code: &str, count: u8, data: &[u8]) -> Vec<u8> {
    // Start the stream - Purpose: Protocol four
    let mut bytes = vec![0x80, 4];
    // Import the wrapper class - Purpose: joblib stores arrays behind this class
    bytes.extend_from_slice(b"cjoblib.numpy_pickle\nNumpyArrayWrapper\n)\x81}(");
    // Add the shape entry - Purpose: One dimension holding the count
    bytes.extend(short_text("shape"));
    // Add the shape value - Purpose: A tuple of one integer
    bytes.extend_from_slice(&[b'K', count, 0x85]);
    // Add the data type entry - Purpose: The element size comes from it
    bytes.extend(short_text("dtype"));
    // Import the data type constructor - Purpose: numpy is named here
    bytes.extend_from_slice(b"cnumpy\ndtype\n");
    // Add the type code - Purpose: For example f8
    bytes.extend(short_text(code));
    // Call the constructor - Purpose: Same arguments numpy writes
    bytes.extend_from_slice(b"\x89\x88\x87R");
    // Add the alignment entry - Purpose: Turns on the padding byte
    bytes.extend(short_text("numpy_array_alignment_bytes"));
    // Set the alignment, close the dictionary and build - Purpose: After this opcode the raw data begins
    bytes.extend_from_slice(b"K\x10ub");
    // Write three padding bytes - Purpose: A length byte then filler
    bytes.extend_from_slice(&[3, 0xff, 0xff, 0xff]);
    // Write the raw array - Purpose: Not opcodes
    bytes.extend_from_slice(data);
    // Stop - Purpose: End the stream
    bytes.push(b'.');
    // Return the bytes - Purpose: Hand back the file
    bytes
}

// Define a function called stored_zip with named members - Purpose: Hand-make a ZIP file with uncompressed members
pub fn stored_zip(members: &[(&str, &[u8])]) -> Vec<u8> {
    // Prepare the file and the directory - Purpose: ZIP keeps its index at the end
    let (mut file, mut directory) = (Vec::new(), Vec::new());
    // Loop block: for each member, write its header, data and index entry - Purpose: Build both parts together
    for (name, data) in members {
        // Remember where this member starts - Purpose: The index points back here
        let offset = file.len() as u32;
        // Write the local header start - Purpose: Signature, version, flags, method, time, checksum
        file.extend_from_slice(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0");
        // Write both sizes - Purpose: Stored members have equal sizes
        file.extend_from_slice(&[(data.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes()].concat());
        // Write the name length and extra length - Purpose: No extra field
        file.extend_from_slice(&[(name.len() as u16).to_le_bytes(), [0, 0]].concat());
        // Write the name and data - Purpose: The member itself
        file.extend_from_slice(&[name.as_bytes(), data].concat());
        // Write the index entry start - Purpose: Signature, versions, flags, method, time, checksum
        directory.extend_from_slice(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0\0\0\0\0");
        // Write both sizes and the name length - Purpose: Same values as the local header
        directory.extend_from_slice(&[(data.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes()].concat());
        // Write the name length - Purpose: Followed by empty extra, comment, disk and attribute fields
        directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
        // Write the empty fields - Purpose: Twelve zero bytes
        directory.extend_from_slice(&[0; 12]);
        // Write the offset and name - Purpose: Finish the entry
        directory.extend_from_slice(&[&offset.to_le_bytes()[..], name.as_bytes()].concat());
    }
    // Remember where the index starts and its size - Purpose: The end record states both
    let (start, size, count) = (file.len() as u32, directory.len() as u32, members.len() as u16);
    // Append the index - Purpose: It follows the members
    file.extend(directory);
    // Write the end record signature and disk numbers - Purpose: Mark the end
    file.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    // Write counts, size, offset and comment length - Purpose: Complete the end record
    file.extend_from_slice(&[&count.to_le_bytes()[..], &count.to_le_bytes(), &size.to_le_bytes(), &start.to_le_bytes(), &[0, 0]].concat());
    // Return the file - Purpose: Hand back the ZIP
    file
}

// Define a function called large_form_zip with a plain stored ZIP - Purpose: Rewrite its end into the ZIP64 form that PyTorch writes
pub fn large_form_zip(plain: &[u8]) -> Vec<u8> {
    // Split off the end record - Purpose: It is the last twenty two bytes
    let (body, end) = plain.split_at(plain.len() - 22);
    // Read the count, size and start - Purpose: They move to the large record
    let (count, size, start) = (u64::from(end[10]), u64::from(u32::from_le_bytes(end[12..16].try_into().unwrap())), u64::from(u32::from_le_bytes(end[16..20].try_into().unwrap())));
    // Start with the entries - Purpose: Unchanged
    let mut file = body.to_vec();
    // Write the large end record head - Purpose: Signature, record size, versions and disks
    file.extend_from_slice(b"PK\x06\x06\x2c\0\0\0\0\0\0\0\x2d\0\x2d\0\0\0\0\0\0\0\0\0");
    // Write the large fields - Purpose: Both counts, size and start
    file.extend([count, count, size, start].iter().flat_map(|v| v.to_le_bytes()));
    // Write the locator - Purpose: It points at the large record
    file.extend_from_slice(&[&b"PK\x06\x07\0\0\0\0"[..], &(body.len() as u64).to_le_bytes(), &[1, 0, 0, 0]].concat());
    // Write a classic end record full of placeholders - Purpose: Forces the large form to be used
    file.extend_from_slice(b"PK\x05\x06\0\0\0\0\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\0\0");
    // Return the file - Purpose: Hand it back
    file
}
