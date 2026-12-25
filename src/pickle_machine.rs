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
// Name the recorded version limit - Purpose: A real file holds only a few distinct ones
const VERSION_LIMIT: usize = 1000;
// Name the state key scikit-learn writes - Purpose: Its value is the library release that saved the estimator
const VERSION_KEY: &str = "_sklearn_version";

// Name the budget for plain load comparisons - Purpose: Copying saved values for object arrays stays bounded
const COPY_BUDGET: usize = 20_000_000;

// Define a function called pickle_machine_is_wrapper with a module and a name - Purpose: The one spelling of the joblib array wrapper
fn pickle_machine_is_wrapper(module: &str, name: &str) -> bool {
    // Compare both parts - Purpose: Only this class puts raw bytes in the stream
    module == "joblib.numpy_pickle" && name == "NumpyArrayWrapper"
}

// Define a function called pickle_machine_is_opcode with a byte - Purpose: Say whether a plain pickle load could go on with it
fn pickle_machine_is_opcode(byte: u8) -> bool {
    // Compare with every opcode of protocols zero to five - Purpose: Any other byte stops a plain load at once
    b"().012FIJKLMNPQRSTUVX]abcdeghijlopqrstu}BCG".contains(&byte) || (0x80..=0x98).contains(&byte)
}

// The entries joblib writes to describe an array - Purpose: Any other entry is refused
const WRAPPER_FIELDS: [&str; 6] = ["subclass", "shape", "order", "dtype", "allow_mmap", "numpy_array_alignment_bytes"];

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
    Entries(Rc<Vec<(Rc<str>, Item)>>, u8, u32),
    // An imported name - Purpose: Callables and classes
    Global(Rc<str>, Rc<str>),
    // A call or instance of an imported name with its first text argument - Purpose: Recognize wrappers and data types
    Made(Rc<str>, Rc<str>, Option<Rc<str>>),
    // An object made with no arguments from a class other than the array wrapper - Purpose: It can never name a module to import
    Bare,
    // Anything else - Purpose: Its content does not matter
    Other,
}

// Define a function called pickle_machine_never_module with a value - Purpose: Say whether a plain load can import nothing when this is the module operand
fn pickle_machine_never_module(item: &Item) -> bool {
    // Choose by kind - Purpose: Python refuses a module that is not a text, and refuses an empty one
    match item {
        // Numbers, the empty value, tuples, dictionaries and objects made with no arguments - Purpose: None is a text with a module name in it
        Item::Integer(_) | Item::Nothing | Item::Tuple(..) | Item::Entries(..) | Item::Bare => true,
        // The array wrapper class or one of its objects - Purpose: A class and its instance are not texts
        Item::Global(module, name) | Item::Made(module, name, _) => pickle_machine_is_wrapper(module, name),
        // Anything else could be a text - Purpose: Fail closed
        _ => false,
    }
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
    // Whether a plain load of the current pickle has already had to stop - Purpose: Nothing later can be reached by it
    pub plain_stopped: bool,
    // Saved values copied for comparisons - Purpose: Bounded work
    pub copied_items: usize,
    // The distinct scikit-learn versions by container member, absent when unreadable - Purpose: Compared with the pins
    pub recorded_versions: std::collections::BTreeSet<(String, Option<String>)>,
    // How many separate estimators recorded a version, by container member - Purpose: Tell two estimators that agree apart from one estimator that never recorded anything, even when a sibling in the same member did
    pub version_event_counts: std::collections::BTreeMap<String, usize>,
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
    // Whether this reads as a plain pickle load would - Purpose: No array skipping and no joblib rules
    plain: bool,
    // Where the open frame ends - Purpose: joblib reads a frame as opcodes to its end
    frame_end: usize,
    // Whether state was applied to something other than a constructed object - Purpose: A changed class may make anything
    altered: bool,
    // How many dictionaries have been made - Purpose: Gives each its own number
    dictionaries: u32,
    // Dictionaries reachable through more than one reference - Purpose: Their copies cannot be trusted
    shared: std::collections::HashSet<u32>,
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
        // Note a second reference - Purpose: The saved copy may be older than the real object
        let item = self.pickle_machine_second_reference(item)?;
        // Push it - Purpose: Onto the stack
        self.pickle_machine_push(item)
    }

    // Define a function called pickle_machine_dictionary - Purpose: Make an empty dictionary that can be told from others
    fn pickle_machine_dictionary(&mut self) -> Item {
        // Count it - Purpose: Give it its own number
        self.dictionaries += 1;
        // Return it - Purpose: Empty, one level deep
        Item::Entries(Rc::default(), 1, self.dictionaries)
    }

    // Define a function called pickle_machine_second_reference with a value - Purpose: Handle a value that is now reachable twice
    fn pickle_machine_second_reference(&mut self, item: Item) -> Outcome<Item> {
        // Choose by kind - Purpose: Only changeable things matter
        match item {
            // Mark the dictionary as shared and forget the copy - Purpose: A change through one reference is unseen through the other
            Item::Entries(_, _, identity) => { self.shared.insert(identity); Ok(Item::Other) }
            // Refuse a second reference to an array wrapper - Purpose: joblib never makes one, and it could change what is read
            Item::Made(module, name, _) if !self.plain && pickle_machine_is_wrapper(&module, &name) => Err(pickle_machine_broken(self.at, "an array wrapper is used twice")),
            // Keep everything else - Purpose: It is rebuilt rather than changed
            other => Ok(other),
        }
    }

    // Define a function called pickle_machine_record with a module, name, opcode and position - Purpose: Keep one import
    fn pickle_machine_record(&mut self, module: &str, name: &str, opcode: &'static str, offset: usize) -> Outcome<()> {
        // Look for another way to name the array wrapper - Purpose: joblib would skip bytes that this reader would not
        let disguised = name.contains("NumpyArrayWrapper") || module.starts_with("joblib.numpy_pickle") || (module == "joblib" && name.starts_with("numpy_pickle"));
        // Refuse a disguise - Purpose: Fail closed
        if !self.plain && disguised && !pickle_machine_is_wrapper(module, name) { return Err(pickle_machine_broken(offset, "the joblib array wrapper is reached in an unusual way")); }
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
        // Loop block: for each recorded version entry, keep its value - Purpose: This happens even when the dictionary is too large to hold
        for pair in pairs.chunks(2).filter(|pair| matches!(&pair[0], Item::Text(key) if &**key == VERSION_KEY)) {
            // Read the value when it is plain text - Purpose: Anything else is reported as unreadable
            let version = match &pair[1] { Item::Text(text) => Some(text.to_string()), _ => None };
            // Keep the distinct value once per member - Purpose: Every estimator repeats it
            self.findings.recorded_versions.insert((self.member.to_string(), version));
            // Count this one estimator's own recording - Purpose: A sibling estimator with nothing recorded must not hide behind this one
            *self.findings.version_event_counts.entry(self.member.to_string()).or_insert(0) += 1;
            // Refuse a runaway list - Purpose: Protect memory
            if self.findings.recorded_versions.len() > VERSION_LIMIT { return Err(pickle_machine_broken(self.at, "too many recorded versions")); }
        }
        // Take the target - Purpose: It is rewritten
        let target = self.pickle_machine_pop()?;
        // Change dictionaries only - Purpose: Other targets stay opaque
        let Item::Entries(mut entries, mut depth, identity) = target else { return self.pickle_machine_push(target) };
        // Loop block: for each pair, keep it or give up on the dictionary - Purpose: A dropped entry could change what joblib reads
        for pair in pairs.chunks(2) {
            // Read the key when it is plain text - Purpose: Other keys cannot be compared
            let Item::Text(key) = &pair[0] else { return self.pickle_machine_push(Item::Other) };
            // Refuse to hold a large or deep dictionary - Purpose: Bounded and shallow
            if entries.len() >= ENTRY_LIMIT || pickle_machine_depth(&pair[1]) >= DEPTH_LIMIT { return self.pickle_machine_push(Item::Other); }
            // Track the depth - Purpose: Bound nesting
            depth = depth.max(pickle_machine_depth(&pair[1]) + 1);
            // Add the entry - Purpose: Copying happens only if shared
            Rc::make_mut(&mut entries).push((key.clone(), pair[1].clone()));
        }
        // Push the dictionary back - Purpose: It stays on top
        self.pickle_machine_push(Item::Entries(entries, depth, identity))
    }

    // Define a function called pickle_machine_import with a position - Purpose: Read the two lines of an old import opcode
    fn pickle_machine_import(&mut self, opcode: &'static str, offset: usize) -> Outcome<(Rc<str>, Rc<str>)> {
        // Read the module and name - Purpose: Two lines
        let (module, name) = (self.pickle_machine_words()?, self.pickle_machine_words()?);
        // Refuse huge names - Purpose: No real name is that long
        if module.len() > TEXT_LIMIT || name.len() > TEXT_LIMIT { return Err(pickle_machine_broken(offset, "a name is too long")); }
        // Refuse the old instance form of the wrapper - Purpose: joblib never writes it
        if !self.plain && opcode == "INST" && pickle_machine_is_wrapper(module, name) { return Err(pickle_machine_broken(offset, "the joblib array wrapper is reached in an unusual way")); }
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
        // Note state applied to a class or an unknown value - Purpose: Later objects from a class can no longer be trusted
        self.altered |= !matches!(target, Item::Made(..) | Item::Bare);
        // Stop here for a plain load - Purpose: It never treats bytes as array data
        if self.plain { return Ok(()); }
        // Check settings applied to a data type - Purpose: joblib would use the new size and object flag
        if let Item::Made(module, name, Some(code)) = &target && &**module == "numpy" && &**name == "dtype" {
            // Require the layout numpy writes today - Purpose: Older layouts keep the size in another place
            let Item::Tuple(items, _) = &state else { return Err(pickle_machine_broken(self.at, "a data type has unreadable settings")) };
            // Check the version and item count - Purpose: Eight items, or nine for dates and times
            if !matches!((items.first(), items.len()), (Some(Item::Integer(3)), 8) | (Some(Item::Integer(4)), 9)) { return Err(pickle_machine_broken(self.at, "a data type has an unsupported settings layout")); }
            // Require the object flag to agree with the code - Purpose: It decides between raw bytes and a nested pickle
            if !matches!(&items[7], Item::Integer(flags) if (flags & 1 == 1) == code.starts_with('O')) { return Err(pickle_machine_broken(self.at, "a data type changes whether it holds objects")); }
            // Require a flexible type to keep its size - Purpose: A difference would change the bytes skipped
            if code.starts_with(['S', 'U', 'V']) && !matches!(&items[5], Item::Integer(n) if Some(*n) == pickle_machine_element_size(code)) { return Err(pickle_machine_broken(self.at, "a data type changes its element size")); }
        }
        // Continue only for the joblib wrapper - Purpose: Only it puts raw data in the stream
        match &target { Item::Made(module, name, _) if pickle_machine_is_wrapper(module, name) => {} _ => return Ok(()) }
        // Refuse data inside an open frame - Purpose: joblib would read the rest of the frame as opcodes
        if self.at < self.frame_end { return Err(pickle_machine_broken(self.at, "array data begins inside a frame")); }
        // Require a dictionary - Purpose: The wrapper state is one
        let Item::Entries(entries, _, identity) = state else { return Err(pickle_machine_broken(self.at, "an array wrapper has no readable state")) };
        // Refuse a shared description - Purpose: It may have been changed through the other reference
        if self.shared.contains(&identity) { return Err(pickle_machine_broken(self.at, "an array description is used twice")); }
        // Refuse entries joblib does not write - Purpose: One could replace the method that reads the data
        if entries.iter().any(|(name, _)| !WRAPPER_FIELDS.contains(&&**name)) { return Err(pickle_machine_broken(self.at, "an array description has an unexpected entry")); }
        // Define the lookup - Purpose: Later entries win, as in Python
        let field = |key: &str| entries.iter().rev().find(|(name, _)| &**name == key).map(|(_, value)| value.clone());
        // Read the data type code - Purpose: It gives the element size
        let Some(Item::Made(type_module, type_name, Some(code))) = field("dtype") else { return Err(pickle_machine_broken(self.at, "an array wrapper has no readable data type")) };
        // Require a real data type constructor - Purpose: Anything else is unknown
        if &*type_module != "numpy" || &*type_name != "dtype" { return Err(pickle_machine_broken(self.at, "an array wrapper has an unknown data type")); }
        // Handle object arrays - Purpose: joblib writes them as a nested pickle
        if code.starts_with('O') {
            // Refuse deep nesting - Purpose: Protect the call stack
            if nesting == 0 { return Err(pickle_machine_broken(self.at, "arrays are nested too deeply")); }
            // Remember where it starts - Purpose: It is read twice
            let start = self.at;
            // Remember how many imports exist - Purpose: Compare only the new ones
            let before = self.findings.references.len();
            // Remember whether a plain load had stopped before this point - Purpose: Data inside the nested pickle comes later
            let stopped = self.findings.plain_stopped;
            // Read the nested pickle as joblib does - Purpose: With nothing saved from outside
            pickle_machine_stream(self.bytes, &mut self.at, self.member, self.findings, nesting - 1)?;
            // Skip the comparison when a plain load cannot get this far - Purpose: It stopped at earlier array data
            if stopped { return self.pickle_machine_finish_array(); }
            // Compare with a plain load - Purpose: Saved values are numbered differently there
            self.pickle_machine_compare(start, before)?;
            // Note that a plain load has ended by now - Purpose: It cannot pass the stop of the nested pickle
            self.findings.plain_stopped = true;
            // Report success - Purpose: Opcodes resume after the nested pickle
            return self.pickle_machine_finish_array();
        }
        // Require the padding byte for structured data - Purpose: It guarantees that a nested pickle of objects could not start here unnoticed
        if code.starts_with('V') && !matches!(field("numpy_array_alignment_bytes"), Some(Item::Integer(_))) { return Err(pickle_machine_broken(self.at, "an array has an unsupported data type")); }
        // Find the element size - Purpose: Unknown types are refused
        let size = pickle_machine_element_size(&code).ok_or_else(|| pickle_machine_broken(self.at, "an array has an unsupported data type"))?;
        // Require a shape - Purpose: It gives the element count
        let Some(Item::Tuple(shape, _)) = field("shape") else { return Err(pickle_machine_broken(self.at, "an array wrapper has no readable shape")) };
        // Multiply the shape - Purpose: Overflow is damage
        let length = shape.iter().try_fold(size, |total, part| match part { Item::Integer(n) => total.checked_mul(*n), _ => None }).ok_or_else(|| pickle_machine_broken(self.at, "an array shape is not usable"))?;
        // Remember the start - Purpose: Count what is skipped
        let start = self.at;
        // Read the alignment setting - Purpose: It decides whether padding is written
        let aligned = match field("numpy_array_alignment_bytes") { None | Some(Item::Nothing) => false, Some(Item::Integer(_)) => true, Some(_) => return Err(pickle_machine_broken(self.at, "an array wrapper has an unreadable alignment")) };
        // Step over alignment padding when present - Purpose: One length byte then filler
        if aligned { let padding = self.pickle_machine_number(1)?; self.pickle_machine_take(padding)?; }
        // Step over the data - Purpose: These bytes are not opcodes
        self.pickle_machine_take(length)?;
        // Require a plain load to stop at the first skipped byte - Purpose: Otherwise it could import what is skipped here
        if self.at > start && pickle_machine_is_opcode(self.bytes[start]) { return Err(pickle_machine_broken(start, "array data could also be read as pickle opcodes")); }
        // Note that a plain load stops here - Purpose: Later object arrays need no comparison
        self.findings.plain_stopped |= self.at > start;
        // Count the skipped bytes - Purpose: Shown in the report
        self.findings.skipped_array_bytes += (self.at - start) as u64;
        // Report success - Purpose: Opcodes resume
        self.pickle_machine_finish_array()
    }

    // Define a function called pickle_machine_finish_array - Purpose: joblib puts the array where the wrapper was, so its data is never read twice
    fn pickle_machine_finish_array(&mut self) -> Outcome<()> {
        // Take the wrapper off - Purpose: It is replaced
        self.pickle_machine_pop()?;
        // Push a value that can never name a module - Purpose: An array is not a text
        self.pickle_machine_push(Item::Bare)
    }

    // Define a function called pickle_machine_compare with a start position and an earlier import count - Purpose: Refuse a nested pickle that a plain load would read differently
    fn pickle_machine_compare(&mut self, start: usize, before: usize) -> Outcome<()> {
        // Spend from the copy budget - Purpose: Many object arrays cannot make this slow
        self.findings.copied_items += self.stack.len() + self.memory.len();
        // Refuse beyond the budget - Purpose: Fail closed
        if self.findings.copied_items > COPY_BUDGET { return Err(pickle_machine_broken(start, "too many object arrays to compare")); }
        // Prepare separate results - Purpose: Only used for the comparison
        let mut seen = Findings::default();
        // Copy the outer state - Purpose: A plain load keeps the stack and saved values
        let mut machine = Machine { bytes: self.bytes, at: start, stack: self.stack.clone(), memory: self.memory.clone(), member: self.member, findings: &mut seen, plain: true, frame_end: 0, altered: self.altered, dictionaries: self.dictionaries, shared: self.shared.clone() };
        // Loop block: until stop or a fault, apply each opcode - Purpose: A plain load imports everything before either
        while let Ok(opcode) = machine.pickle_machine_take(1).map(|raw| raw[0]) {
            // Stop at the end of the plain load or at the first fault - Purpose: Nothing after is read
            if opcode == b'.' || machine.pickle_machine_step(opcode, machine.at - 1, 0).is_err() { break; }
        }
        // Refuse when this tool's own size limit could have ended the comparison - Purpose: Python has no such limit and would go on
        if machine.stack.len() >= ITEM_LIMIT || machine.memory.len() >= ITEM_LIMIT { return Err(pickle_machine_broken(start, "an object array is too large to compare")); }
        // Collect the imports of the joblib reading - Purpose: These are already reported
        let known: std::collections::HashSet<(&str, &str, u64)> = self.findings.references[before..].iter().map(|r| (r.module.as_str(), r.name.as_str(), r.offset)).collect();
        // Refuse an import only the plain load makes - Purpose: It would be hidden
        if seen.references.iter().any(|r| !known.contains(&(r.module.as_str(), r.name.as_str(), r.offset))) { return Err(pickle_machine_broken(start, "an object array imports something else under a plain load")); }
        // Report success - Purpose: Both readings agree
        Ok(())
    }

    // Define a function called pickle_machine_guard with an opcode and its position - Purpose: The wrapper class may only be saved, given an empty tuple and made
    fn pickle_machine_guard(&self, opcode: u8, offset: usize) -> Outcome<()> {
        // Define the class test - Purpose: Look at one stack value
        let class = |item: Option<&Item>| matches!(item, Some(Item::Global(module, name)) if pickle_machine_is_wrapper(module, name));
        // Look at the top two values - Purpose: The class is at one of them when it matters
        let (top, below) = (self.stack.last(), self.stack.len().checked_sub(2).and_then(|at| self.stack.get(at)));
        // Decide whether the opcode is a usual one - Purpose: Saving, framing, the empty tuple or the making
        let allowed = if class(top) { b"pqr)\x94\x95".contains(&opcode) } else if class(below) { matches!(top, Some(Item::Tuple(items, _)) if items.is_empty()) && opcode == 0x81 } else { true };
        // Refuse anything else - Purpose: Fail closed
        if !allowed { return Err(pickle_machine_broken(offset, "the joblib array wrapper is reached in an unusual way")); }
        // Report success - Purpose: Continue
        Ok(())
    }

    // Define a function called pickle_machine_step with an opcode, its position and nesting allowance - Purpose: Apply the effect of one opcode
    fn pickle_machine_step(&mut self, opcode: u8, offset: usize, nesting: u8) -> Outcome<()> {
        // Choose by opcode - Purpose: All opcodes of protocols zero to five
        match opcode {
            // Protocol header - Purpose: One version byte
            0x80 => { if self.pickle_machine_number(1)? > 5 { return Err(pickle_machine_broken(offset, "the protocol is newer than five")); } }
            // Frame header - Purpose: A length that changes nothing here
            0x95 => {
                // Refuse a frame inside a frame - Purpose: Python refuses it too
                if offset < self.frame_end { return Err(pickle_machine_broken(offset, "a frame begins inside a frame")); }
                // Read the length - Purpose: Find where the frame ends
                let length = self.pickle_machine_number(8)?;
                // Remember the end - Purpose: Array data must not start before it
                self.frame_end = self.at.saturating_add(usize::try_from(length).unwrap_or(usize::MAX));
            }
            // Mark - Purpose: Opens a group
            b'(' => self.pickle_machine_push(Item::Mark)?,
            // Pop one item, which may be a mark - Purpose: Discard it
            b'0' => { self.stack.pop().ok_or_else(|| pickle_machine_broken(offset, "nothing to discard"))?; }
            // Pop a group - Purpose: Discard it
            b'1' => { self.pickle_machine_group()?; }
            // Duplicate - Purpose: Copy the top
            b'2' => { let item = self.pickle_machine_top()?; let item = self.pickle_machine_second_reference(item)?; self.pickle_machine_push(item)?; }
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
            // Unicode line - Purpose: Escaped text and bytes that Python reads another way are not guessed
            b'V' => { let line = self.pickle_machine_line()?; if line.contains(&b'\\') || !line.is_ascii() { self.pickle_machine_push(Item::Other)?; } else { self.pickle_machine_text(line)?; } }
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
            b'}' => { let empty = self.pickle_machine_dictionary(); self.pickle_machine_push(empty)? },
            // Append one - Purpose: The list stays
            b'a' => { self.pickle_machine_pop()?; self.pickle_machine_top()?; }
            // Append or add a group - Purpose: The container stays
            b'e' | 0x90 => { self.pickle_machine_group()?; self.pickle_machine_top()?; }
            // Set one entry - Purpose: Value is above key
            b's' => { let value = self.pickle_machine_pop()?; let key = self.pickle_machine_pop()?; self.pickle_machine_set(vec![key, value])?; }
            // Set a group of entries - Purpose: Pairs above the mark
            b'u' => { let pairs = self.pickle_machine_group()?; self.pickle_machine_set(pairs)?; }
            // Dictionary from a group - Purpose: Start empty and add
            b'd' => { let pairs = self.pickle_machine_group()?; { let empty = self.pickle_machine_dictionary(); self.pickle_machine_push(empty)? }; self.pickle_machine_set(pairs)?; }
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
            0x93 => { let name = self.pickle_machine_pop()?; let module = self.pickle_machine_pop()?; if self.plain && pickle_machine_never_module(&module) { return Err(pickle_machine_broken(offset, "a plain load stops here")); } let item = match (module, name) { (Item::Text(m), Item::Text(n)) => { self.pickle_machine_record(&m, &n, "STACK_GLOBAL", offset)?; Item::Global(m, n) } _ => { self.pickle_machine_record("", "", "STACK_GLOBAL", offset)?; Item::Other } }; self.pickle_machine_push(item)?; }
            // Extension registry imports - Purpose: Only a number names them
            0x82..=0x84 => { self.pickle_machine_take(match opcode { 0x82 => 1, 0x83 => 2, _ => 4 })?; self.pickle_machine_record("", "", "EXTENSION", offset)?; self.pickle_machine_push(Item::Other)?; }
            // Calls and new instances - Purpose: Never performed, only remembered
            b'R' | 0x81 | 0x92 => { if opcode == 0x92 { self.pickle_machine_pop()?; } let arguments = self.pickle_machine_pop()?; let callable = self.pickle_machine_pop()?; let first = match &arguments { Item::Tuple(items, _) => match items.first() { Some(Item::Text(text)) => Some(text.clone()), _ => None }, _ => None }; let bare = opcode == 0x81 && !self.altered && matches!(&arguments, Item::Tuple(items, _) if items.is_empty()); let item = match callable { Item::Global(m, n) if bare && !pickle_machine_is_wrapper(&m, &n) => Item::Bare, Item::Global(m, n) => Item::Made(m, n, first), _ => Item::Other }; self.pickle_machine_push(item)?; }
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
    match item { Item::Tuple(_, depth) | Item::Entries(_, depth, _) => *depth, _ => 0 }
}

// Define a function called pickle_machine_element_size with a data type code - Purpose: Bytes per array element
fn pickle_machine_element_size(code: &str) -> Option<u64> {
    // Split the kind letter from the number - Purpose: For example f and 8
    let mut letters = code.chars();
    // Read the kind - Purpose: First letter
    let kind = letters.next()?;
    // Read the number - Purpose: The rest
    let number: u64 = letters.as_str().parse().ok()?;
    // Choose by kind - Purpose: A structured record states its whole size, and one holding objects fails the opcode check after skipping
    match kind { 'b' | 'i' | 'u' | 'f' | 'c' | 'S' | 'V' => Some(number), 'M' | 'm' => Some(8), 'U' => number.checked_mul(4), _ => None }
}

// Define a function called pickle_machine_stream with the file, a position, a member, results and nesting allowance - Purpose: Read one pickle up to its stop opcode
fn pickle_machine_stream(bytes: &[u8], at: &mut usize, member: &str, findings: &mut Findings, nesting: u8) -> Outcome<()> {
    // Create the machine - Purpose: Each pickle has its own stack and memory
    let mut machine = Machine { bytes, at: *at, stack: Vec::new(), memory: Default::default(), member, findings, plain: false, frame_end: 0, altered: false, dictionaries: 0, shared: Default::default() };
    // Loop block: until stop, apply each opcode - Purpose: There are no jumps, so every import is seen
    loop {
        // Remember the opcode position - Purpose: For messages and findings
        let offset = machine.at;
        // Read the opcode - Purpose: One byte
        let opcode = machine.pickle_machine_take(1)?[0];
        // Finish at stop - Purpose: Exactly one value must remain
        if opcode == b'.' {
            machine.pickle_machine_pop()?;
            if !machine.stack.is_empty() { return Err(pickle_machine_broken(offset, "values remain at the stop")); }
            // Require the last open frame to end exactly here - Purpose: joblib reads a whole frame as one block, so bytes a frame claims past the stop are never seen as opcodes by this reader, yet are still read into memory and can be real pickle instructions
            if machine.frame_end > machine.at { return Err(pickle_machine_broken(offset, "a frame continues past where its pickle stops")); }
            break;
        }
        // Require the wrapper class to be used only as joblib uses it - Purpose: Any other use could build a wrapper unseen
        machine.pickle_machine_guard(opcode, offset)?;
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
        // Start afresh for this pickle - Purpose: Each load call reads from its own start
        findings.plain_stopped = false;
        // Read one pickle - Purpose: An empty input fails here
        pickle_machine_stream(bytes, &mut at, member, findings, 4)?;
        // Stop at the end - Purpose: All bytes are explained
        if at >= bytes.len() { return Ok(()); }
    }
}
