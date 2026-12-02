---
title: Orbis code blocks
---

Indented code:

    fn main() {
        println!("indented");
    }

Indented code with a blank line inside:

    first

    second

Fenced with backticks and an info string:

```rust
let total: u32 = items.iter().map(|i| i.price).sum();
```

Fenced with tildes:

~~~python
print("tildes")
~~~

Info string with attributes:

```js title="app.js" {1,3}
const a = 1;
const b = 2;
const c = a + b;
```

Unknown language:

```acme-dsl
WIDGET 42 -> warehouse
```

No language:

```
plain text block
```

A longer fence holding a shorter one:

````markdown
```bash
echo nested
```
````

Tildes holding backticks:

~~~
```
inner fence
```
~~~

Leading spaces, tabs and blank lines kept:

```text
  two spaces
	one tab
		two tabs

    four spaces after a blank line


two blank lines above
```

A fence with an empty body:

```
```

Trailing spaces inside code:   

```
trailing   
```

Code with Markdown characters: `* _ [ ] < > # | $ \ ~`

```
* not a list
# not a heading
| not | a | table |
$x$ not math
<!-- not a comment -->
<b>not HTML</b>
&amp; not an entity
{ PAGE } not a field
```

A very long line:

```
Lorem_ipsum_dolor_sit_amet_consectetur_adipiscing_elit_sed_do_eiusmod_tempor_incididunt_ut_labore_et_dolore_magna_aliqua_Ut_enim_ad_minim_veniam_quis_nostrud_exercitation_ullamco_laboris_nisi_ut_aliquip_ex_ea_commodo_consequat
```

Two blocks in a row:

```sh
echo one
```

```sh
echo two
```

Fence indented by two spaces:

  ```
  indented fence
    keeps relative indent
  ```

Unclosed fence at the end of the document:

```
never closed
