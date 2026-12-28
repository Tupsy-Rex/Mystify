# Mystify 0.9.0

## What's new

- **Theme gallery, scriptable themes, and layout controls:**
  - Added **Settings → Appearance → Themes** with built-in looks (including Dynamic, Chameleon, Daylight, Spectrum, Terminal, Blueprint, Arcade, Vinyl, Compact, and Bubblegum) and **Change a copy** to customize any preset.
  - Themes in the Mystify layout can now run sandboxed JavaScript to react to the playing track or clock, move the player bar to the top, place the library on the right, restyle song lists and panel headers, and spin the album cover like a record.
  - Added **Copy theme** / paste sharing, improved contrast for light themes across lines, sliders, buttons, and menus, and fixed album covers touching in compact rows.
- **Moving album background in Liquid Glass:**
  - Added **Settings → Appearance → Moving background** (off by default) to slowly pan and zoom the blurred album cover and colors while playing. Motion pauses when paused, when the window is not in front, or when **Reduce motion** or **Energy saver** is enabled.
- **Per-song lyric timing and better synced lyrics:**
  - Added a clock button next to Find and Copy below synced lyrics to set a per-song offset in seconds (`-0.5s`, `-0.05s`, `+0.05s`, `+0.5s`, or an exact number), saved per song on top of the global offset in Settings and applied in the mini player too.
  - Added Latin diacritic folding and a strict LRCLIB search fallback so more tracks find synced lyrics.
- **Liked Songs filters, playlist save menu, and artist Liked Songs page:**
  - Added genre, mood, and activity filter chips at the top of **Liked Songs** (shown for tags shared by at least three liked tracks), with Play, Shuffle, and search working on the filtered songs.
  - Clicking a liked song's heart now opens a playlist menu showing **Saved in** and **Recently updated** playlists so you can add or remove the song across multiple playlists at once. Unliked songs now show an outlined heart in Liquid Glass.
  - Clicking **Liked Songs by {artist}** on an artist page now opens a dedicated playable list with its own queue and session restore.
- **Playlist search playback, queued offline downloads, and Glass mix editor:**
  - Playing, shuffling, or queueing while searching a playlist now uses only the matching songs (with a switch under **Settings → Audio** to restore the previous filter-only behavior).
  - Offline playlist downloads now queue one after another instead of turning away a second playlist, with per-playlist Cancel controls in **Settings → System**.
  - The Liquid Glass mix editor now shows artist names and a live playhead moving across both waveforms during **Listen** previews.
- **Lower memory usage, faster Friend Activity, and multi-monitor Windows fixes:**
  - Streams cached tracks above 2 MB from disk, releases GPU targets and trims offscreen covers/text layouts when minimized or hidden to tray, allocates the emoji atlas lazily, and avoids redundant tray IPC calls.
  - Added bounded TTL caching, full artist credits, proper Liked Songs context labels, and viewport culling in **Listening activity**.
  - Fixed maximized window clipping/oversizing across mixed-DPI monitors on Windows and fixed taskbar icon tracking across multiple monitors.

## Downloads

| File | Use it to |
| --- | --- |
| `Mystify-0.9.0-Setup.exe` | Install Mystify on Windows 10 or 11 |
| `Mystify-0.9.0-Portable.exe` | Run Mystify without installing |
| `SHA256SUMS.txt` | Check the SHA-256 hash of each download |

The Windows builds are unsigned. Compare the SHA-256 hash of your download with its entry in `SHA256SUMS.txt` before running it.
