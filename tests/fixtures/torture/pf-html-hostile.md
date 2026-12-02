---
title: "Globex <script>alert(1)</script> hostile"
subtitle: '"><img src=x onerror=alert(2)>'
author: "</title><script>alert(3)</script>"
---

# Head <img src=x onerror=alert(4)>

<script>alert(5)</script>

<div onclick="alert(6)">click</div>

<img src="x" onerror="alert(7)">

<a href="javascript:alert(8)">anchor</a>

<iframe src="https://evil.example"></iframe>

<svg onload="alert(9)"><circle r="1"/></svg>

<style>@import url(https://evil.example/x.css);</style>

<base href="https://evil.example/">

<form action="https://evil.example"><input name="x"></form>

<meta http-equiv="refresh" content="0;url=https://evil.example">

<object data="x.swf"></object>

| <b onmouseover=alert(10)>x</b> | <a href="javascript:alert(11)">y</a> |
|---|---|
| `<script>` | <!-- --><script>alert(12)</script> |

<table><tr><td onclick="alert(13)"><script>alert(14)</script>z</td></tr></table>

Text with </p></body></html> closing tags and <!-- unterminated comment
