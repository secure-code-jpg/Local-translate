# Local Translate

The current milestone is hardware feasibility for an offline Linux translator and English dictionary. The repository contains a Rust command-line probe for Tencent Hy-MT2-1.8B and a Flatpak manifest for running the probe on an Intel GPU. The desktop interface and dictionary are gated on the hardware results.

- [Original specification](docs/implementation-specification.md)
- [Implementation status](docs/implementation-status.md)
- [Build and run the hardware probe](feasibility/README.md)
- [Dependency report](docs/dependencies.md)
- [Model provenance](docs/model-provenance.md)
- [Measured results](docs/benchmarks.md)
- [Security scope](SECURITY.md) and [third-party notices](THIRD_PARTY_NOTICES.md)
