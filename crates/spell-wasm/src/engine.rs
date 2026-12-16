use crate::suggestion_result::{JsSuggestionResult, SuggestionResult};
use serde::Serialize;
use std::error::Error;
use tsify::Tsify;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    fn now() -> f64;
}

#[derive(Serialize, Tsify)]
pub struct DatabaseStats {
    version: u32,
    counts: Vec<(&'static str, usize)>,
}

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
        let result = self.engine.suggest(input, Self::limit(limit)?);
        Ok(SuggestionResult::from(&result).into_js()?)
    }

    pub fn explain(&self, input: &str, limit: f64) -> Result<JsSuggestionResult, JsError> {
        let limit = Self::limit(limit)?;
        let start = now();
        let result = self.engine.explain(input, limit);
        let elapsed = now() - start;
        Ok(SuggestionResult::explained(&result, elapsed).into_js()?)
    }

    pub fn statistics(&self) -> Result<<DatabaseStats as Tsify>::JsType, JsError> {
        let stats = DatabaseStats {
            version: spell::Engine::FORMAT_VERSION,
            counts: self.engine.index_counts().into(),
        };
        Ok(stats.into_js()?)
    }

    fn limit(limit: f64) -> Result<usize, JsError> {
        if !(0.0..=f64::from(u32::MAX)).contains(&limit) || limit.fract() != 0.0 {
            return Err(JsError::new(
                "limit must be an integer from 0 through 4294967295",
            ));
        }
        Ok(limit as usize)
    }
}
