## IMG · Images

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| IMG-01 | → | Paths with spaces, accents, `%20`, Windows `\`. | Percent-decode, normalize separators, Unicode NFC. Emit `<path with spaces.png>`. |
| IMG-02 | ⇄ | Markdown has no image size. | Native size, capped to text width, or to the share of it `layout.images.max_width` sets (LAY-13). Size changes made in Word are dropped. |
| IMG-03 | ← | Floating or wrapped images. | Become inline images. |
| IMG-04 | ⇄ | SVG, WebP, AVIF, TIFF. | SVG + PNG fallback. WebP, TIFF → PNG. AVIF → alt text + warning. Theme PDF: the SVG is redrawn self-contained (its linked pictures embedded, its text as outlines), since the PDF engine reads no file. A linked picture is read only from a relative path to a file inside the SVG's own folder: an absolute path, a URL, or a path or symbolic link that leads out of the folder is never read, so an SVG cannot pull another file of the disk into the PDF. A picture left out, and a nested SVG, linked or held as a `data:` URI, which is drawn without its own links, give a warning. ← read the SVG, not its fallback. An image unchanged since generation (hash in the manifest) whose original file is still on disk, inside the Markdown folder, keeps its path and nothing is written, even when the embedded bytes were converted. `data:` URIs and paths outside the folder go to `<name>_assets/`. A written file gets the extension of its real format (converted bytes → `.png`). |
| IMG-05 | ⇄ | Alt text and title. | ↔ `docPr` `descr` and `title`. With `layout.images.captions`, the title also shows in a caption under the picture, which reads back as the title (LAY-19). |
| IMG-06 | ← | Template images (logo, cover, headers). | Never extracted. |
| IMG-07 | → | Same image used twice. | Read and embed once (by hash); a diagram is drawn once. A missing picture warns at each use. |
| IMG-08 | → | Remote URLs. | Not fetched (offline). Alt text + warning. ← source reuse (V2) restores the Markdown image of an unchanged block. |
| IMG-09 | ← | Charts, SmartArt, shapes. | Fallback image if the file has one, else dropped + warning. |
| IMG-10 | → | Path case differs from the file on disk (`Logo.png` vs `logo.png`). | Works on macOS/Windows, fails on Linux: resolve case-insensitively + warning. ← an unchanged image is found the same way, also for a Markdown path without a folder, so no second copy is written under the source's case. |
