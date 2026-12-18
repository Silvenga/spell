# English Data Sources and Redistribution

Distribute this notice, `README_en_US.txt`, and `spelling-pairs.tsv` with the English data, including copies embedded in an application. The data licenses apply separately from the spell library. Distribute aggregate corpus counts only. The cached sentence files contain original prose.

## Spelling Inventory

The [English Speller Database US English word list](https://downloads.sourceforge.net/project/wordlist/speller/2026.02.25/wordlist-en_US-2026.02.25.zip) is the size 60 plain list from release 2026.02.25. The export strips accents. Spell lowercases the entries, normalizes apostrophes and accents, merges identical keys, and sorts them.

Copyright 2000-2026 by Kevin Atkinson. The [upstream permission notice](https://github.com/en-wl/wordlist-diff/blob/71d7dd07676edb60ade43552e10b41314b7e9287/Copyright) permits use, copying, modification, distribution, and sale of generated word lists. Retain the copyright on copies and the copyright and permission notice in supporting documentation. The original `README_en_US.txt` contains the full notice and credits, including Alan Beale for 12dicts and ENABLE2K.

## Word and Phrase Counts

English Wikipedia contributors supplied the text for the [Leipzig Corpora Collection](https://wortschatz-leipzig.de/en/download/) English Wikipedia 2016 samples. Under the [downloadable corpora terms](https://wortschatz-leipzig.de/en/usage), the downloads and the derived counts are licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Retain credit, notices, and the license link, and indicate changes.

Spell normalizes and tokenizes each sentence separately. It counts words in the [100K sample](https://downloads.wortschatz-leipzig.de/corpora/eng_wikipedia_2016_100K.tar.gz). In the [300K sample](https://downloads.wortschatz-leipzig.de/corpora/eng_wikipedia_2016_300K.tar.gz), it counts overlapping sequences of two and three whitespace-separated words that end in an inventory word.

D. Goldhahn, T. Eckart, and U. Quasthoff. [Building Large Monolingual Dictionaries at the Leipzig Corpora Collection: From 100 to 200 Languages](https://aclanthology.org/L12-1154/). LREC, 2012.

## Curated Spelling Corrections

Credit: English Wikipedia contributors, [Lists of common misspellings](https://en.wikipedia.org/wiki/Wikipedia:Lists_of_common_misspellings) and [For machines](https://en.wikipedia.org/wiki/Wikipedia:Lists_of_common_misspellings/For_machines). Each row of `spelling-pairs.tsv` gives a page revision ID, an input, and a possible correction, separated by tabs. Append the ID to `https://en.wikipedia.org/wiki/Special:PermanentLink/` to view the source page and its contributor history. The correction index also includes these links.

Spell extracts active entries, removes markup, normalizes spelling and case, and merges duplicate pairs. It excludes recognized input words, unsupported forms, selected false positives, and corrections outside the English inventory. A spelling can have several possible corrections. For duplicates, Spell credits the alphabetical list first.

Under the [Wikimedia licensing terms](https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use#7._Licensing_of_Content), the extract and adapted pairs are licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Retain attribution, the license link, and the change notice. Share adaptations under the same terms without additional restrictions.

Normal builds use the checked-in extract. To reproduce it from the pinned revisions, run `crates/spell-gen/prepare.sh` from the repository root, then `pnpm generate:spelling-pairs`. Compare `target/spelling-pairs.tsv` with `crates/spell-gen/data/spelling-pairs.tsv` before replacing the snapshot. After replacing it, rerun `crates/spell-gen/prepare.sh` to refresh the generator cache.
