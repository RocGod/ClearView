# Mechanics sheet (from the original program)

Source program: voidImageViewer.exe (PE, x86_64, stripped). Addresses are virtual addresses.
Two names exist for the same functions: the Rizin name (sub_...) and the Ghidra name (FUN_...).
Evidence ids are in the investigation record (fnd_1 and the unknowns unk_0e1fb..., unk_481a0..., unk_5bcbb...).

## How settings load
- Settings file: `voidImageViewer.ini`, section `[voidImageViewer]`, read from the program folder or appdata.
  Function `0x140001069` (Ghidra FUN_140001000). It reads each key with the default already in the program's data.
- Defaults below are the values stored in the program's data section (observed).
- Key-to-meaning mapping comes from the key names (observed); what each action value does is estimated.

## Window and zoom
- auto_zoom default 0 (observed, 0x1400534b5). Zoom In / Zoom Out / Zoom menus exist.
- auto_zoom_type default 1 (observed, 0x14005100a). Meaning estimated.
- auto_fit: wide multiplier 3, wide divisor 5, high multiplier 3, high divisor 5 (observed, 0x14005100c..0x140051018).
  How they combine is estimated: fit the image to the window with a 3/5 margin.
- keep_aspect_ratio default 1 (observed, 0x140051008).
- fill_window default 0; fullscreen_fill_window default 1 (observed).
- allow_shrinking default 1 (observed, 0x140051001). Images larger than the window may shrink.
- mag_filter default 0 (observed). Meaning estimated: 0 = nearest neighbour.
- keep_centered default 1 (observed, 0x140051000).
- windowed background colour default white: R 255, G 255, B 255 (observed, 0x140051020..22).
- fullscreen background colour default black: R 0, G 0, B 0 (observed, 0x1400534bc..be).

## Rotation
- Rotate clockwise and counter-clockwise by 90 degrees. Function `0x14000f050` (Ghidra FUN_14000f050)
  with the labels "rotate90" and "rotate270" (observed).

## Navigation and jumps
- short_jump 500, medium_jump 1000, long_jump 2000 (observed defaults, 0x140051024/28/2c).
  Unit estimated: treated as pixels for scrolling. Not confirmed (see unknowns).
- Jump Forward / Jump Backward, with short/medium/long variants, plus a "Jump To..." dialog (strings).
- scroll_window default 1; preload_next default 1; cache_last default 1 (observed).
- shuffle default 0 (observed, 0x1400534c0).
- Sort: name, full path, size, date created, date modified; ascending or descending (strings; sort_ascending default 0, observed, 0x1400534a3).

## Slideshow
- slideshow_custom_rate default 3 with slideshow_custom_rate_type 1 (observed, 0x140051030/34).
  Unit confirmed in function 0x1400068d0 (the slideshow dialog): the unit list is milliseconds, seconds, minutes and index 1 is seconds. So 3 seconds per image.
- loop_animations_once default 1 (observed).

## Mouse and keys
- mouse_wheel_action 0, ctrl_mouse_wheel_action 0, left_click_action 0, right_click_action 0, xbutton_action 2 (observed defaults).
  Meaning of the values estimated: 0 = zoom, 2 = next image.
- windowed_hide_cursor default 1 (observed).

## System
- prevent_sleep default 1 (observed, 0x14005101d): keep the screen on while a slideshow runs.
- browse_file_open_dialog default 1 (observed).

## Accepted file types
- bmp, gif, ico, jpeg, jpg, png, tif, tiff, webp (strings, 0x1400447e0).

## Not carried over
- Options dialog layout, the help and donate links, the command-line option list (strings only).
