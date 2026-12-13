## ENC · Encoding and platform

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| ENC-01 | ⇄ | BOM, encodings. | UTF-8 only. Strip the BOM on input: from the Markdown, and from each XML part of a DOCX or template, which some tools write with one. |
| ENC-02 | ⇄ | Line endings. | → CRLF lines read as LF lines: code blocks hold no CR, so a CRLF file gives the same document and its unchanged blocks come back byte for byte. A lone CR (classic Mac OS) reads as LF, so the front matter is found; CRLF stays. So `version bump` (MCP `bump_version`) and `--write-back` rewrite a lone-CR file with LF line endings. ← Keep the original line endings when the source is known (CRLF when the embedded source has one), else LF. |
| ENC-03 | → | Tabs in list indentation. | A tab counts as 4 columns (CommonMark). |
| ENC-04 | ⇄ | macOS stores file names in Unicode NFD (`é` = `e` + accent). | Compare paths in NFC. |
| ENC-05 | → | Word for Mac is sandboxed. | Moved to PDF-01. |
| ENC-06 | → | The Markdown is saved by another program or job while it converts; writing the values back would undo that edit. | `--write-back` and `version bump` replace the file atomically, only if it still holds the bytes that were read; Formwork writers take turns. Changed or gone: the conversion keeps its outputs, writes nothing back (`input_updated: false`) and warns; `version bump` starts again from the new content. A file the conversion cannot write, because another program holds it without sharing writes (Windows) or it is read-only, is left alone the same way, with a warning that gives the reason; `version bump` fails with the error. A program that saves between that comparison and the rename is not seen. |
