//! Random bytes from the operating system (data keys and IVs).

use crate::Error;

/// Fills `buffer` with random bytes from the operating system generator.
///
/// # Errors
/// [`Error::Random`] if the generator is unavailable: never fall back to a weaker source.
pub(crate) fn fill(buffer: &mut [u8]) -> Result<(), Error> {
    getrandom::fill(buffer).map_err(|_| Error::Random)
}
