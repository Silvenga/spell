mod database;
mod fixture;
mod latency;
mod quality;

use database::Database;
use fixture::Fixture;
use latency::Latency;
use quality::Quality;
use spell::Engine;
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn Error>> {
    let benchmark = env::args_os().any(|arg| arg == "--bench");
    let database = env::var_os("SPELL_DB");
    let cases = env::var_os("SPELL_CASES");
    let text;
    let mut workloads = BTreeMap::<_, Vec<_>>::new();
    let (engine, passes) = if !benchmark || (database.is_none() && cases.is_none()) {
        let [lexicon, correction, completion] = Fixture::build()?;
        let engine = if benchmark {
            Database::open(lexicon, correction, completion, None)?
        } else {
            Engine::new(lexicon, correction, completion)?
        };
        for &(label, input, expected, rank) in Fixture::CASES {
            let all = engine.suggest(input, usize::MAX);
            let actual = all.suggestions().iter().position(|s| s.text() == expected);
            assert_eq!(actual.map(|i| i + 1), rank, "{input} -> {expected}");
            let five = engine.suggest(input, 5);
            let bounded = five.suggestions().iter().position(|s| s.text() == expected);
            assert_eq!(bounded, actual.filter(|i| *i < 5), "{input} -> {expected}");
            workloads.entry(label).or_default().push((input, expected));
        }
        if !benchmark {
            return Ok(());
        }
        (engine, 100)
    } else {
        let (Some(database), Some(cases)) = (database, cases) else {
            return Err(
                "Set both SPELL_DB and SPELL_CASES to benchmark an external database".into(),
            );
        };
        let engine = Database::load(database.into())?;
        text = fs::read_to_string(cases)?;
        for line in text.lines() {
            let mut fields = line.split('\t');
            let (Some(label), Some(input), Some(expected), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err(format!("Expected workload, input and replacement: {line}").into());
            };
            workloads.entry(label).or_default().push((input, expected));
        }
        if workloads.is_empty() {
            return Err("No cases to evaluate".into());
        }
        (engine, 5)
    };
    for (label, cases) in &workloads {
        let latency = Latency::measure(&engine, cases, passes);
        writeln!(
            io::stdout(),
            "{label}: p50={:.2?} p95={:.2?}",
            latency.median,
            latency.p95
        )?;
    }
    for (label, cases) in workloads {
        let detail = matches!(label, "seeds" | "examples");
        let mut quality = Quality::default();
        for &(input, expected) in &cases {
            quality.evaluate(&engine, input, expected, detail)?;
        }
        quality.report(label)?;
    }
    Ok(())
}
