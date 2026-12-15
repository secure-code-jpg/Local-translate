# plain translate desktop Flatpak

Install Freedesktop Platform and SDK 26.08 for x86-64, Flatpak Builder and the Rust toolchain. Prepare the resources and fetch Cargo dependencies using the [source build instructions](../README.md). From the repository root run

~~~sh
cargo build --release --offline --locked
flatpak/stage.sh
(cd flatpak && flatpak-builder --disable-cache --disable-download --repo=repo build org.localtranslate.LocalTranslate.json)
flatpak build-bundle --arch=x86_64 flatpak/repo Plain-Translate-x86_64.flatpak org.localtranslate.LocalTranslate master
flatpak install --user --bundle Plain-Translate-x86_64.flatpak
flatpak info --user --show-permissions org.localtranslate.LocalTranslate
flatpak run --user org.localtranslate.LocalTranslate --benchmark offline
flatpak run --user org.localtranslate.LocalTranslate
~~~

The manual Flatpak workflow builds the release while preparing the pinned assets and runtime. It verifies the bundle on a clean runner with `flatpak/verify.sh` before upload. This checks installed permissions, model and runtime files, WordNet, direct Dutch to English translation and Dutch to German translation through English with the network disabled. The existing `--benchmark cpu` remains a direct-only timing check.

The stage script verifies the copied Firefox model files and runtime against their SHA-256 manifests. The window uses Wayland shared-memory buffers and CPU rendering. Inference also uses the CPU. No DRI permission is requested.

## Refresh the app store listing

The public name is plain translate. The existing application ID `org.localtranslate.LocalTranslate` is retained so installed copies can be updated rather than creating a second app.

For repository distribution, run `flatpak build-update-repo flatpak/repo` first. Publish the rebuilt Flatpak repository, including its generated AppStream branches, to the same remote used by the app store. For a local test remote or after publishing an update, refresh the matching installation's catalogue:

~~~sh
flatpak update --user --appstream REMOTE_NAME
flatpak remote-info --user REMOTE_NAME org.localtranslate.LocalTranslate
~~~

Replace REMOTE_NAME with the configured remote name. Omit `--user` for a system installation. If importing a standalone bundle into a separate repository, run `flatpak build-update-repo` on that repository after importing it, then refresh the remote catalogue. Existing bundles do not acquire the new name until rebuilt and replaced.

## Check the installed desktop app

Run the installed app in a Wayland session, including on a system without a GPU available to the app. Open both tabs and confirm that the installed permission report and running sandbox metadata show only Wayland under `[Context]`. Confirm that `/dev/dri` is absent inside the sandbox. Test clipboard operations, keyboard navigation, accessibility, mixed-script text, HiDPI, resizing and minimisation.

- In Translator, translate a short English sentence to German and back. Check that the device status reflects the active inference device. Start a longer translation, cancel after output appears, and rerun the short sentence to check that the earlier result is unchanged.
- In Dictionary, try a normal entry, an inflected form and an unknown word. Check that the tab displays definitions or a clear empty state and that text can be selected and copied. Try switching tabs during translation.
- Repeat a short translation and a word lookup with the host offline. Check whether the installed app starts and shuts down cleanly.
