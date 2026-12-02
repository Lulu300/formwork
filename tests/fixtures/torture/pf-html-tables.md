---
title: Orbis HTML tables
---

A span that passes the last row and overlaps a cell:

<table>
<tr><td rowspan="5">tall</td><td colspan="3">wide</td></tr>
<tr><td>a</td><td>b</td></tr>
</table>

A nested table and a list in a cell:

<table>
<thead><tr><th>Outer</th><th style="text-align: right">Right</th></tr></thead>
<tbody>
<tr><td><table><tr><td>inner</td></tr></table></td><td><ul><li>one</li><li>two</li></ul></td></tr>
<tr><td><em>em</em> <code>code</code> <a href="https://orbis.example">link</a><br>line</td><td align="center">c</td></tr>
</tbody>
</table>

A table with a blank line inside, which ends the HTML block:

<table>
<tr><td>before</td></tr>

<tr><td>after</td></tr>
</table>
