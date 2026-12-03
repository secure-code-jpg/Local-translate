# Security scope

The feasibility probe runs fixed sample sentences against locally prepared Hy-MT2 OpenVINO IR files. It accepts a developer-provided model directory and resolves the pinned OpenVINO libraries through the prepared process library path. Use artifacts acquired and verified according to the probe instructions. Only synthetic fixture output is printed.

Protocol and library handling rely on OpenVINO and its official safe Rust wrappers. The probe crate forbids unsafe code. It selects only `CPU` and `GPU.0`, uses bounded decoding, and uses OpenVINO cancellation at a streaming callback. Cancellation can take until the native runtime calls back. The model may emit incorrect translations or follow instructions embedded in input.

The feasibility manifest requests Wayland and DRI. Installed sandbox testing, offline traffic observation and the final application's security review remain open.
