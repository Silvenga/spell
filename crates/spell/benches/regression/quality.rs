use spell::{Engine, Spelling, Suggestion};
use spell_text::Tokenizer;
use std::io::{self, Write};

#[derive(Default)]
pub struct Quality {
    total: usize,
    outside: usize,
    retrieved: usize,
    first: usize,
    top_five: usize,
}

impl Quality {
    pub fn evaluate(
        &mut self,
        engine: &Engine,
        input: &str,
        expected: &str,
        detail: bool,
    ) -> io::Result<()> {
        let all = engine.suggest(input, usize::MAX);
        let suggestions = all.suggestions();
        let five = engine.suggest(input, 5);
        assert_eq!(
            five.suggestions(),
            &suggestions[..suggestions.len().min(5)],
            "{input}"
        );
        let rank = suggestions
            .iter()
            .position(|s| s.text() == expected)
            .map(|i| i + 1);
        self.total += 1;
        if let Some(rank) = rank {
            self.retrieved += 1;
            self.first += usize::from(rank == 1);
            self.top_five += usize::from(rank <= 5);
        } else {
            // ETS includes hyphenated targets. Spelling alone checks only the last token.
            let word = expected.rsplit_once(' ').map_or(expected, |(_, word)| word);
            let single = Tokenizer::new(word)
                .next()
                .is_some_and(|t| t.range() == (0..word.len()));
            if !single || engine.suggest(word, 0).spelling() != Spelling::Known {
                self.outside += 1;
            }
        }
        if detail {
            let rank = rank.map_or_else(|| "absent".to_owned(), |r| r.to_string());
            writeln!(
                io::stdout(),
                "{input} -> {expected}: {rank}/{} {:?}",
                suggestions.len(),
                five.suggestions()
                    .iter()
                    .map(Suggestion::text)
                    .collect::<Vec<_>>()
            )?;
        }
        Ok(())
    }

    pub fn report(&self, label: &str) -> io::Result<()> {
        let rate = |count| format!("{count} ({:.2}%)", 100.0 * count as f64 / self.total as f64);
        let missed = self.total - self.outside - self.retrieved;
        let below = self.retrieved - self.top_five;
        writeln!(
            io::stdout(),
            "{label}: n={} retrieved={} first={} top5={} oov={} missed={missed} below5={below}",
            self.total,
            rate(self.retrieved),
            rate(self.first),
            rate(self.top_five),
            self.outside,
        )
    }
}
