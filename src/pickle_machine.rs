// Import the error helpers - Purpose: Every fault stops with exit code three
use crate::error_model::{error_model_unreadable, Outcome};
// Import shared pointers - Purpose: Copying a saved value costs almost nothing
use std::rc::Rc;

// Name the item limit - Purpose: A hostile file cannot fill memory
const ITEM_LIMIT: usize = 4_000_000;
// Name the reference limit - Purpose: Reports stay bounded
const REFERENCE_LIMIT: usize = 200_000;
// Name the text limit - Purpose: Real module names are short
const TEXT_LIMIT: usize = 1024;
// Name the nesting limit - Purpose: Deep structures cannot overflow the call stack
const DEPTH_LIMIT: u8 = 8;
// Name the dictionary limit - Purpose: Only the small joblib state is needed
const ENTRY_LIMIT: usize = 16;

// Allow copying and printing - Purpose: The stack and memory copy values
#[derive(Debug, Clone)]
// Define the list called Item - Purpose: Only what is needed to know imports is remembered
enum Item {
    // The mark that opens a group - Purpose: Grouping opcodes pop back to it
    Mark,
    // A short text - Purpose: Module and name operands
    Text(Rc<str>),
    // A whole number - Purpose: Array shapes
    Integer(u64),
    // The empty value - Purpose: Alignment may be empty
    Nothing,
    // A small tuple and its depth - Purpose: Arguments and shapes
    Tuple(Rc<[Item]>, u8),
    // A small dictionary and its depth - Purpose: The joblib wrapper state
    Entries(Rc<Vec<(Rc<str>, Item)>>, u8),
    // An imported name - Purpose: Callables and classes
    Global(Rc<str>, Rc<str>),
    // A call or instance of an imported name with its first text argument - Purpose: Recognize wrappers and data types
    Made(Rc<str>, Rc<str>, Option<Rc<str>>),
    // Anything else - Purpose: Its content does not matter
    Other,
}

// Allow printing and copying - Purpose: Tests and reports use it
#[derive(Debug, Clone)]
// Define the record called ImportReference - Purpose: One import the file asks for
pub struct ImportReference {
    // The module, empty when unresolved - Purpose: What must be installed
    pub module: String,
    // The name inside the module - Purpose: What is imported
    pub name: String,
    // The opcode that asked - Purpose: Explains the finding
    pub opcode: &'static str,
    // The container member - Purpose: Empty for a plain file
    pub member: String,
    // The byte position of the opcode - Purpose: Lets a person look
    pub offset: u64,
}

// Define the record called Findings - Purpose: What all streams of one file produced
#[derive(Debug, Default)]
// Define the structure body - Purpose: References and skipped bytes
pub struct Findings {
    // The imports in order - Purpose: Deterministic output
    pub references: Vec<ImportReference>,
    // The joblib array bytes stepped over - Purpose: Reported honestly
    pub skipped_array_bytes: u64,
}

// Define a function called pickle_machine_broken with a position - Purpose: One message shape for every fault
fn pickle_machine_broken(at: usize, what: &str) -> crate::error_model::ToolError {
    // Return the error - Purpose: Name the place without echoing file content
    error_model_unreadable(&format!("the model cannot be parsed as a pickle: {what} at byte {at}"))
}

// Define the record called Machine - Purpose: The state of reading one file
struct Machine<'a> {
    // The file - Purpose: Read only
    bytes: &'a [u8],
    // The read position - Purpose: Moves forward only
    at: usize,
    // The stack - Purpose: Pickle is a stack language
    stack: Vec<Item>,
    // The saved values - Purpose: Fetched again by number
    memory: std::collections::HashMap<u64, Item>,
    // The container member name - Purpose: Recorded with each reference
    member: &'a str,
    // The results - Purpose: Shared across streams
    findings: &'a mut Findings,
}

// Implement the machine - Purpose: One method per kind of work
impl<'a> Machine<'a> {
    // Define a function called pickle_machine_take with a length - Purpose: Read bytes with bounds checking
    fn pickle_machine_take(&mut self, length: u64) -> Outcome<&'a [u8]> {
        // Find the end - Purpose: A false length must not overflow
        let end = usize::try_from(length).ok().and_then(|n| self.at.checked_add(n)).filter(|end| *end <= self.bytes.len()).ok_or_else(|| pickle_machine_broken(self.at, "the file ends too soon"))?;
        // Take the slice - Purpose: No copy is made
        let slice = &self.bytes[self.at..end];
        // Advance - Purpose: Past what was read
        self.at = end;
        // Return the slice - Purpose: Hand it to the caller
        Ok(slice)
    }

    // Define a function called pickle_machine_number with a width - Purpose: Read a little endian number
    fn pickle_machine_number(&mut self, width: u64) -> Outcome<u64> {
        // Combine the bytes - Purpose: Lowest byte first
        Ok(self.pickle_machine_take(width)?.iter().rev().fold(0, |total, byte| (total << 8) | u64::from(*byte)))
    }

    // Define a function called pickle_machine_line - Purpose: Read the bytes up to a newline
    fn pickle_machine_line(&mut self) -> Outcome<&'a [u8]> {
        // Find the newline - Purpose: Old opcodes end their operand with one
        let length = self.bytes[self.at..].iter().position(|byte| *byte == b'\n').ok_or_else(|| pickle_machine_broken(self.at, "a line has no end"))?;
        // Take the line and its newline - Purpose: Move past both
        let line = self.pickle_machine_take(length as u64 + 1)?;
        // Return the line without the newline - Purpose: Text is decoded only where it matters
        Ok(&line[..length])
    }

    // Define a function called pickle_machine_words - Purpose: Read a line that must be readable text
    fn pickle_machine_words(&mut self) -> Outcome<&'a str> {
        // Decode the line - Purpose: A name or number is never guessed
        std::str::from_utf8(self.pickle_machine_line()?).map_err(|_| pickle_machine_broken(self.at, "a line is not valid text"))
    }

    // Define a function called pickle_machine_push with a value - Purpose: Push with the size limit
    fn pickle_machine_push(&mut self, item: Item) -> Outcome<()> {
        // Refuse a runaway stack - Purpose: Protect memory
        if self.stack.len() >= ITEM_LIMIT { return Err(pickle_machine_broken(self.at, "too many items")); }
        // Push - Purpose: Onto the top
        self.stack.push(item);
        // Report success - Purpose: Continue
        Ok(())
    }

    // Define a function called pickle_machine_pop - Purpose: Pop one real value
    fn pickle_machine_pop(&mut self) -> Outcome<Item> {
        // Pop and refuse a mark or an empty stack - Purpose: Either means a damaged file
        match self.stack.pop() { Some(Item::Mark) | None => Err(pickle_machine_broken(self.at, "a value is missing")), Some(item) => Ok(item) }
    }

    // Define a function called pickle_machine_group - Purpose: Pop everything back to the last mark
    fn pickle_machine_group(&mut self) -> Outcome<Vec<Item>> {
        // Find the mark - Purpose: The group starts above it
        let mark = self.stack.iter().rposition(|item| matches!(item, Item::Mark)).ok_or_else(|| pickle_machine_broken(self.at, "a mark is missing"))?;
        // Split the group off - Purpose: Keep the rest
        let group = self.stack.split_off(mark + 1);
        // Drop the mark - Purpose: It is used up
        self.stack.pop();
        // Return the group - Purpose: In stack order
        Ok(group)
    }

    // Define a function called pickle_machine_top - Purpose: Look at the top value
    fn pickle_machine_top(&self) -> Outcome<Item> {
        // Copy the top and refuse a mark or nothing - Purpose: Memory opcodes need a value
        match self.stack.last() { Some(Item::Mark) | None => Err(pickle_machine_broken(self.at, "a value is missing")), Some(item) => Ok(item.clone()) }
    }

    // Define a function called pickle_machine_save with a number - Purpose: Store the top value
    fn pickle_machine_save(&mut self, key: u64) -> Outcome<()> {
        // Take a copy - Purpose: The stack keeps its value
        let item = self.pickle_machine_top()?;
        // Refuse runaway memory - Purpose: Protect memory
        if self.memory.len() >= ITEM_LIMIT { return Err(pickle_machine_broken(self.at, "too many saved values")); }
        // Store it - Purpose: Later opcodes fetch it
        self.memory.insert(key, item);
        // Report success - Purpose: Continue
        Ok(())
    }

    // Define a function called pickle_machine_fetch with a number - Purpose: Push a saved value
    fn pickle_machine_fetch(&mut self, key: u64) -> Outcome<()> {
        // Find it - Purpose: An unknown number is a damaged file
        let item = self.memory.get(&key).cloned().ok_or_else(|| pickle_machine_broken(self.at, "a saved value is missing"))?;
        // Push it - Purpose: Onto the stack
        self.pickle_machine_push(item)
    }

    // Define a function called pickle_machine_record with a module, name, opcode and position - Purpose: Keep one import
    fn pickle_machine_record(&mut self, module: &str, name: &str, opcode: &'static str, offset: usize) -> Outcome<()> {
        // Refuse a runaway list - Purpose: Protect memory
        if self.findings.references.len() >= REFERENCE_LIMIT { return Err(pickle_machine_broken(offset, "too many imports")); }
        // Append the reference - Purpose: File order
        self.findings.references.push(ImportReference { module: module.to_string(), name: name.to_string(), opcode, member: self.member.to_string(), offset: offset as u64 });
        // Report success - Purpose: Continue
        Ok(())
    }

    // Define a function called pickle_machine_text with raw bytes - Purpose: Keep short plain text only
    fn pickle_machine_text(&mut self, raw: &[u8]) -> Outcome<()> {
        // Keep short valid text, otherwise a placeholder - Purpose: A placeholder operand is reported as unresolved
        let item = match std::str::from_utf8(raw) { Ok(text) if raw.len() <= TEXT_LIMIT => Item::Text(Rc::from(text)), _ => Item::Other };
        // Push it - Purpose: Onto the stack
        self.pickle_machine_push(item)
    }

    // Define a function called pickle_machine_tuple with items - Purpose: Build a bounded tuple
    fn pickle_machine_tuple(&mut self, items: Vec<Item>) -> Outcome<()> {
        // Measure the depth - Purpose: One more than the deepest member
        let depth = items.iter().map(pickle_machine_depth).max().unwrap_or(0) + 1;
        // Replace big or deep tuples - Purpose: Protect memory and the call stack
        let item = if depth > DEPTH_LIMIT || items.len() > ENTRY_LIMIT { Item::Other } else { Item::Tuple(items.into(), depth) };
        // Push it - Purpose: Onto the stack
        self.pickle_machine_push(item)
    }

    // Define a function called pickle_machine_set with pairs - Purpose: Add entries to the dictionary on top
    fn pickle_machine_set(&mut self, pairs: Vec<Item>) -> Outcome<()> {
        // Require pairs - Purpose: A lone key is damage
        if !pairs.len().is_multiple_of(2) { return Err(pickle_machine_broken(self.at, "a dictionary entry is incomplete")); }
        // Take the target - Purpose: It is rewritten
        let target = self.pickle_machine_pop()?;
        // Change dictionaries only - Purpose: Other targets stay opaque
        let Item::Entries(mut entries, mut depth) = target else { return self.pickle_machine_push(target) };
        // Loop block: for each pair, keep text keys - Purpose: Only named entries matter
        for pair in pairs.chunks(2) {
            // Keep the pair when the key is text and there is room - Purpose: Bounded and shallow
            if let Item::Text(key) = &pair[0] && entries.len() < ENTRY_LIMIT && pickle_machine_depth(&pair[1]) < DEPTH_LIMIT {
                // Track the depth - Purpose: Bound nesting
                depth = depth.max(pickle_machine_depth(&pair[1]) + 1);
                // Add the entry - Purpose: Copying happens only if shared
                Rc::make_mut(&mut entries).push((key.clone(), pair[1].clone()));
            }
        }
        // Push the dictionary back - Purpose: It stays on top
        self.pickle_machine_push(Item::Entries(entries, depth))
    }

    // Define a function called pickle_machine_import with a position - Purpose: Read the two lines of an old import opcode
    fn pickle_machine_import(&mut self, opcode: &'static str, offset: usize) -> Outcome<(Rc<str>, Rc<str>)> {
        // Read the module and name - Purpose: Two lines
        let (module, name) = (self.pickle_machine_words()?, self.pickle_machine_words()?);
        // Refuse huge names - Purpose: No real name is that long
        if module.len() > TEXT_LIMIT || name.len() > TEXT_LIMIT { return Err(pickle_machine_broken(offset, "a name is too long")); }
        // Record it - Purpose: This is an import
        self.pickle_machine_record(module, name, opcode, offset)?;
        // Return the pair - Purpose: The stack needs it
        Ok((Rc::from(module), Rc::from(name)))
    }

    // Define a function called pickle_machine_build with nesting allowance - Purpose: Apply state and step over joblib array data
    fn pickle_machine_build(&mut self, nesting: u8) -> Outcome<()> {
        // Take the state - Purpose: BUILD consumes it
        let state = self.pickle_machine_pop()?;
        // Look at the object - Purpose: It stays on the stack
        let target = self.pickle_machine_top()?;
        // Continue only for the joblib wrapper - Purpose: Only it puts raw data in the stream
        match &target { Item::Made(module, name, _) if &**module == "joblib.numpy_pickle" && &**name == "NumpyArrayWrapper" => {} _ => return Ok(()) }
        // Require a dictionary - Purpose: The wrapper state is one
        let Item::Entries(entries, _) = state else { return Err(pickle_machine_broken(self.at, "an array wrapper has no readable state")) };
        // Define the lookup - Purpose: Later entries win, as in Python
        let field = |key: &str| entries.iter().rev().find(|(name, _)| &**name == key).map(|(_, value)| value.clone());
        // Read the data type code - Purpose: It gives the element size
        let Some(Item::Made(_, type_name, Some(code))) = field("dtype") else { return Err(pickle_machine_broken(self.at, "an array wrapper has no readable data type")) };
        // Require a real data type constructor - Purpose: Anything else is unknown
        if &*type_name != "dtype" { return Err(pickle_machine_broken(self.at, "an array wrapper has an unknown data type")); }
        // Handle object arrays - Purpose: joblib writes them as a nested pickle
        if code.starts_with('O') {
            // Refuse deep nesting - Purpose: Protect the call stack
            if nesting == 0 { return Err(pickle_machine_broken(self.at, "arrays are nested too deeply")); }
            // Read the nested pickle - Purpose: Its imports count too
            return pickle_machine_stream(self.bytes, &mut self.at, self.member, self.findings, nesting - 1);
        }
        // Find the element size - Purpose: Unknown types are refused
        let size = pickle_machine_element_size(&code).ok_or_else(|| pickle_machine_broken(self.at, "an array has an unsupported data type"))?;
        // Require a shape - Purpose: It gives the element count
        let Some(Item::Tuple(shape, _)) = field("shape") else { return Err(pickle_machine_broken(self.at, "an array wrapper has no readable shape")) };
        // Multiply the shape - Purpose: Overflow is damage
        let length = shape.iter().try_fold(size, |total, part| match part { Item::Integer(n) => total.checked_mul(*n), _ => None }).ok_or_else(|| pickle_machine_broken(self.at, "an array shape is not usable"))?;
        // Remember the start - Purpose: Count what is skipped
        let start = self.at;
        // Step over alignment padding when present - Purpose: One length byte then filler
        if matches!(field("numpy_array_alignment_bytes"), Some(Item::Integer(_))) { let padding = self.pickle_machine_number(1)?; self.pickle_machine_take(padding)?; }
        // Step over the data - Purpose: These bytes are not opcodes
        self.pickle_machine_take(length)?;
        // Count the skipped bytes - Purpose: Shown in the report
        self.findings.skipped_array_bytes += (self.at - start) as u64;
        // Report success - Purpose: Opcodes resume
        Ok(())
    }

    // Define a function called pickle_machine_step with an opcode, its position and nesting allowance - Purpose: Apply the effect of one opcode
    fn pickle_machine_step(&mut self, opcode: u8, offset: usize, nesting: u8) -> Outcome<()> {
        // Choose by opcode - Purpose: All opcodes of protocols zero to five
        match opcode {
            // Protocol header - Purpose: One version byte
            0x80 => { if self.pickle_machine_number(1)? > 5 { return Err(pickle_machine_broken(offset, "the protocol is newer than five")); } }
            // Frame header - Purpose: A length that changes nothing here
            0x95 => { self.pickle_machine_take(8)?; }
            // Mark - Purpose: Opens a group
            b'(' => self.pickle_machine_push(Item::Mark)?,
            // Pop one item, which may be a mark - Purpose: Discard it
            b'0' => { self.stack.pop().ok_or_else(|| pickle_machine_broken(offset, "nothing to discard"))?; }
            // Pop a group - Purpose: Discard it
            b'1' => { self.pickle_machine_group()?; }
            // Duplicate - Purpose: Copy the top
            b'2' => { let item = self.pickle_machine_top()?; self.pickle_machine_push(item)?; }
            // Fraction or persistent identifier as a line - Purpose: Content does not matter
            b'F' | b'P' => { self.pickle_machine_line()?; self.pickle_machine_push(Item::Other)?; }
            // Whole numbers as lines - Purpose: Shapes may use them
            b'I' | b'L' => { let line = self.pickle_machine_words()?; let value = line.trim_end_matches('L').parse().map(Item::Integer).unwrap_or(Item::Other); self.pickle_machine_push(value)?; }
            // Small binary numbers - Purpose: Shapes use them
            b'K' | b'M' => { let value = self.pickle_machine_number(if opcode == b'K' { 1 } else { 2 })?; self.pickle_machine_push(Item::Integer(value))?; }
            // Four byte signed number - Purpose: Negative values are not sizes
            b'J' => { let value = self.pickle_machine_number(4)?; self.pickle_machine_push(if value < 0x8000_0000 { Item::Integer(value) } else { Item::Other })?; }
            // Long numbers - Purpose: Large shapes use them
            0x8a | 0x8b => { let width = self.pickle_machine_number(if opcode == 0x8a { 1 } else { 4 })?; let raw = self.pickle_machine_take(width)?; let small = raw.len() <= 8 && raw.last().is_none_or(|b| *b < 0x80); self.pickle_machine_push(if small { Item::Integer(raw.iter().rev().fold(0, |t, b| (t << 8) | u64::from(*b))) } else { Item::Other })?; }
            // Empty value - Purpose: Push it
            b'N' => self.pickle_machine_push(Item::Nothing)?,
            // Truth values - Purpose: Content does not matter
            0x88 | 0x89 => self.pickle_machine_push(Item::Other)?,
            // Binary fraction - Purpose: Eight bytes
            b'G' => { self.pickle_machine_take(8)?; self.pickle_machine_push(Item::Other)?; }
            // Quoted text line - Purpose: Escaped text is not guessed
            b'S' => {
                // Read the line - Purpose: The operand includes its quotes
                let line = self.pickle_machine_line()?;
                // Check the quotes - Purpose: Both ends must match
                let quoted = line.len() >= 2 && (line[0] == b'\'' || line[0] == b'"') && line[line.len() - 1] == line[0];
                // Refuse an unquoted text - Purpose: The file is damaged
                if !quoted { return Err(pickle_machine_broken(offset, "a text is not quoted")); }
                // Keep plain text only - Purpose: A backslash means an escape that is not decoded here
                if line.contains(&b'\\') { self.pickle_machine_push(Item::Other)?; } else { self.pickle_machine_text(&line[1..line.len() - 1])?; }
            }
            // Unicode line - Purpose: Escaped text is not guessed
            b'V' => { let line = self.pickle_machine_line()?; if line.contains(&b'\\') { self.pickle_machine_push(Item::Other)?; } else { self.pickle_machine_text(line)?; } }
            // Short texts - Purpose: One length byte
            b'U' | 0x8c => { let n = self.pickle_machine_number(1)?; let raw = self.pickle_machine_take(n)?; self.pickle_machine_text(raw)?; }
            // Texts with four byte lengths - Purpose: Longer texts
            b'T' | b'X' => { let n = self.pickle_machine_number(4)?; let raw = self.pickle_machine_take(n)?; self.pickle_machine_text(raw)?; }
            // Text with an eight byte length - Purpose: Very long texts
            0x8d => { let n = self.pickle_machine_number(8)?; let raw = self.pickle_machine_take(n)?; self.pickle_machine_text(raw)?; }
            // Byte strings - Purpose: Content does not matter
            b'C' | b'B' | 0x8e | 0x96 => { let n = self.pickle_machine_number(match opcode { b'C' => 1, b'B' => 4, _ => 8 })?; self.pickle_machine_take(n)?; self.pickle_machine_push(Item::Other)?; }
            // Outside buffer - Purpose: A placeholder value
            0x97 => self.pickle_machine_push(Item::Other)?,
            // Make a buffer read only - Purpose: No change to what is known
            0x98 => { self.pickle_machine_top()?; }
            // Empty containers - Purpose: Lists and sets are opaque
            b']' | 0x8f => self.pickle_machine_push(Item::Other)?,
            // Empty tuple - Purpose: A tuple with nothing
            b')' => self.pickle_machine_tuple(Vec::new())?,
            // Empty dictionary - Purpose: Entries may follow
            b'}' => self.pickle_machine_push(Item::Entries(Rc::default(), 1))?,
            // Append one - Purpose: The list stays
            b'a' => { self.pickle_machine_pop()?; self.pickle_machine_top()?; }
            // Append or add a group - Purpose: The container stays
            b'e' | 0x90 => { self.pickle_machine_group()?; self.pickle_machine_top()?; }
            // Set one entry - Purpose: Value is above key
            b's' => { let value = self.pickle_machine_pop()?; let key = self.pickle_machine_pop()?; self.pickle_machine_set(vec![key, value])?; }
            // Set a group of entries - Purpose: Pairs above the mark
            b'u' => { let pairs = self.pickle_machine_group()?; self.pickle_machine_set(pairs)?; }
            // Dictionary from a group - Purpose: Start empty and add
            b'd' => { let pairs = self.pickle_machine_group()?; self.pickle_machine_push(Item::Entries(Rc::default(), 1))?; self.pickle_machine_set(pairs)?; }
            // List or frozen set from a group - Purpose: Opaque
            b'l' | 0x91 => { self.pickle_machine_group()?; self.pickle_machine_push(Item::Other)?; }
            // Tuple from a group - Purpose: Arguments
            b't' => { let items = self.pickle_machine_group()?; self.pickle_machine_tuple(items)?; }
            // Tuples of one to three - Purpose: Pop them in order
            0x85..=0x87 => { let mut items = Vec::new(); for _ in 0..(opcode - 0x84) { items.push(self.pickle_machine_pop()?); } items.reverse(); self.pickle_machine_tuple(items)?; }
            // Memory stores with a number - Purpose: Old and binary forms
            b'p' => { let key = self.pickle_machine_words()?.parse().map_err(|_| pickle_machine_broken(offset, "a memory number is not a number"))?; self.pickle_machine_save(key)?; }
            // Binary memory stores - Purpose: One or four byte numbers
            b'q' | b'r' => { let key = self.pickle_machine_number(if opcode == b'q' { 1 } else { 4 })?; self.pickle_machine_save(key)?; }
            // Next memory slot - Purpose: Numbered by the current count
            0x94 => { let key = self.memory.len() as u64; self.pickle_machine_save(key)?; }
            // Memory fetch with a line number - Purpose: Old form
            b'g' => { let key = self.pickle_machine_words()?.parse().map_err(|_| pickle_machine_broken(offset, "a memory number is not a number"))?; self.pickle_machine_fetch(key)?; }
            // Binary memory fetch - Purpose: One or four byte numbers
            b'h' | b'j' => { let key = self.pickle_machine_number(if opcode == b'h' { 1 } else { 4 })?; self.pickle_machine_fetch(key)?; }
            // Old import - Purpose: Module and name follow the opcode
            b'c' => { let (module, name) = self.pickle_machine_import("GLOBAL", offset)?; self.pickle_machine_push(Item::Global(module, name))?; }
            // Old instance - Purpose: Import and construct from a group
            b'i' => { let (module, name) = self.pickle_machine_import("INST", offset)?; self.pickle_machine_group()?; self.pickle_machine_push(Item::Made(module, name, None))?; }
            // Object from a group - Purpose: The class was imported earlier
            b'o' => { let group = self.pickle_machine_group()?; let item = match group.first() { Some(Item::Global(m, n)) => Item::Made(m.clone(), n.clone(), None), Some(_) => Item::Other, None => return Err(pickle_machine_broken(offset, "an object has no class")) }; self.pickle_machine_push(item)?; }
            // Import from the stack - Purpose: Text operands, otherwise unresolved
            0x93 => { let name = self.pickle_machine_pop()?; let module = self.pickle_machine_pop()?; let item = match (module, name) { (Item::Text(m), Item::Text(n)) => { self.pickle_machine_record(&m, &n, "STACK_GLOBAL", offset)?; Item::Global(m, n) } _ => { self.pickle_machine_record("", "", "STACK_GLOBAL", offset)?; Item::Other } }; self.pickle_machine_push(item)?; }
            // Extension registry imports - Purpose: Only a number names them
            0x82..=0x84 => { self.pickle_machine_take(match opcode { 0x82 => 1, 0x83 => 2, _ => 4 })?; self.pickle_machine_record("", "", "EXTENSION", offset)?; self.pickle_machine_push(Item::Other)?; }
            // Calls and new instances - Purpose: Never performed, only remembered
            b'R' | 0x81 | 0x92 => { if opcode == 0x92 { self.pickle_machine_pop()?; } let arguments = self.pickle_machine_pop()?; let callable = self.pickle_machine_pop()?; let first = match &arguments { Item::Tuple(items, _) => match items.first() { Some(Item::Text(text)) => Some(text.clone()), _ => None }, _ => None }; let item = match callable { Item::Global(m, n) => Item::Made(m, n, first), _ => Item::Other }; self.pickle_machine_push(item)?; }
            // Apply state - Purpose: joblib data may follow
            b'b' => self.pickle_machine_build(nesting)?,
            // Load by persistent identifier - Purpose: PyTorch storages
            b'Q' => { self.pickle_machine_pop()?; self.pickle_machine_push(Item::Other)?; }
            // Anything else - Purpose: Fail closed
            _ => return Err(pickle_machine_broken(offset, "an unknown opcode")),
        }
        // Report success - Purpose: Continue
        Ok(())
    }
}

// Define a function called pickle_machine_depth with a value - Purpose: How deeply a value nests
fn pickle_machine_depth(item: &Item) -> u8 {
    // Read the stored depth - Purpose: No recursion needed
    match item { Item::Tuple(_, depth) | Item::Entries(_, depth) => *depth, _ => 0 }
}

// Define a function called pickle_machine_element_size with a data type code - Purpose: Bytes per array element
fn pickle_machine_element_size(code: &str) -> Option<u64> {
    // Split the kind letter from the number - Purpose: For example f and 8
    let mut letters = code.chars();
    // Read the kind - Purpose: First letter
    let kind = letters.next()?;
    // Read the number - Purpose: The rest
    let number: u64 = letters.as_str().parse().ok()?;
    // Choose by kind - Purpose: Structured types are refused because they may hold objects
    match kind { 'b' | 'i' | 'u' | 'f' | 'c' | 'S' => Some(number), 'M' | 'm' => Some(8), 'U' => number.checked_mul(4), _ => None }
}

// Define a function called pickle_machine_stream with the file, a position, a member, results and nesting allowance - Purpose: Read one pickle up to its stop opcode
fn pickle_machine_stream(bytes: &[u8], at: &mut usize, member: &str, findings: &mut Findings, nesting: u8) -> Outcome<()> {
    // Create the machine - Purpose: Each pickle has its own stack and memory
    let mut machine = Machine { bytes, at: *at, stack: Vec::new(), memory: Default::default(), member, findings };
    // Loop block: until stop, apply each opcode - Purpose: There are no jumps, so every import is seen
    loop {
        // Remember the opcode position - Purpose: For messages and findings
        let offset = machine.at;
        // Read the opcode - Purpose: One byte
        let opcode = machine.pickle_machine_take(1)?[0];
        // Finish at stop - Purpose: Exactly one value must remain
        if opcode == b'.' { machine.pickle_machine_pop()?; if !machine.stack.is_empty() { return Err(pickle_machine_broken(offset, "values remain at the stop")); } break; }
        // Apply the opcode - Purpose: Update the state
        machine.pickle_machine_step(opcode, offset, nesting)?;
    }
    // Hand back the position - Purpose: The next pickle may start there
    *at = machine.at;
    // Report success - Purpose: Done
    Ok(())
}

// Define a function called pickle_machine_read with bytes, a member name and results - Purpose: Read every pickle in a run of bytes
pub fn pickle_machine_read(bytes: &[u8], member: &str, findings: &mut Findings) -> Outcome<()> {
    // Start at the beginning - Purpose: Whole input
    let mut at = 0;
    // Loop block: while bytes remain, read another pickle - Purpose: No trailing byte goes unexplained
    loop {
        // Read one pickle - Purpose: An empty input fails here
        pickle_machine_stream(bytes, &mut at, member, findings, 4)?;
        // Stop at the end - Purpose: All bytes are explained
        if at >= bytes.len() { return Ok(()); }
    }
}
