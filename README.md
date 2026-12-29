<img src="docs/img/portada.svg" alt="iclean. Every photo. Once. From everywhere, to anywhere. Written in Blood." width="100%">

Your photos live in Drive, in iCloud, on two hard drives and in a folder called "copy of copy".
Iclean brings them together in one place and keeps **one copy of each**.

```
> 0.8 MB command line, 1.7 MB window
> zero Electron, no browser inside
> 5 MB of memory to scan 2 GB of photos
> open source (MIT), written in Blood
```

> [!WARNING]
> **Work in progress.** Blood is a pre-alpha language, and so is this version. Finding duplicates and
> copying between folders and drives work today. Don't use it as your only backup.

## HOW IT WORKS

Where photos come from and where they go changes nothing in the middle.

```
 SOURCES (one or many)       LOGIC (only one)            DESTINATION
 iCloud         ─┐    1. list                      ┌─ Local drive
 Google Drive   ─┤    2. find duplicates           ├─ External drive
 Local drive    ─┼──► 3. decide what is missing ──►├─ Google Drive
 External drive ─┤    4. copy                      ├─ iCloud
 Other service  ─┘    5. read back and check       └─ Other service
```

- **Duplicate means identical**, byte for byte. The name doesn't matter.
- **If a photo is in Drive and on a drive**, it comes from the drive. Nothing is downloaded.
- **When in doubt, it copies.** It never skips a file it couldn't check.
- **Originals are never touched.** Searching only reads, and copying never replaces a file.

## WHAT WORKS TODAY

| | Status |
|---|---|
| Find duplicates in a folder or drive | **Works** |
| Merge several folders or drives into one, without duplicates | **Works**: copy or move, from the menu |
| Find and delete duplicates, from the menu | **Works** |
| Window | On hold: the terminal does everything |
| Google Drive as a source | **Works** for the photos and videos you own. It doesn't keep Drive's folders yet |
| iCloud and other services | On the way |

## THE NUMBERS

All four programs scan the same files, on the same PC, and find the same duplicates.

### Reading from an external USB drive

<img src="docs/img/disco.svg" alt="Time to find duplicates on an external USB drive, by kind of file and program" width="100%">

### With files already in memory

<img src="docs/img/memoria.svg" alt="Time to find duplicates with files already in memory, by kind of file and program" width="100%">

### Copying a real photo library

4,773 photos and videos, 50 GB, from one folder to another on the same external USB drive. Time counts
until everything is written to disk:

| | Time | Reads copies back | Skips duplicates |
|---|---|---|---|
| **Iclean** | **19.3 min** | yes | yes |
| robocopy | 22.6 min | no | no |
| Iclean, first version that day | 31.0 min | yes | yes |

Running it again, with nothing new to copy, takes **0.3 s**. One run each for robocopy and the first
version; the current one was run twice, 19.1 and 19.3 min. Every step is in
`mediciones/copia-fotos-reales.json`.

### Merging four folders into one

750 files, 150 of them duplicates, on the same external drive. Time counts until everything is written
to disk. Median of four runs, with an earlier build that same day:

| | Time | Files left |
|---|---|---|
| **Iclean** | **24.1 s** | **600**, read back, no duplicates |
| robocopy | 32.5 s | 750, duplicates included |

Without waiting for the disk, robocopy returns in 26.6 s. Times vary quite a bit between runs; all of
them are in `mediciones/copia-robocopy.json`.

### Size and memory

<img src="docs/img/peso.svg" alt="Program size and peak memory of each program" width="100%">

**Where we still lose:** thousands of small files, both on disk and in memory. With videos on an
external drive we tie with fclones. That's what we're improving next.

<details>
<summary><b>How it was measured</b></summary>

- Windows 11, Samsung M3 Portable external USB drive. Synthetic, reproducible files created with
  `mediciones/datos.cjs` and `mediciones/datos-extra.cjs`.
- Programs take turns in every round, and the median is reported. In the disk test, Windows drops the
  files from memory before each run.
- fclones with `--min 1`; Czkawka with `-m 1 -H`, without its cache, so everyone reads everything.
- "Old Iclean" is only the engine of the Rust version, without its window.
- Measured on December 29, 2026, on development builds from that day.
- Raw results are in `mediciones/*.json`. The charts are drawn from them with
  `node mediciones/graficos.cjs`.

</details>

## WHY BLOOD

[Blood](https://blood-lang.org) is a systems language by Anomaly. For a program that touches your
photos, it helps with this:

- **Permissions are in the code.** Every function declares whether it uses the disk, the network or
  the clock, and the compiler rejects one that uses something it didn't declare.
- **Nothing is left hanging.** If the program starts a process and forgets to close it, it doesn't
  compile.
- **The most important rule is checked.** A model of the trash is explored in all its states: nothing
  goes to the trash without reading the copy back first.

## USING IT

Run `iclean` and it opens a menu in the terminal:

```
1  Copy           folders, a .zip or Google Drive into one folder, no repeats
2  Duplicates     find identical photos and videos, and delete the extras
3  Move           same as copy, then remove the originals
4  Google Drive   connect it, read only
```

It always shows what would happen first, and asks before doing it. Deleting and moving use the
Windows Recycle Bin, and only after reading both files again and finding them identical. Drives without
a Recycle Bin, like USB sticks, delete for good.

The same things from scripts, except deleting and moving, which only the menu does:

```
iclean dupes  D:\Photos
iclean plan   D:\Photos E:\Phone C:\Old  D:\Everything
iclean copy   D:\Photos E:\Phone C:\Old  D:\Everything
```

`plan` tells you what would be copied and writes nothing. `copy` merges all folders into the last one,
reads every copy back (usually from Windows' memory, so it catches copying errors, not a failing
drive) and leaves the originals alone. If it's interrupted, next time it continues with
what's missing.

To bring in the photos and videos you own in Google Drive, connect it once and use `drive:` as a source.
First real run: 1,212 files, 5 GB, every one checked against Google's MD5 afterwards by a separate script:

```
iclean connect drive client.json
iclean plan   drive: D:\Photos  D:\Everything
iclean copy   drive: D:\Photos  D:\Everything
```

`client.json` is a desktop OAuth client from your own Google Cloud project. Anything you already have on a
drive isn't downloaded, and every download is checked against Google's MD5 before it gets its name.

To build it you need Blood 0.0.26 and Visual Studio Build Tools with C++, the Windows SDK and Clang:

```
construir.cmd
```

It leaves `iclean.exe` in the `listo` folder. One program, one terminal: run it with nothing else and it opens the menu.

## GOOGLE DRIVE AND YOUR DATA

- **Each person connects their own Drive, directly with Google.** There is no server of ours in
  between, and nobody else sees your files or your account.
- **The secure connection is made by `curl.exe`, which ships with Windows.** This is temporary: Blood's
  network cryptography hasn't been audited yet. Once it is, we'll replace it.
- **It asks only for permission to read.** With that permission Iclean can't change or delete anything in
  your Drive.
- Credentials stay on your PC, in `%LOCALAPPDATA%\Iclean`, as a file that isn't encrypted.
  `iclean disconnect drive` deletes it.

## THE OLD VERSION

The original app, made with Tauri, Rust and React, lives in [`version-anterior`](version-anterior)
while the new one catches up. It does the full Drive backup. From that folder, start it with
`npm install` and `npm run tauri dev`. It needs your own Google credentials: a `client_secret*.json` of
type "desktop app" in `%APPDATA%\Iclean\secrets`. **Never commit it to git.**

---

Made by [Felipe Giovanardi](https://github.com/Felipe2194) · [LinkedIn](https://www.linkedin.com/in/felipe-giovanardi/)

[MIT](LICENSE) license. Iclean is an independent project. It is not a product of Anomaly, Google or Apple.
