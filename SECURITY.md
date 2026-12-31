# Desktop security scope

The Flatpak grants Wayland for the desktop. CPU rendering uses shared-memory buffers and does not require access to GPU device nodes. It bundles the CPU translation engine, language data and WordNet. It has no network permission. The preparation and staging scripts verify SHA-256 digests for the Firefox models and runtime. Source builds require a trusted checkout and prepared asset directory.

A Rust worker launches the packaged Node.js executable and a fixed Bergamot helper with language codes from the built-in registry. Source text travels over a private socket. Each request frame carries two fixed two-letter language codes, followed by the UTF-8 segment and a NUL terminator. The helper validates the codes before resolving model paths and loads at most two models in its lifetime. Only one segment is in flight. Requests accept up to 20,000 UTF-8 bytes, sent in segments of at most 2,048 bytes. The worker limits responses to 32 KiB per segment and 128 KiB per request. Stop shuts down the socket for the active exchange. A timeout, cancellation during inference or invalid response discards the helper. Four successful results are kept in memory.

File import and export use the desktop file chooser. The Flatpak has no blanket filesystem permission. The app checks opened file descriptors, rejects final symlinks and non-regular files, and refuses to export to files with multiple hard links. Imports accept up to 20,000 bytes of UTF-8 text plus an optional UTF-8 byte order mark.

Language detection and spelling suggestions run locally. Dictionary navigation history stays in memory. Clearing the translation cache drops reusable results and sections. It does not erase displayed text, undo history, clipboard contents or exported files.

The helper runs with the same sandbox permissions as the desktop. Translations can contain errors, particularly when translated through English.
