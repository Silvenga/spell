use crate::suggestion_result::{JsSuggestionResult, SuggestionResult};
use std::error::Error;
use tsify::Tsify;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    engine: spell::Engine,
}

#[wasm_bindgen]
impl Engine {
    /// Throws an Error identifying the invalid artifact and cause if the indexes do not match or cannot be read.
    #[wasm_bindgen(constructor)]
    pub fn new(
        lexicon: Vec<u8>,
        correction: Vec<u8>,
        completion: Vec<u8>,
    ) -> Result<Self, JsError> {
        let engine = spell::Engine::new(lexicon, correction, completion).map_err(|error| {
            let mut message = error.to_string();
            if let Some(cause) = error.source() {
                message.push_str(": ");
                message.push_str(&cause.to_string());
            }
            JsError::new(&message)
        })?;
        Ok(Self { engine })
    }

    /// Returns ranked replacements. A zero limit checks spelling and returns the original edit.
    /// Throws an Error unless limit is an integer from 0 through 4294967295.
    pub fn suggest(&self, input: &str, limit: f64) -> Result<JsSuggestionResult, JsError> {
        if !(0.0..=f64::from(u32::MAX)).contains(&limit) || limit.fract() != 0.0 {
            return Err(JsError::new(
                "limit must be an integer from 0 through 4294967295",
            ));
        }
        let result = self.engine.suggest(input, limit as usize);
        Ok(SuggestionResult::from(&result).into_js()?)
    }
}
