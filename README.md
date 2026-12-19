# spell

Spell is an experimental, context-aware, spell checking engine, written in Rust. The project's goal is to provide a "search engine" level of spell correction, but completely local.

Or... I spell so bad that traditional spell check gives up, so I made this for myself.

Spell is a Rust library, a harness to build precomputed indexes, and a offline PWA where the engine runs under WASM. The engine is designed to be fast, providing realtime suggestions at 60hz.

## Demo

See it in action: [Demo](https://spell.service.garland.silvenga.com/) (or with [Nerd Mode enabled](https://spell.service.garland.silvenga.com/#nerd)).

![Screenshot](./docs/screenshot-light.webp)

## Internals

The engine combines several classical natural language processing techniques:

- Symmetric Delete: An approach adapted from [SymSpell](https://github.com/wolfgarbe/SymSpell),  the engine uses precomputed deletion variants of dictionary words to aid in reducing the search space for corrections.
- Double Metaphone: A [modified phonetic encoding algorithm](https://en.wikipedia.org/wiki/Metaphone#Double_Metaphone), created by Lawrence Philips (2000), that is used to index words by how they sound. Double refers to an extension that produces primary and in many cases, secondary variants of each dictionary word to improve handling of more edge-cases found in English.
- Known Misspellings: A curated dictionary from Wikipedia contributors of common misspellings and their correct spelling mapping - basically a lookup table.
- Optimal String Alignment (OSA): A [restricted form of Damerau-Levenshtein distance](https://en.wikipedia.org/wiki/Damerau–Levenshtein_distance#Optimal_string_alignment_distance), the engine uses OSA to calculate both the whole-word and prefix distance (to support misspelled and partially completed words). It supports insertions, deletions, substitutions, and adjacent transposition.
- Noisy-Channel: An approach adapted from [Kernighan, Church, and Gale (1990)](https://aclanthology.org/C90-2036/), the engine uses a statistical model trained on Wikipedia's list of common misspellings and character frequencies derived from the Leipzig Corpora Collection to estimate the likelihood of a given word being misspelled in a particular way.

The engine is designed to be context-aware, using up to two preceding words (bigrams and trigrams) to improve ranking, while providing autocomplete-like functionality.

| Input | First suggestion | Reason |
| --- | --- | --- |
| f | for | Global frequency |
| of f | of four | One-word context |
| time of f | time of flight | Two-word context |
| time of fligt | time of flight | Contextual correction |
| mistory | history | Learned correction |
| medical mistory | medical history | Phrase context |
| murder mistory | murder mystery | Phrase context |
| at eigth | at eight | Ambiguous dictionary entry |
| the eigth | the eighth | Ambiguous dictionary entry |
| syncorized | synchronized | Learned and phonetic evidence |
| heigharchy | hierarchy | Multi-edit correction |

`murder mistory` is an interesting one, classic correction engines will typically recommend `history`, like Firefox's spell check engine. `history` is one edit away from `mistory` and occurs more frequently in English. With context, the recommendation becomes `mystery` - `murder history` is much less likely to occur compared to `murder mystery`.

## Sources

While this code has been released under the MIT license, some inputs are independently licensed under CC BY-SA 4.0. See [SOURCES](./crates/spell-gen/data/SOURCES.md) or the produced indexes for the full list of contributing sources and their copyright.
