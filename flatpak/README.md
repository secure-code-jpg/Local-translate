# plain translate — Desktop Flatpak

The desktop bundle uses Freedesktop Platform and SDK 26.08. It includes Hy-MT2 INT4, the native OpenVINO libraries and Intel OpenCL driver, and the published Open English WordNet 2025 files. Its permissions are Wayland and DRI.

- `OCL_ICD_VENDORS=/app/etc/OpenCL/vendors` tells the OpenCL loader to use the bundled `intel.icd` registration for `/app/lib/libigdrcl.so`.
- `OPENVINO_TELEMETRY_OPTOUT=1` sets the OpenVINO Telemetry opt-out. The installed Flatpak also omits network access.

## Prepare the desktop build

Prepare the pinned model, OpenVINO archive and Intel driver directory using the feasibility instructions. Use the same verified model IR. The source checkout reads the model from assets/hy-mt2 and reads WordNet from assets/wordnet-2025. [Pinned build inputs](../feasibility/README.md#prepare-build-inputs)

~~~sh
tools/prepare-wordnet.sh
ln -s "$FEASIBILITY_WORK/model" assets/hy-mt2
native="$FEASIBILITY_WORK/runtime/runtime"
export LD_LIBRARY_PATH="$native/lib/intel64:$native/3rdparty/tbb/lib"
export OPENVINO_TELEMETRY_OPTOUT=1
cargo test --locked --offline -- --include-ignored
cargo run --locked --offline
~~~

## Build a local bundle

Acquire the runtime, SDK, Rust dependencies, AppStream CLI and desktop-file-utils before building offline. Run these commands from the repository root after setting FEASIBILITY_WORK and preparing the Intel driver directory as documented for the probe.

~~~sh
cargo build --release --locked --offline
feasibility/flatpak/stage.sh --desktop target/release/local-translate \
    "$FEASIBILITY_WORK/openvino_genai_ubuntu24_2026.5.0.0_x86_64.tar.gz" \
    "$FEASIBILITY_WORK/model" "$FEASIBILITY_WORK/intel-driver"
appstreamcli validate --no-net --explain flatpak/org.localtranslate.LocalTranslate.metainfo.xml
desktop-file-validate flatpak/org.localtranslate.LocalTranslate.desktop
(cd flatpak && flatpak-builder --disable-download --repo=repo build org.localtranslate.LocalTranslate.json)
flatpak build-update-repo flatpak/repo
flatpak build-bundle --arch=x86_64 flatpak/repo \
    "$FEASIBILITY_WORK/Plain-Translate-x86_64.flatpak" \
    org.localtranslate.LocalTranslate master
flatpak install --user --bundle "$FEASIBILITY_WORK/Plain-Translate-x86_64.flatpak"
flatpak info --user --show-permissions org.localtranslate.LocalTranslate
flatpak run --user --command=cat org.localtranslate.LocalTranslate /.flatpak-info
flatpak run --user org.localtranslate.LocalTranslate
~~~

If the export fails with `flatpak-validate-icon: Permission denied` after Flatpak Builder finishes the app, run the following command from the repository root, then continue with `flatpak build-bundle`. The flag applies to icon validation during export.

~~~sh
flatpak build-export --disable-sandbox flatpak/repo flatpak/build master
~~~

## Refresh the app store listing

The public name is plain translate. The existing application ID `org.localtranslate.LocalTranslate` is retained so installed copies can be updated rather than creating a second app.

Publish the rebuilt Flatpak repository, including its generated AppStream branches, to the same remote used by the app store. For a local test remote or after publishing an update, refresh the matching installation's catalogue:

~~~sh
flatpak update --user --appstream REMOTE_NAME
flatpak remote-info --user REMOTE_NAME org.localtranslate.LocalTranslate
~~~

Replace REMOTE_NAME with the configured remote name. Omit `--user` for a system installation. If importing a standalone bundle into a separate repository, run `flatpak build-update-repo` on that repository after importing it, then refresh the remote catalogue. Existing bundles do not acquire the new name until rebuilt and replaced.

## Check the installed desktop app

Run the installed app in a Wayland session with a hardware Vulkan adapter. Open both tabs and confirm that the installed permission report and the running sandbox metadata show only Wayland and DRI under `[Context]`.

- In Translator, translate a short English sentence to German and back. Check that the device status reflects the active inference device. Start a longer translation, cancel after output appears, and rerun the short sentence to check that the earlier result is unchanged.
- In Dictionary, try a normal entry, an inflected form and an unknown word. Check that the tab displays definitions or a clear empty state and that text can be selected and copied. Try switching tabs during translation.
- Repeat a short translation and a word lookup with the host offline. Check whether the installed app starts and shuts down cleanly.

On an Intel GPU host, also run the installed feasibility probe to exercise both inference devices and compare the fixture results. [Installed probe instructions](../feasibility/README.md)

## Measure translation on Fedora

Install the Platform 26.08 runtime and the refreshed desktop bundle. On KDE, run the graphical app from a Plasma Wayland session. The benchmark itself can run from a terminal.

~~~sh
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Platform/x86_64/26.08
flatpak install --user --reinstall --bundle ./Plain-Translate-x86_64.flatpak
flatpak run --user org.localtranslate.LocalTranslate --benchmark gpu
flatpak run --user org.localtranslate.LocalTranslate --benchmark gpu
flatpak run --user --env=LOCAL_TRANSLATE_CPU_THREADS=2 org.localtranslate.LocalTranslate --benchmark cpu
flatpak run --user --env=LOCAL_TRANSLATE_CPU_THREADS=4 org.localtranslate.LocalTranslate --benchmark cpu
~~~

Each run prints the device name, model load time, first-token latency, complete response time and output for the same fixed translations. An explicit GPU run exits with an error if `GPU.0` is unavailable. The second GPU run measures a new process after OpenVINO has had a chance to cache the compiled model in the application's private cache. The GPU driver and KDE Wayland sessions can vary by machine, so include `flatpak --version` and `uname -r` with the results.

The CPU benchmark also prints the selected thread limit. The limit is capped at four and by the CPU capacity available to the process. Run each setting a few times to compare warm latency on your hardware.
