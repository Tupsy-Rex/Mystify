# Mystify 0.8.3

## What's new

- **More accurate & tightly synced lyrics:**
  - Cross-checks third-party community lyrics (LyricsPlus, BiniLyrics, LRCLIB) against Spotify's official exact-track lyrics for both lyric text and whole-song / ending timestamp alignment, rejecting wrong songs, mismatched edits, and drifting timings.
  - Auto-aligns constant cross-platform master offsets (> 700 ms leading-silence differences) onto Spotify's audio clock while preserving crisp native word-by-word timings on matching masters.
  - Tightened BiniLyrics and LyricsPlus matching to require exact cleaned titles, split-artist exact matching, duration checks (including `totalDuration`), and rejection of unintended remix / DJ mix / tribute / karaoke variants, plus stripping leading QQ Music credit lines.
  - Fixed static and all-zero-timestamp lyrics from LyricsPlus, TTML, and Spotify being treated as line-synced and jumping straight to the final line of a song.

## Downloads

| File | Use it to |
| --- | --- |
| `Mystify-0.8.3-Setup.exe` | Install Mystify on Windows 10 or 11 |
| `Mystify-0.8.3-Portable.exe` | Run Mystify without installing |
| `SHA256SUMS.txt` | Check the SHA-256 hash of each download |

The Windows builds are unsigned. Compare the SHA-256 hash of your download with its entry in `SHA256SUMS.txt` before running it.
