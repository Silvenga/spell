use spell_text::LookupKey;
use std::array;

pub struct OsaDistance {
    query: Vec<char>,
    rows: [Vec<usize>; 3],
}

impl OsaDistance {
    pub fn new(query: &LookupKey) -> Self {
        let query: Vec<_> = query.as_str().chars().collect();
        let rows = array::from_fn(|_| vec![0; query.len() + 1]);
        Self { query, rows }
    }

    pub fn within(&mut self, word: &str, radius: usize) -> Option<usize> {
        if self.query.len().abs_diff(word.chars().count()) > radius {
            return None;
        }
        let distance = self.distance(word);
        (distance <= radius).then_some(distance)
    }

    pub fn distance(&mut self, word: &str) -> usize {
        for (column, cell) in self.rows[1].iter_mut().enumerate() {
            *cell = column;
        }
        let mut previous_char = None;
        for (row, character) in word.chars().enumerate() {
            let [two_back, previous, current] = &mut self.rows;
            current[0] = row + 1;
            for (column, &query_char) in self.query.iter().enumerate() {
                let substitution = previous[column] + usize::from(character != query_char);
                let insertion_or_deletion = current[column].min(previous[column + 1]) + 1;
                let mut cost = substitution.min(insertion_or_deletion);
                if column > 0
                    && previous_char == Some(query_char)
                    && character == self.query[column - 1]
                {
                    cost = cost.min(two_back[column - 1] + 1);
                }
                current[column + 1] = cost;
            }
            self.rows.rotate_left(1);
            previous_char = Some(character);
        }
        self.rows[1][self.query.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_comparing_whole_words_then_distance_should_count_restricted_transpositions() {
        for (query, word, expected) in [
            ("teh", "the", 1),
            ("CA", "abc", 3),
            ("R\u{e9}sum\u{e9}", "resume", 0),
            ("desern", "discern", 2),
            ("Syncorized", "synchronized", 3),
            ("mistory", "mystery", 2),
            ("heigharchy", "hierarchy", 3),
            ("", "\u{f8}", 1),
        ] {
            let mut osa = OsaDistance::new(&LookupKey::new(query));

            let distance = osa.distance(word);

            assert_eq!(distance, expected, "{query} -> {word}");
        }
    }

    #[test]
    fn when_reusing_rows_then_each_comparison_should_start_with_an_empty_word() {
        let mut osa = OsaDistance::new(&LookupKey::new("c\u{f8}t"));

        let distances = ["cot", "", "ct\u{f8}", "c\u{f8}t"].map(|word| osa.distance(word));

        assert_eq!(distances, [1, 3, 1, 0]);
    }
}
