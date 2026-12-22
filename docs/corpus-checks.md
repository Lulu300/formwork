# Corpus checks

`scripts/convert-fixtures.sh` converts the fixtures, the torture documents and the synthetic templates to DOCX. `scripts/libreoffice-check.sh`, `scripts/schema-check.sh` and `scripts/pdf-check.sh` read the result. No private sample is read.

`convert-fixtures.sh <folder> <fixture>...` converts only the named fixtures. `pdf-check.sh` uses it for its six documents when there is no shared corpus. `libreoffice-check.sh` opens the documents with several workers, each with its own LibreOffice profile: half of the processors, at most 8, or `LIBREOFFICE_JOBS`.

## What fails

Each failure prints `FAIL <name>: <what>` and the script exits with an error.

| Failure | Cause |
|---|---|
| Duplicate name | Two producers write the same `<name>.docx` |
| Zero tests | The `torture::` filter ran no passing test or printed no document count |
| Missing output | A conversion leaves no file or an empty one, without a known failure in the `.expect` file of the torture document (`known: convert\|libreoffice\|schema` or `convert-error`) |
| Empty corpus | No fixture, no torture document or no DOCX |
| Unknown fixture | A fixture named after the folder does not exist |
| Bad archive | A DOCX is not a readable ZIP or lacks `word/document.xml` |
| LibreOffice | A document gives an error, no PDF or a timeout, or its worker stopped before the result |
| Part not stripped | `xsltproc` fails on a part before the schema check |

The output names every document left out by a known failure and the number of documents selected. `schema-check.sh` also prints one sorted line per document, `manifest <document> <validated parts>`, so that two runs can be compared. The [4.14.0 page](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/CORPUS-CHECKS.md) holds the manifest and timings of that release.

## Shared corpus

By default each check converts its own copy in a temporary folder. CI converts once and shares the result:

```sh
scripts/convert-fixtures.sh --corpus <empty folder>
FORMWORK_CORPUS=<folder> scripts/libreoffice-check.sh
```

`--corpus` ends by writing `formwork-corpus.seal`, with the commit, the Cargo profile and the SHA-256 of every file, and makes the folder read-only. Each check compares the folder with the seal before and after reading it. It stops when the seal is missing, when the commit, local changes or Cargo profile differ, or when a file was changed, added or removed.

To go back to one conversion per check in CI, start `ci.yml` by hand with `corpus: standalone`.

`scripts/fw/corpus.test.mjs` tests these rules with synthetic archives.
