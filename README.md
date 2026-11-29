# Clear View

A simple, good-looking image viewer for Windows, written in Rust with egui.

Open an image, browse its folder, zoom, fit to the window, rotate, sort, shuffle, run a slideshow (3 seconds per image) and go full screen.

## Run it

Download `ClearView-windows.zip` from the Releases page, unzip it and run `ClearView.exe`.

## Build it yourself

Install Rust from https://rustup.rs, then run:

```
cargo build --release
```

The exe is written to `target/release/clear-view.exe`.

## Publish a Windows release

1. Create an empty repository on GitHub.
2. Copy the contents of this folder into the repository's root and push it.
3. Tag the version and push the tag:
   ```
   git tag v0.1.0
   git push origin v0.1.0
   ```
4. GitHub Actions (`.github/workflows/release.yml`) builds the exe and attaches `ClearView-windows.zip` to a new Release named `v0.1.0`.

You can also start the workflow by hand from the Actions tab (it builds the zip without publishing a Release).

## License

No license is set yet. Add one before others reuse the code.

## Credits

Clear View is based on [voidImageViewer](https://github.com/voidtools/voidImageViewer) by voidtools. It is a rewrite in Rust, built with [Claude](https://claude.com) using Craft Anything with Claude.
