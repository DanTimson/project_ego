//! Shared adapter-supplied SHA-256 provider for campaign/progression identity.
//!
//! A headless or production caller must inject a callable returning a string.
//! Callback and conversion failures are returned as errors and rejected before
//! publication; no digest is silently fabricated here.

use ego_core::canonical::Sha256Provider;
use godot::prelude::*;

pub struct GodotSha256<'a> {
    pub callable: &'a Callable,
}

impl<'a> Sha256Provider for GodotSha256<'a> {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        let text_value = Variant::from(GString::from(text));
        let mut args = VarArray::new();
        args.push(&text_value);
        let result = self.callable.callv(&args);
        result
            .try_to::<GString>()
            .map(|value| value.to_string())
            .map_err(|_| "SHA-256 provider returned a non-string value".to_string())
    }
}
