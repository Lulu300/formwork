# 9. Images

## MD → DOCX

- Relative paths resolve from the Markdown file's folder. Absolute paths and `data:` URIs are accepted.
- Remote URLs are not fetched (offline). The alt text is inserted with a warning.
- Size: native, capped to the text width (IMG-02), or to the share of it `layout.images.max_width` sets (LAY-13). A picture alone in its paragraph takes `layout.images.align` (LAY-14) and, with a title, a caption under it when `layout.images.captions` is on (LAY-19): see [layout rules](md-to-docx-layout.md#pictures).
- Missing file: placeholder with alt text + warning.
- SVG is embedded with a PNG fallback. WebP and TIFF are converted to PNG. AVIF is refused with a warning (no pure-Rust decoder).
- Each image's original path is recorded in the image manifest.

## DOCX → MD

The output folder is the folder of the output `.md`.

| Case | Image written to |
|---|---|
| In the manifest, original path inside the Markdown folder | Same relative path as before |
| In the manifest, original path outside (absolute or `../`) | `<name>_assets/<original file name>` |
| Not in the manifest (new image, replaced image, plain mode) | `<name>_assets/image-001.png`… |

- An image unchanged since generation (its hash is in the manifest) whose original file is still on disk, inside the Markdown folder, keeps its path, and nothing is written, even when the embedded bytes were converted (WebP → PNG). `data:` URIs and paths outside the folder go to `<name>_assets/`.
- A file that already exists with the same content is reused. A different file with the same name is never overwritten: the new image gets a `-2` suffix.
- A written file gets the extension of its real format.
- Images are never written as base64.
- Images from the template (logo, cover page, headers) are never extracted.
