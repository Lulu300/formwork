# CHECK-112: default template colours against the company template (Sonnet)

Goal: the default template and the default look may stay as they are only if nothing in them shows or holds the previous organization's name, and no colour comes from its brand guidelines. Check, and replace any match.

Read:
- AGENTS.md, including Private files;
- `docs/work/STATUS.md`: "User decisions (2026-12-08)", item 4;
- the default template's generator (`git log -- profiles/default/template.docx`), `profiles/default/`, `scripts/default-previews.sh`, and where the themes' colours are defined (`git grep` for the theme names).

Owns: the default template's generator, `profiles/default/`, the theme colour definitions, their tests and previews, and a CHANGELOG line under `[Unreleased]` if anything changes.

User decision (2026-12-08), word for word: "pour le dernier point, pour l'apparence du modèle par défaut, pour moi, non, C'est pas grave, le temps qu'il n'y a pas du tout de mention nulle part, que ce soit visuel pour l'utilisateur ou vraiment dans le fichier de template au nom de l'organisation précédente ou des couleurs qui auraient pu venir de la charte graphique de mon ancienne organisation, le temps qu'il n'y a pas ça. Franchement, il n'y a pas de souci."

## Deliver

1. Collect every colour of the company template in `samples/` (the one Word template at its top level): theme colour scheme, styles, direct formatting, shading, borders, shapes and pictures' fills, headers and footers.
2. Collect the same from `profiles/default/template.docx` and from the default profile's theme and the shipped themes.
3. A colour **matches** when it is the same RGB or within a CIEDE2000 distance of 5 of a company colour. Pure neutrals (black, white, equal-RGB greys) and colours of Word's stock Office theme do not count; count them apart.
4. Search the default template's parts (document, styles, headers, footers, `docProps`, `customXml`) and the themes for the organization's name and variants, as AUDIT-108 #1 did.
5. If anything matches, choose a new colour far from every company colour, change it at its source (the generator, then the template; the theme definition), render the previews again as the script does, and keep tests green.

## Acceptance

- Report only "match / no match" per area (theme scheme, styles, shapes, headers and footers, each theme), the counts, and what you changed. **Never write a colour value, a name or a file name from `samples/`**, in the report, a commit, a test or a message.
- "Done means" passes if anything changed; the default profile's tests (`crates/docx/tests/all/default_profile.rs`) included.
- Never touch the installed app, `/usr/local/bin/formwork` or the Formwork config folder; never start Word on the Mac.
- Branch `check/112-default-colours` from `main`, in `../md2docx-check112` (only if something changes; otherwise no branch). Report in at most 15 lines. Clean up per Disk hygiene.
