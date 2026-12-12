#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."
cache=.cache/spell-gen
mkdir -p "$cache"
work=$(mktemp -d "$cache/.prepare.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

download() {
    local url=$1 checksum=$2 archive="$work/${1##*/}"
    curl --fail --location --show-error --silent --output "$archive" "$url"
    printf '%s  %s\n' "$checksum" "$archive" | sha256sum --check
}

esdb=wordlist-en_US-2026.02.25.zip
download "https://downloads.sourceforge.net/project/wordlist/speller/2026.02.25/$esdb" \
    caeb6ee8a38e98ccbd6e5c717889a1bab68073dcba8a9c0ca6570641926913e9
unzip -p "$work/$esdb" en_US.txt > "$work/en_US.txt"
unzip -p "$work/$esdb" README_en_US.txt > "$work/README_en_US.txt"

leipzig=https://downloads.wortschatz-leipzig.de/corpora
download "$leipzig/eng_wikipedia_2016_100K.tar.gz" \
    04aa301072a612e0368f1a0abe5f6b011ab03df84961c29b80bd126883a5a6f0
download "$leipzig/eng_wikipedia_2016_300K.tar.gz" \
    e5ddb839d17b9860849749a486bf3ce3134de25eed9659e2e842c02e34133d72

for corpus in eng_wikipedia_2016_100K eng_wikipedia_2016_300K; do
    tar -xOzf "$work/$corpus.tar.gz" "$corpus/$corpus-sentences.txt" > "$work/$corpus-sentences.txt"
done

cp crates/spell-gen/data/{spelling-pairs.tsv,SOURCES.md} "$work/"
mv "$work"/*.txt "$work/spelling-pairs.tsv" "$work/SOURCES.md" "$cache/"
