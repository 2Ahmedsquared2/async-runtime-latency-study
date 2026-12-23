//! Placeholder: the servers come in the next change.
use super::{ServerHandle, ServerSpec, StartError};

pub(super) fn start(_spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    Err(StartError::NotBuilt)
}
