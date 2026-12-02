---
title: Orbis code spans
---

Simple `code`, then ``code with a ` backtick``, then ```two `` backticks```.

`` `starts with a backtick``, ``ends with a backtick` ``, `` ` `` alone.

A span with leading and trailing spaces: ` padded `, and only spaces: `  `.

A span across a line
break: `one
two`.

Markdown in code is text: `**not bold**`, `[not](link)`, `<b>not html</b>`, `&amp;`.

Dollars in code: `$5`, `$x$`, `M$`, `$$a$$`.

Field-like text in code: `{ PAGE }`, `{ DATE \@ "dd/MM/yyyy" }`, `{{body}}`.

Backslashes: `C:\Users\acme\file.txt`, `\n`, `\\`, ending with a backslash `\`.

Pipes in code outside a table: `a | b`.

Unicode in code: `é ü ß 漢字 🚀`.

Bold around code: **`bold code`**, *`italic code`*, ~~`struck code`~~.

Link around code: [`formwork convert`](https://acme.example/docs).

Unclosed backtick ` stays text.

Long code span: `Lorem_ipsum_dolor_sit_amet_consectetur_adipiscing_elit_sed_do_eiusmod_tempor_incididunt_ut_labore`.
