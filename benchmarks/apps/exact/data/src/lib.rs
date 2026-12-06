use exact_runner::{DataError, DataSource, Value};

#[derive(Default, Clone, Copy)]
pub struct Hello;

impl DataSource for Hello {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }
}
