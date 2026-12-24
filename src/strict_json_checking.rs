// Import the reading traits - Purpose: Walk a document while checking keys
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the value type - Purpose: Keep the checked document
use serde_json::{Map, Value};

// Define the record called Strict - Purpose: A JSON value that was built with every key checked
struct Strict(Value);

// Define the record called Builder - Purpose: Tells serde how to build each kind of item
struct Builder;

// Implement reading for Strict - Purpose: Nested items use the same checks
impl<'de> Deserialize<'de> for Strict {
    // Define reading - Purpose: Accept whatever item comes next
    fn deserialize<D: Deserializer<'de>>(source: D) -> Result<Strict, D::Error> {
        // Build the item - Purpose: The builder handles each kind
        source.deserialize_any(Builder).map(Strict)
    }
}

// Implement the builder - Purpose: One case per JSON kind
impl<'de> Visitor<'de> for Builder {
    // Name the result - Purpose: An ordinary JSON value
    type Value = Value;
    // Describe the expectation - Purpose: Required for error text
    fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result { out.write_str("a JSON value") }
    // Build a boolean - Purpose: Scalar
    fn visit_bool<E>(self, item: bool) -> Result<Value, E> { Ok(Value::from(item)) }
    // Build a signed number - Purpose: Scalar
    fn visit_i64<E>(self, item: i64) -> Result<Value, E> { Ok(Value::from(item)) }
    // Build an unsigned number - Purpose: Scalar
    fn visit_u64<E>(self, item: u64) -> Result<Value, E> { Ok(Value::from(item)) }
    // Build a fraction - Purpose: Scalar
    fn visit_f64<E>(self, item: f64) -> Result<Value, E> { Ok(Value::from(item)) }
    // Build a text - Purpose: Scalar
    fn visit_str<E>(self, item: &str) -> Result<Value, E> { Ok(Value::from(item)) }
    // Build a null - Purpose: Scalar
    fn visit_unit<E>(self) -> Result<Value, E> { Ok(Value::Null) }

    // Build a list - Purpose: Check every item
    fn visit_seq<A: SeqAccess<'de>>(self, mut source: A) -> Result<Value, A::Error> {
        // Prepare the list - Purpose: Collect items
        let mut items = Vec::new();
        // Loop block: for each item, keep it - Purpose: Order is preserved
        while let Some(Strict(item)) = source.next_element()? { items.push(item); }
        // Return the list - Purpose: Done
        Ok(Value::Array(items))
    }

    // Build an object - Purpose: Refuse a repeated key
    fn visit_map<A: MapAccess<'de>>(self, mut source: A) -> Result<Value, A::Error> {
        // Prepare the object - Purpose: Collect entries
        let mut entries = Map::new();
        // Loop block: for each entry, refuse a repeat and keep it - Purpose: A later value must not silently replace an earlier one
        while let Some(key) = source.next_key::<String>()? {
            // Refuse a repeat - Purpose: Name the key with control characters escaped
            if entries.contains_key(&key) { return Err(A::Error::custom(format!("repeated key {key:?}"))); }
            // Keep the value - Purpose: It was checked in turn
            entries.insert(key, source.next_value::<Strict>()?.0);
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(entries))
    }
}

// Define a function called strict_json_checking_parse with bytes - Purpose: Parse JSON and refuse repeated keys
pub fn strict_json_checking_parse(bytes: &[u8]) -> Result<Value, String> {
    // Parse the whole document - Purpose: Trailing content is also an error
    serde_json::from_slice::<Strict>(bytes).map(|strict| strict.0).map_err(|error| error.to_string())
}
