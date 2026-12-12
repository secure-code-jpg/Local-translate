# Desktop security scope

The Flatpak grants Wayland and DRI for the desktop. It bundles the CPU translation engine, language data and WordNet. It has no network permission. The preparation and staging scripts verify SHA-256 digests for the Firefox models and runtime. Source builds require a trusted checkout and prepared asset directory.

A Rust worker launches the packaged Node.js executable and a fixed Bergamot helper with language codes from the built-in registry. Source text travels over a private socket. Requests accept up to 20,000 UTF-8 bytes, sent in segments of at most 2,048 bytes. The worker limits responses to 32 KiB per segment and 128 KiB per request. A timeout, cancellation during inference or invalid response discards the helper. Four successful results are kept in memory.

The helper runs with the same sandbox permissions as the desktop. Translations can contain errors, particularly when translated through English.
