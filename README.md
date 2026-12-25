# SANDBOX

A falling-sand game where materials really mix. Water carries salt, acid, lye and dye at any strength, fire uses up the air in a room, and what one reaction makes is what the next one needs.

## Download

**[Download SANDBOX for Windows](https://github.com/piercedcreased/sandbox/releases/latest/download/SANDBOX-Setup.exe)** and run it. That is the only download you need: the game fetches new versions by itself and installs them when you close it. Shortcuts and taskbar pins keep working.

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

## Working on it

- `data/` holds the materials, reactions, brushes and discoveries as JSON. Most new content needs only these files.
- `engine/` is the simulation, in Rust, compiled to WebAssembly.
- `src/` is the interface and the WebGL looks. `app/` is the Windows shell and updater.

You need Node 22 and Rust with the `wasm32-unknown-unknown` target. Then `npm install`, `npm run dev` to play and `npm test` for the engine tests.

To release, raise the version in `package.json`, describe the change in `CHANGELOG.md` and push to `main`. The build installs an old copy, lets it update itself and checks that the taskbar pin still works before anything is published.
