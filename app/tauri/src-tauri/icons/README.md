# Crabemoji icons

Every icon here is generated from `crab-openmoji.svg`, the crab emoji (U+1F980) from
[OpenMoji](https://openmoji.org/) 17.0.0, licensed
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

To regenerate the app icons after changing the SVG, from `app/tauri`:

```sh
npx tauri icon src-tauri/icons/crab-openmoji.svg -o src-tauri/icons
```

Then delete the `android/`, `ios/`, `Square*.png` and `StoreLogo.png` outputs, which this
desktop app does not use.

## Tray icon

The tray icon is `tray.png`, rendered from `crab-tray.svg`: the same drawing with the
viewBox cropped to the crab (`9.2 8.7 53.5 53.5` instead of `0 0 72 72`), so it fills
the small tray slot instead of keeping OpenMoji's empty margin. To regenerate it, render
`crab-tray.svg` into a temporary folder and copy its `64x64.png`:

```sh
npx tauri icon src-tauri/icons/crab-tray.svg -o <temp folder>
cp <temp folder>/64x64.png src-tauri/icons/tray.png
```
