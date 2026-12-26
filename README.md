# Flipbook for VioletOS

**Animate frame by frame.**

Tap the **ⓘ** button at the top right of the main screen for a short guide with examples. Scroll to read more. Tap Back or swipe right from the left edge to return.

<img src="preview.png" width="245" alt="Flipbook in Violet Agent Preview"> <img src="guide.png" width="245" alt="First steps in the Flipbook guide">

[Download v0.2.0](https://github.com/padresb/flipbook/releases/tag/v0.2.0) · [VioletOS mission #190](https://github.com/Immortal-Protocols/VioletOS/issues/190)

The two screens above are from the AArch64 build in Violet Agent Preview. All 17 host tests passed. The guide works offline and requires no additional permissions.

## Get started

Tap **New flipbook**, sketch a shape and tap **+ Frame**. The new sheet is blank. A faint trace of the previous drawing helps you place the next one. Draw the shape a little farther along, then tap the center of the ring to watch it move.

<details><summary>Earlier examples from v0.1.0</summary>

<img src="gallery.png" width="200" alt="Gallery with four hand-drawn loops"> <img src="editor.png" width="200" alt="Paper airplane with the previous frame showing faintly underneath"> <img src="night.png" width="200" alt="The paper airplane editor in dark mode">

</details>

## Drawing a loop

- **Pen** and **Erase** work on a 160 × 160 grid. Tap the brush width to cycle through 1, 3, 7 and 11 pixels.
- **Trace** starts at 22% opacity. Tap for presets or drag horizontally for fine adjustments from 0% to 100%. The trace appears only while editing. The saved drawing, thumbnails and playback contain the marks you made.
- **+ Frame** inserts a blank frame after the selected one. **Copy** inserts a duplicate instead. Each book holds up to 64 frames. **Delete** removes the selected frame when there are at least two.
- **Undo** restores up to 32 strokes, insertions, copies or deletions while the book stays open. It takes you to the frame you changed, even if you have moved on.
- Tap a thumbnail or turn the ring to scrub. Flick the ring to coast, then touch it again to stop. Each step requests a haptic tick.
- Tap the center to play or pause. Use **+** and **−** to adjust the loop from 4 to 24 frames per second, even during playback. A tap on the drawing pauses playback without adding a mark.
- Swipe right from the left edge or tap **Gallery** to return. To remove an entire book, choose **Edit** and tap its cover twice.

## Local storage

Flipbook saves completed edits under `/data/flipbook/`. Each book includes its frames, selected frame at the last edit, playback speed and trace opacity. Undo history stays in memory. Saves write and sync a temporary file before replacing the original. If that fails, the draft stays open and returning to the gallery retries the save.

The `FLB1` format stores runs of equal ink values and a checksum. Detailed monochrome pages switch to one bit per pixel when that takes less space. A book with 64 blank frames takes 332 bytes. A book with 64 checkerboard frames takes 204,940 bytes.

## Build and test

Place this repository at `apps/flipbook` in a Violet Agent Rust workspace. From the workspace root run

```sh
cargo test --offline -p flipbook
./build flipbook
```

Host tests cover every playback rate, rotary inertia, undo across frame changes, opacity, gallery navigation, failed saves, RLE and full-length book round trips in a temporary directory. Set `FLIPBOOK_FRAMES` to an existing directory to capture the SDK test renders as BMPs. The screenshots above use sample drawings created by those tests.

The AArch64 build passed Violet’s build checks. Touch response, haptics, storage and playback speed on a physical phone remain unverified.

Built by [@padresb](https://github.com/padresb) for [Immortal-Protocols/VioletOS#190](https://github.com/Immortal-Protocols/VioletOS/issues/190).
