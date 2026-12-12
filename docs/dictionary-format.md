# WordNet storage and search

Plain Translate uses the published Open English WordNet 2025 [WNDB files](https://wordnet.princeton.edu/documentation/wndb5wn). The files live in `assets/wordnet-2025` for a source build and `/app/share/local-translate/wordnet-2025` for Flatpak.

## Opening the dictionary

The first visit to Dictionary starts one background thread. It validates each data file in a sequential pass using a bounded reader. This still reads the data once. It keeps the file open and saves the record boundaries as 32-bit offsets. It also parses each part-of-speech index once into a string of lemmas, rows that locate their text and sense lists, and a flat array of record IDs in WordNet order. The original index strings and data lines can then be dropped.

The worker sleeps on a bounded channel between searches. The UI can have one outstanding lookup. If a user keeps typing, the editor holds the latest query. The UI discards superseded results before displaying anything and reuses the current result on redraw. The worker requests a repaint when its reply is available.

## Lookup and limits

- The UI accepts dictionary queries up to 512 UTF-8 bytes. Normalized lowercase ASCII keys can borrow the input. Phrases accept underscores or Unicode whitespace. Other keys use Unicode lowercase conversion.
- The first UTF-8 byte narrows the binary search in each sorted index. Up to eight unique suggestions are merged in lexical order.
- Lookups preserve exact matches, exception forms, [Morphy suffix rules](https://wordnet.princeton.edu/documentation/morphy7wn) and part-of-speech order. Each matching record is read with safe positional file I/O. Synonyms, applicable lexical or semantic antonyms, glosses and examples come from the original records.
- Each part allows up to 200,000 rows and 200,000 records. Files are limited to 32 MiB, individual records to 64 KiB, and a lookup to 256 senses and 512 KiB of record reads including linked antonyms. The exception tables allow 8,192 lines per part, 512 bytes per line and 16 bases per form. Bounds cover the pinned files with room to spare.
- The loader checks UTF-8, index order, counts and offsets. On lookup it validates the record header, part of speech, members and followed pointers. Cache entries own the results because the two read buffers are reused. The cache holds up to 16 queries representing at most 512 KiB of source records in total. The byte budget excludes allocator and collection overhead.

See [dictionary performance](dictionary-performance.md) for timings, memory and equivalence checks.
