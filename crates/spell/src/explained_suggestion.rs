use crate::Suggestion;
use crate::anchor::Anchor;
use crate::completion::Tier;
use crate::corrections::{Candidate, ChannelScore};
use crate::suggestion_ranking::Selection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainedSuggestion {
    suggestion: Suggestion,
    metadata: Vec<(&'static str, String)>,
}

impl ExplainedSuggestion {
    /// The same full replacement returned by `Engine::suggest`.
    pub fn text(&self) -> &str {
        self.suggestion.text()
    }

    pub fn word(&self) -> &str {
        self.suggestion.word()
    }

    /// Ordered display labels and values for the ranking that selected this result.
    /// These diagnostics can change as ranking evolves.
    pub fn metadata(&self) -> &[(&'static str, String)] {
        &self.metadata
    }

    pub(crate) fn new(suggestion: Suggestion, selection: Selection, anchor: &Anchor) -> Self {
        let mut explanation = Self {
            suggestion,
            metadata: Vec::new(),
        };
        match selection {
            Selection::Exact(candidate) => {
                explanation.add("Ranking", "Exact prefix");
                explanation.context(anchor, candidate.tier);
                explanation.add("Frequency", candidate.frequency);
            }
            Selection::Capped {
                candidate,
                tier,
                half_edits,
            } => {
                let method = if candidate.channel.is_some() {
                    "Contextual edit model"
                } else {
                    "Context-aware fuzzy"
                };
                explanation.add("Ranking", method);
                explanation.add("Mapped misspelling", candidate.mapped);
                explanation.add("Word distance", candidate.distances.full);
                explanation.add("Prefix distance", candidate.distances.prefix);
                if let Some(score) = candidate.channel {
                    if candidate.mapped {
                        explanation.add("Listed priority", "Phrase length, count, then score");
                    }
                    explanation.channel(score, Some(tier));
                } else {
                    explanation.add("Adjusted cost (half-edits)", half_edits);
                }
                explanation.context(anchor, tier);
                explanation.correction(&candidate);
            }
            Selection::Conventional(candidate) => {
                let method = if candidate.channel.is_some() {
                    "Whole-word edit model"
                } else {
                    "Conventional correction"
                };
                explanation.add("Ranking", method);
                explanation.add("Mapped misspelling", candidate.mapped);
                explanation.add("Word distance", candidate.distances.full);
                if let Some(score) = candidate.channel {
                    explanation.channel(score, None);
                }
                explanation.correction(&candidate);
            }
        }
        explanation
    }

    fn add(&mut self, label: &'static str, value: impl ToString) {
        self.metadata.push((label, value.to_string()));
    }

    fn context(&mut self, anchor: &Anchor, tier: Tier) {
        match (tier, anchor) {
            (Tier::Global, _) => self.add("Context", "Global"),
            (Tier::OneWord(count), Anchor::One(word) | Anchor::Two(_, word)) => {
                self.add("Context", word.as_str());
                self.add("Context count", count);
            }
            (Tier::TwoWords(count), Anchor::Two(first, second)) => {
                self.add("Context", format!("{} {}", first.as_str(), second.as_str()));
                self.add("Context count", count);
            }
            _ => unreachable!("context tier requires a matching query anchor"),
        }
    }

    fn correction(&mut self, candidate: &Candidate) {
        self.add("Shared sound", candidate.shared_sound);
        self.add("Frequency", candidate.frequency);
    }

    fn channel(&mut self, score: ChannelScore, tier: Option<Tier>) {
        self.add("Log frequency prior", format!("{:.3}", score.prior));
        self.add("Word score", format!("{:.3}", score.whole));
        if let Some(tier) = tier {
            if let Some(partial) = score.partial {
                self.add("Prefix score", format!("{partial:.3}"));
            }
            self.add("Context bonus", ChannelScore::bonus(tier));
            self.add("Contextual score", format!("{:.3}", score.contextual(tier)));
        }
    }
}
