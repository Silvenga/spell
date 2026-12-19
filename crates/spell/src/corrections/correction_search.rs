use super::{Candidate, Channel, Distances, OsaDistance};
use crate::query::Query;
use spell_db::{CorrectionIndex, EditSearch, LexicalId, Lexicon, PhoneticCodes};
use spell_text::LookupKey;
use std::collections::{BTreeMap, BTreeSet};

pub struct CorrectionSearch<'a> {
    lexicon: &'a Lexicon,
    index: &'a CorrectionIndex,
    query: &'a LookupKey,
    osa: OsaDistance,
    codes: PhoneticCodes,
}

impl<'a> CorrectionSearch<'a> {
    pub fn new(lexicon: &'a Lexicon, index: &'a CorrectionIndex, query: &'a Query<'_>) -> Self {
        let query = query.active();
        Self {
            lexicon,
            index,
            query,
            osa: OsaDistance::new(query),
            codes: PhoneticCodes::for_query(query),
        }
    }

    pub fn rank(&mut self) -> Vec<Candidate> {
        if self.query.as_str().is_empty() {
            return Vec::new();
        }
        let mut ranked: Vec<_> = self.candidates().into_values().collect();
        ranked.sort_unstable_by_key(Candidate::rank_key);
        ranked
    }

    pub fn merge_prefixes(&mut self, candidates: &mut Vec<Candidate>) {
        let mut prefixes = self.fuzzy_prefixes();
        // Conventional candidates already carry both distances and all their source evidence.
        for candidate in candidates.iter() {
            prefixes.remove(&candidate.id);
        }
        candidates.extend(
            prefixes
                .into_iter()
                .map(|(id, distances)| self.candidate(id, Some(distances))),
        );
    }

    pub fn score(&self, candidates: &mut [Candidate]) {
        let Some(mut channel) = self
            .index
            .edit_model()
            .and_then(|model| Channel::new(model, self.query.as_str()))
        else {
            return;
        };
        for candidate in candidates {
            let word = self
                .lexicon
                .word(candidate.id)
                .expect("validated correction posting");
            candidate.channel = channel.score(word, candidate.frequency);
        }
    }

    fn fuzzy_prefixes(&mut self) -> BTreeMap<LexicalId, Distances> {
        let mut distances = BTreeMap::new();
        self.measure_prefixes(EditSearch::FuzzyPrefix, &mut distances);
        let radius = if self.query.as_str().chars().count() >= 7
            && !distances.values().any(|distance| distance.prefix <= 1)
        {
            self.measure_prefixes(EditSearch::WidenedFuzzyPrefix, &mut distances);
            3
        } else {
            1
        };
        distances.retain(|_, distance| distance.prefix <= radius);
        distances
    }

    fn measure_prefixes(
        &mut self,
        search: EditSearch,
        distances: &mut BTreeMap<LexicalId, Distances>,
    ) {
        for id in self.index.edit_postings(self.query, search) {
            distances.entry(id).or_insert_with(|| {
                let word = self.lexicon.word(id).expect("validated edit posting");
                self.osa.measure(word)
            });
        }
    }

    fn candidates(&mut self) -> BTreeMap<LexicalId, Candidate> {
        let mut candidates = self.verified_edits();
        for id in self.index.phonetic_postings(self.codes) {
            candidates
                .entry(id)
                .or_insert_with(|| self.candidate(id, None));
        }
        for id in self.index.misspelling_targets(self.query) {
            candidates
                .entry(id)
                .or_insert_with(|| self.candidate(id, None))
                .mapped = true;
        }
        candidates
    }

    fn verified_edits(&mut self) -> BTreeMap<LexicalId, Candidate> {
        let mut edits = BTreeMap::new();
        for (search, radius) in [
            (EditSearch::Correction, 2),
            (EditSearch::WidenedCorrection, 3),
        ] {
            let ids: BTreeSet<_> = self.index.edit_postings(self.query, search).collect();
            for id in ids {
                let word = self.lexicon.word(id).expect("validated edit posting");
                if let Some(distances) = self.osa.within(word, radius) {
                    let mut candidate = self.candidate(id, Some(distances));
                    candidate.verified_edit = true;
                    edits.insert(id, candidate);
                }
            }
            if !edits.is_empty() {
                break;
            }
        }
        edits
    }

    fn candidate(&mut self, id: LexicalId, measured: Option<Distances>) -> Candidate {
        let distances = measured.unwrap_or_else(|| {
            let word = self.lexicon.word(id).expect("validated correction posting");
            self.osa.measure(word)
        });
        let codes = self
            .index
            .phonetic_codes(id)
            .expect("validated phonetic ID");
        Candidate {
            id,
            distances,
            frequency: self.lexicon.frequency(id).expect("validated lexical ID"),
            verified_edit: false,
            shared_sound: self.codes.shares_sound(codes),
            mapped: false,
            channel: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::corrections::{Candidate, CorrectionSearch, Distances, Fixture};
    use crate::query::Query;
    use spell_db::EditSearch;
    use spell_text::LookupKey;

    #[test]
    fn when_a_suffix_is_untyped_then_prefix_search_should_keep_each_match_once() {
        let (lexicon, index) =
            Fixture::new([("flights", 1), ("flight", 2), ("hierarchy", 3)], []).open();
        for (input, expected) in [
            ("fli", &[][..]),
            ("flix", &[("flight", 3, 1), ("flights", 4, 1)]),
            ("time of fligt", &[("flight", 1, 1), ("flights", 2, 1)]),
            ("hier", &[("hierarchy", 5, 0)]),
            ("flghtø", &[]),
            ("heigha", &[]),
            ("heighar", &[("hierarchy", 6, 3)]),
        ] {
            let query = Query::parse(input).unwrap();

            let matches = CorrectionSearch::new(&lexicon, &index, &query).fuzzy_prefixes();

            let words: Vec<_> = matches
                .into_iter()
                .map(|(id, distances)| {
                    (lexicon.word(id).unwrap(), distances.full, distances.prefix)
                })
                .collect();
            assert_eq!(words, expected, "{input}");
        }
    }

    #[test]
    fn when_only_a_whole_word_hit_verifies_then_prefix_search_should_still_widen() {
        let (lexicon, index) = Fixture::new([("flights", 1)], []).open();
        let query = Query::parse("flghits").unwrap();
        let id = lexicon.id(&LookupKey::new("flights")).unwrap();
        let mut search = CorrectionSearch::new(&lexicon, &index, &query);
        assert!(
            index
                .edit_postings(query.active(), EditSearch::FuzzyPrefix)
                .any(|hit| hit == id)
        );

        let corrections = search.rank();
        let prefixes = search.fuzzy_prefixes();

        assert!(corrections[0].verified_edit);
        assert_eq!(prefixes[&id], Distances { full: 2, prefix: 2 });
    }

    #[test]
    fn when_a_prefix_is_within_one_edit_then_search_should_skip_wider_matches() {
        let (lexicon, index) = Fixture::new([("flight", 1), ("light", 2)], []).open();
        let query = Query::parse("flights").unwrap();
        let flight = lexicon.id(&LookupKey::new("flight")).unwrap();

        let matches = CorrectionSearch::new(&lexicon, &index, &query).fuzzy_prefixes();

        assert!(matches.keys().copied().eq([flight]));
    }

    #[test]
    fn when_an_edit_survives_then_sound_should_recover_a_rejected_hit_without_widening() {
        let fixture = Fixture::new([("sanforized", 1), ("synchronized", 2)], []);
        let (lexicon, index) = fixture.open();
        let query = Query::parse("Syncorized").unwrap();
        let sanforized = lexicon.id(&LookupKey::new("sanforized")).unwrap();
        let synchronized = lexicon.id(&LookupKey::new("synchronized")).unwrap();

        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].id, sanforized);
        assert!(candidates[0].verified_edit);
        assert_eq!(candidates[0].distances.full, 2);
        assert_eq!(
            candidates[1],
            Candidate {
                id: synchronized,
                distances: Distances { full: 3, prefix: 3 },
                frequency: 2,
                verified_edit: false,
                shared_sound: true,
                mapped: false,
                channel: None,
            }
        );
    }

    #[test]
    fn when_both_phonetic_codes_match_then_each_word_should_rank_once() {
        let fixture = Fixture::new([("synchronized", 1), ("synchronization", 2)], []);
        let (lexicon, index) = fixture.open();
        let query = Query::parse("synchronized").unwrap();

        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

        assert_eq!(candidates.len(), 2);
        assert_ne!(candidates[0].id, candidates[1].id);
        assert!(candidates.iter().all(|candidate| candidate.shared_sound));
        assert!(candidates[0].verified_edit);
        assert!(!candidates[1].verified_edit);
    }

    #[test]
    fn when_no_edit_survives_then_widening_should_reconsider_rejected_postings() {
        let fixture = Fixture::new([("synchronized", 2), ("hierarchy", 1)], []);
        let (lexicon, index) = fixture.open();
        for (input, target) in [("Syncorized", "synchronized"), ("heigharchy", "hierarchy")] {
            let query = Query::parse(input).unwrap();
            let id = lexicon.id(&LookupKey::new(target)).unwrap();

            let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

            assert_eq!(candidates[0].id, id);
            assert!(candidates[0].verified_edit);
            assert_eq!(candidates[0].distances.full, 3);
        }
    }

    #[test]
    fn when_edit_probes_overlap_then_ranking_should_keep_each_word_once_in_distance_order() {
        let fixture = Fixture::new(
            [
                ("desert", 1),
                ("discern", 10),
                ("history", 1),
                ("mystery", 10),
            ],
            [],
        );
        let (lexicon, index) = fixture.open();

        for (input, expected) in [
            ("desern", [("desert", 1), ("discern", 2)]),
            ("some mistory", [("history", 1), ("mystery", 2)]),
        ] {
            let query = Query::parse(input).unwrap();

            let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

            let words: Vec<_> = candidates
                .iter()
                .map(|candidate| {
                    (
                        lexicon.word(candidate.id).unwrap(),
                        candidate.distances.full,
                    )
                })
                .collect();
            assert_eq!(words, expected);
        }
    }

    #[test]
    fn when_mappings_overlap_then_candidates_should_preserve_all_evidence_and_rivals() {
        let fixture = Fixture::new(
            [("file", 0), ("field", 2), ("fuel", 10)],
            [("fiel", "field"), ("fiel", "file")],
        );
        let (lexicon, index) = fixture.open();
        let query = Query::parse("fiel").unwrap();
        let [file, field, fuel] =
            ["file", "field", "fuel"].map(|word| lexicon.id(&LookupKey::new(word)).unwrap());

        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

        assert_eq!(candidates.len(), 3);
        assert_eq!(
            candidates[0],
            Candidate {
                id: file,
                distances: Distances { full: 1, prefix: 1 },
                frequency: 0,
                verified_edit: true,
                shared_sound: true,
                mapped: true,
                channel: None,
            }
        );
        assert_eq!(candidates[1].id, field);
        assert!(candidates[1].mapped);
        assert!(!candidates[1].shared_sound);
        assert_eq!(candidates[2].id, fuel);
        assert!(!candidates[2].mapped);
    }

    #[test]
    fn when_a_query_remains_non_ascii_then_edits_and_distant_mappings_should_still_work() {
        let fixture = Fixture::new([("cot", 1), ("cottage", 2)], [("c\u{f8}t", "cottage")]);
        let (lexicon, index) = fixture.open();
        let query = Query::parse("c\u{f8}t").unwrap();
        let cot = lexicon.id(&LookupKey::new("cot")).unwrap();
        let cottage = lexicon.id(&LookupKey::new("cottage")).unwrap();

        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

        assert_eq!(candidates[0].id, cottage);
        assert!(candidates[0].mapped);
        assert!(!candidates[0].verified_edit);
        assert_eq!(candidates[0].distances.full, 5);
        assert_eq!(candidates[1].id, cot);
        assert!(candidates[1].verified_edit);
        assert!(candidates.iter().all(|candidate| !candidate.shared_sound));
    }

    #[test]
    fn when_an_exact_match_has_rivals_then_frequency_and_id_should_resolve_ties() {
        let fixture = Fixture::new([("rat", 9), ("mat", 1), ("cat", 0), ("bat", 1)], []);
        let (lexicon, index) = fixture.open();
        let query = Query::parse("cat").unwrap();

        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

        let words: Vec<_> = candidates
            .iter()
            .map(|candidate| lexicon.word(candidate.id).unwrap())
            .collect();
        assert_eq!(words, ["cat", "rat", "bat", "mat"]);
        assert_eq!(candidates[0].distances.full, 0);
    }

    #[test]
    fn when_the_active_word_is_empty_or_unmatched_then_correction_should_return_no_candidates() {
        let fixture = Fixture::new([("a", 1)], []);
        let (lexicon, index) = fixture.open();
        for input in ["time of ", "quorvex", "quorvexx"] {
            let query = Query::parse(input).unwrap();

            let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

            assert!(candidates.is_empty());
        }
    }
}
