# Local Translate

Local Translate is an offline Linux translation and English dictionary project. The desktop foundation provides a Wayland window, Translator and Dictionary tabs, and searchable language controls. Translation and dictionary lookup still need integration.

The hardware probe runs the real Tencent Hy-MT2-1.8B model through OpenVINO. CPU inference passed in the installed feasibility Flatpak. Intel GPU inference remains pending on compatible hardware.

Build the desktop foundation with `cargo build --locked` from the repository root. Start it with `cargo run --locked` from a Wayland session with a hardware Vulkan adapter.

- [Original specification](docs/implementation-specification.md)
- [Implementation status](docs/implementation-status.md)
- [Build and run the hardware probe](feasibility/README.md)
- [Dependency report](docs/dependencies.md)
- [Model provenance](docs/model-provenance.md)
- [Measured results](docs/benchmarks.md)
- [Security scope](SECURITY.md) and [third-party notices](THIRD_PARTY_NOTICES.md)
