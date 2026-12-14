use spell::Engine;
use std::io::{self, Write};
use std::time::Instant;

pub struct Evaluator {
    engine: Engine,
    limit: usize,
}

impl Evaluator {
    pub fn new(engine: Engine, limit: usize) -> Self {
        Self { engine, limit }
    }

    pub fn evaluate(&self, input: &str, output: &mut impl Write) -> io::Result<()> {
        let start = Instant::now();
        let result = self.engine.explain(input, self.limit);
        let elapsed = start.elapsed();

        writeln!(output, "Spelling: {:?}", result.spelling())?;
        writeln!(output, "Elapsed: {elapsed:.2?}")?;
        for (index, suggestion) in result.suggestions().iter().enumerate() {
            writeln!(output, "{:>2}. {}", index + 1, suggestion.text())?;
            for (label, value) in suggestion.metadata() {
                writeln!(output, "    {label}: {value}")?;
            }
        }
        writeln!(output)
    }
}
