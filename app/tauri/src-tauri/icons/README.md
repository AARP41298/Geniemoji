# Crabemoji icons

Every icon here is generated from `crab-openmoji.svg`, the crab emoji (U+1F980) from
[OpenMoji](https://openmoji.org/) 17.0.0, licensed
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

The tray icon is `64x64.png`. To regenerate after changing the SVG, from `app/tauri`:

```sh
npx tauri icon src-tauri/icons/crab-openmoji.svg -o src-tauri/icons
```

Then delete the `android/`, `ios/`, `Square*.png` and `StoreLogo.png` outputs, which this
desktop app does not use.
