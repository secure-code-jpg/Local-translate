# WordNet storage

The Dictionary tab uses the published Open English WordNet 2025 WNDB files. The lemma indexes are sorted by part of speech. Index entries point to synsets by byte offset in the corresponding data files. The runtime keeps the input read-only in memory and builds a list of index line offsets for binary search. The source data, format and sense order come from WordNet. [WNDB reference](https://wordnet.princeton.edu/documentation/wndb5wn)

Lookups normalize case and allow spaces or underscores in phrases. The app checks exact entries and uses the published exception lists and Morphy suffix rules for inflected forms. Synonyms come from the members of each sense, and antonyms come from its applicable lexical or semantic pointers. Examples come from the quoted portions of the original WNDB gloss. [Morphy reference](https://wordnet.princeton.edu/documentation/morphy7wn)

The loader bounds file sizes and checks UTF-8, index ordering, record counts and offsets. Lookups validate synset records and the antonym pointers they follow. Data is loaded on a background thread when the Dictionary tab is first opened. The desktop build reads assets/wordnet-2025 relative to its working directory. Flatpak uses /app/share/local-translate/wordnet-2025.
