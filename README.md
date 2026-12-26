# SANDBOX

A falling-sand game where materials really mix. Water carries salt, acid, lye and dye at any strength, fire uses up the air in a room, and what one reaction makes is what the next one needs.

## Download

**[Download SANDBOX for Windows](https://github.com/piercedcreased/sandbox/releases/latest/download/SANDBOX-Setup.exe)** and run it. That is the only download you need: the game fetches new versions by itself. **Restart now** switches to a new version at once, or it happens the next time you open the game. Shortcuts and taskbar pins keep working.

Windows may say it doesn't recognise the app, because it isn't signed with a paid certificate. Choose **More info**, then **Run anyway**.

## Controls

| Key | Does |
| --- | --- |
| Left / right / middle mouse | Paint / erase / pick a material |
| Wheel, `[` `]` | Brush size |
| Shift + drag | Straight line |
| Space, `.` | Pause, step one tick |
| Hold `R` | Rewind |
| Ctrl+Z | Undo |
| `L`, `E`, F11 | Next look, eraser, full screen |
| `F`, `M` | Loose blocks, sound on or off |

## Working on it

- `data/` holds the materials, reactions, brushes and discoveries as JSON. Most new content needs only these files.
- `engine/` is the simulation, in Rust, compiled to WebAssembly.
- `src/` is the interface and the WebGL looks. `app/` is the Windows shell and updater.

You need Node 22 and Rust with the `wasm32-unknown-unknown` target. Then `npm install`, `npm run dev` to play and `npm test` for the engine tests.

Installed copies normally fetch only the game itself, which is under 1 MB. If you change anything in `app/`, the Electron version or `electron-builder.json`, also raise `shell` in `package.json`: that makes them run the full installer instead.

To release, raise the version in `package.json`, describe the change in `CHANGELOG.md` and at the top of `data/news.json` (the What's new window), and push to `main`. Before anything is published, the build installs an old copy on Windows and checks both kinds of update and the taskbar pin.

## Sounds

Every recording in `src/audio/` is CC0. Freesound: sand by BrendanSound12 (445169), rocks by iwanPlays (567250), water by cognito perceptu (36086), lava by Breviceps (456806), rain by Q.K. (56311), sizzle from the Freesound collection in the `game-sound-effects` package. OpenGameArt: gravel, wood and boiling by rubberduck, whoosh and chime from the same package. Fire by garsipal for Red Eclipse, leaves by Plinkfx, snow by Kenney.
