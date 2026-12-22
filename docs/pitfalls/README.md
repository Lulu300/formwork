# Markdown ⇄ Word pitfalls

Each pitfall has an ID and a rule. `crates/core/src/message.rs` holds their messages, under a key `<ID>.<detail>`: an ID with no key there gives no message of its own. A rule does not always name its warnings. Fixture folders and tests in `tests/` name the ID they cover.

`formwork check` lists the warnings a conversion of one Markdown file would give, and a few that only a check sees, such as a table of contents typed by hand (FLD-02). It cannot see the traps of the other steps: DOCX → MD, the profile and template commands, and the PDF engines. Those commands warn themselves.

## Evidence

[`evidence.json`](evidence.json) links an ID to its tests (file and test name) and to dated manual checks. A fixture folder name is only a name match. It is not coverage. `node scripts/fw/pitfalls.mjs` prints the counts and `node --test scripts/fw/*.test.mjs` runs the check. It fails on a missing file or test name, an unresolved ID, an expired manual check or exception, and on an ID added after the index with no passing test or dated manual check. The older IDs listed under `baseline` stay advisory until they gain evidence. A skipped test (`#[ignore]` or a printed `skipped:`) is not evidence. A moved or retired row keeps its ID and gets no new evidence.

Decisions cited in the rules: `V4-Dn`, `D1` and `D5` (marked fields) are in the [V4 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/V4.md), `D18` in the [V3 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/archive/V3.md).

Direction: `→` MD to DOCX · `←` DOCX to MD · `⇄` both.

## Files

A pitfall ID starts with its category: `TPL-07` is in [TPL.md](TPL.md).

| Category | File |
|---|---|
| INL · Inline formatting | [INL.md](INL.md) |
| TXT · Text and escaping | [TXT.md](TXT.md) |
| TYP · Typography (V3) | [TYP.md](TYP.md) |
| HDG · Headings | [HDG.md](HDG.md) |
| LST · Lists | [LST.md](LST.md) |
| COD · Code blocks | [COD.md](COD.md) |
| TBL · Tables | [TBL.md](TBL.md) |
| QUO · Quotes and callouts | [QUO.md](QUO.md) |
| BRK · Breaks and structure | [BRK.md](BRK.md) |
| LNK · Links and anchors | [LNK.md](LNK.md) |
| IMG · Images | [IMG.md](IMG.md) |
| FMT · Front matter | [FMT.md](FMT.md) |
| WRD · Content created in Word | [WRD.md](WRD.md) |
| FLD · Fields and TOC | [FLD.md](FLD.md) |
| FTN · Footnotes | [FTN.md](FTN.md) |
| PRF · Profiles | [PRF.md](PRF.md) |
| TPL · Templates | [TPL.md](TPL.md) |
| LAY · Layout rules (V4) | [LAY.md](LAY.md) |
| HTM · Raw HTML | [HTM.md](HTM.md) |
| ENC · Encoding and platform | [ENC.md](ENC.md) |
| PDF · PDF export | [PDF.md](PDF.md) |
| SMP · Theme output (V4) | [SMP.md](SMP.md) |
| MTH · Math (V3) | [MTH.md](MTH.md) |
| MER · Mermaid (V4) | [MER.md](MER.md) |
