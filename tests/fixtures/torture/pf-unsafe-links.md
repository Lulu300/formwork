---
title: Orbis unsafe links
---

[javascript](javascript:alert(1)), [upper](JAVASCRIPT:alert(2)), [entity](jav&#x61;script:alert(3)), [tab](java	script:alert(4)), [data](data:text/html;base64,PHNjcmlwdD5hbGVydCg1KTwvc2NyaXB0Pg==), [vbscript](vbscript:msgbox(6)).

Autolink: <javascript:alert(7)>.

Reference: [ref][bad].

[bad]: javascript:alert(8)

Image with a script URL: ![x](javascript:alert(9))

Safe ones: [https](https://acme.example), [mailto](mailto:a@acme.example), [tel](tel:+331), [ftp](ftp://acme.example), [file](file:///tmp/a), [relative](docs/a.md), [anchor](#top).

A title with quotes: [quote](https://acme.example "a \"quoted\" title' onmouseover='alert(10)").

An image title with quotes: ![alt](acme-logo.png "title\" onerror=\"alert(11)")
