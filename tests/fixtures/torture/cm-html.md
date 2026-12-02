---
title: Orbis raw HTML
---

Inline tags: <u>underlined</u>, H<sub>2</sub>O, E = mc<sup>2</sup>, press <kbd>Ctrl</kbd>+<kbd>S</kbd>, a line<br>break, another<br/>break.

Unsupported inline tags keep their text: <span style="color:red">red text</span>, <mark>marked</mark>, <abbr title="Acme Corp">ACME</abbr>, <b>bold tag</b>, <i>italic tag</i>, <strong>strong tag</strong>, <em>em tag</em>, <code>code tag</code>, <a href="https://acme.example">anchor tag</a>.

Entities: &amp; &lt; &gt; &quot; &copy; &eacute; &nbsp;x &#169; &#xA9; &#8364; &#x1F680; &unknownentity; &#0; &#xFFFE;.

An ampersand alone: Acme & Orbis, AT&T, 5 &lt 6.

Angle brackets: a < b > c, <not a tag, 1<2.

<div class="note">
A div block keeps its text.
</div>

<details>
<summary>Click to open</summary>

Hidden content of the details block.

</details>

<p align="center">A centered HTML paragraph.</p>

<!-- A comment on its own line -->

Text with an inline <!-- hidden note --> comment.

<table>
<tr><th rowspan="2">Item</th><th colspan="2">Price</th></tr>
<tr><th>Net</th><th>Gross</th></tr>
<tr><td>Pen</td><td align="right">1,00</td><td align="right">1,20</td></tr>
<tr><td colspan="3">Total <strong>2,20</strong></td></tr>
</table>

<script>alert("never run")</script>

<style>body { color: red }</style>
