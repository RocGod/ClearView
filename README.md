<p align="center"><img src="assets/icon.png" width="128" alt="Clear View icon"></p>

# Clear View: a free, fast image viewer for Windows

A simple, good-looking, lightweight image viewer for Windows 10 and 11, written in Rust with [egui](https://github.com/emilk/egui). Free, open source, portable or installed. Open an image, browse its folder, zoom, rotate, sort, shuffle, run a slideshow and go full screen. A lightweight alternative to Windows Photos, IrfanView and [voidImageViewer](https://github.com/voidtools/voidImageViewer).

**[Website](https://rocgod.github.io/ClearView/)** · **[Download the installer](https://github.com/RocGod/ClearView/releases/latest/download/ClearView-Setup.exe)** · **[Portable zip](https://github.com/RocGod/ClearView/releases/latest/download/ClearView-windows.zip)**

<p align="center"><img src="docs/screenshot.png" width="720" alt="Clear View image viewer for Windows: dark theme with toolbar and thumbnail strip"></p>
<p align="center"><img src="docs/screenshot-light.png" width="720" alt="Clear View in the light theme with the info panel open"></p>

## Download

Get the latest from the [Releases page](https://github.com/RocGod/ClearView/releases/latest):

- `ClearView-Setup.exe`: installer. Installs for the current user only, no admin rights needed, with a Start Menu entry and uninstaller.
- `ClearView-windows.zip`: portable. Unzip and run `ClearView.exe`, no install needed.

Windows may show a SmartScreen warning because the exe is unsigned. Choose **More info → Run anyway**.

## Features

- Opens bmp, gif, ico, jpg/jpeg, png, tif/tiff and webp; animated GIF and WebP play, and photo rotation (EXIF) is respected
- Browse every image in the folder: Prev / Next, Home / End
- Zoom with the mouse wheel, `+` / `-` or the toolbar; `100%` for actual size; drag to pan
- Fit modes: Zoom, Fit window, Best fit (shrinks big images only)
- Rotate left / right
- Sort by name, size, date modified or created, or shuffle
- Slideshow with an adjustable interval (1 to 60 seconds) and loop option; the PC is kept awake while it plays. Full screen too
- Flip, crop (drag a box, `Enter` to apply) and Save as PNG, JPEG, BMP or WebP (Image menu); the original file is never changed
- English and Chinese (简体中文) interface: View → Language, or follow the Windows language
- Drag and drop images or a folder onto the window; the next and previous images are preloaded, so browsing is instant
- File actions: copy image / path / name, rename (`F2`), delete to the Recycle Bin (`Del`), show in folder, properties, print, set as wallpaper, all also in the right-click menu
- Natural sort order (`img2` before `img10`) and a Date created sort; your fit and sort choices are remembered
- Chinese, Japanese and Korean file names display correctly
- **Set as default** (File menu): registers Clear View for all supported image types and opens Windows Settings → Default apps, where you pick it (Windows doesn't let an app set itself as default)
- Classic layout: menu bar, icon toolbar, thumbnail strip and status bar
- Aurora theme in dark or light (toggle button on the toolbar, or View → Theme for System), five accent colours (View → Accent colour) and a choice of canvas colour (theme, black, grey, white)
- Info panel (`I`): file details and camera EXIF data
- Mouse: double-click for full screen, middle-click to switch fit / 100%, side buttons to browse; the cursor hides in full screen
- Updates itself: checks GitHub for new releases at startup and, by default, downloads the new `ClearView.exe` and restarts into it. Untick **File → Update automatically** to be asked first (Update now / Later), or untick **Check for updates** to turn the check off. **Check for updates now** runs it on demand

## Command line

```
ClearView.exe [options] [files or folders...]
```

| Option | Effect |
| --- | --- |
| `--fullscreen`, `-f` | Start in full screen |
| `--slideshow` | Start the slideshow |
| `--interval N` | Slideshow seconds per image (1 to 120) |
| `--sort name\|size\|modified\|created` | Sort order |
| `--desc` | Descending order |
| `--shuffle` | Random order |

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `Ctrl+O` | Open an image |
| `→` / `PageDown` | Next image |
| `←` / `PageUp` / `Backspace` | Previous image |
| `Home` / `End` | First / last image |
| `+` / `-` | Zoom in / out |
| `0` | Actual size (100%) |
| `F` | Cycle fit mode |
| `R` / `Shift+R` | Rotate right / left |
| `I` | Show / hide the info panel |
| `Ctrl+C` | Copy image |
| `F2` / `Del` | Rename / delete to Recycle Bin |
| `Space` | Start / pause slideshow |
| `F11` / `Esc` | Toggle / leave full screen |

## Requirements

- Windows 10/11, 64-bit

## Build

Install Rust from https://rustup.rs, then run:

```
cargo build --release
```

The exe is written to `target/release/clear-view.exe`. `rust-toolchain.toml` pins the GNU toolchain used on the author's machine; CI builds with MSVC instead.

To build the installer yourself, install [Inno Setup 6](https://jrsoftware.org/isinfo.php), copy the exe to `ClearView.exe` in the repo root and run `ISCC installer.iss`.

## Publish a release

Push a version tag:

```
git tag v0.5.0
git push origin v0.4.0
```

GitHub Actions (`.github/workflows/release.yml`) builds the exe and the installer and attaches `ClearView-windows.zip` and `ClearView-Setup.exe` to a new Release. You can also start the workflow by hand from the Actions tab (it builds without publishing).

## Icon

`assets/icon.ico` is embedded as the exe and window icon. `assets/make_icon.py` regenerates the icon files.

## License

MIT, see [LICENSE](LICENSE). Includes the voidtools copyright notice for voidImageViewer.

## Credits

Clear View is based on [voidImageViewer](https://github.com/voidtools/voidImageViewer) by voidtools. It is a rewrite in Rust, built with [Claude](https://claude.com) using Craft Anything with Claude.
