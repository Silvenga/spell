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
pub struct DatabaseStats<'a> {
    version: u32,
    language: &'a str,
    #[serde(rename = "decodedBytes")]
    decoded_bytes: IndexSizes,
    sources: Vec<(&'static str, Vec<DatabaseSource<'a>>)>,
    counts: Vec<(&'static str, usize)>,
}

#[derive(Serialize, Tsify)]
pub struct IndexSizes {
    lexicon: usize,
    correction: usize,
    completion: usize,
}

#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseSource<'a> {
    name: &'a str,
    purpose: &'a str,
    version: &'a str,
    url: &'a str,
    attribution: &'a str,
    license: &'a str,
    license_url: &'a str,
    revisions: &'a [String],
}

impl<'a> From<&'a spell::Source> for DatabaseSource<'a> {
    fn from(source: &'a spell::Source) -> Self {
        Self {
            name: &source.name,
            purpose: &source.purpose,
            version: &source.version,
            url: &source.url,
            attribution: &source.attribution,
            license: &source.license,
            license_url: &source.license_url,
            revisions: &source.revisions,
        }
    }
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

    pub fn statistics(&self) -> Result<<DatabaseStats<'static> as Tsify>::JsType, JsError> {
        let [lexicon, correction, completion] = self.engine.index_decoded_bytes();
        let stats = DatabaseStats {
            version: spell::Engine::FORMAT_VERSION,
            language: self.engine.language(),
            decoded_bytes: IndexSizes {
                lexicon,
                correction,
                completion,
            },
            sources: self
                .engine
                .index_sources()
                .into_iter()
                .map(|(kind, sources)| (kind, sources.iter().map(DatabaseSource::from).collect()))
                .collect(),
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
