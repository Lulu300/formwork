---
title: Orbis Word and XML lookalikes
---

Text that looks like Word field codes: { PAGE }, { NUMPAGES }, { DATE \@ "dd/MM/yyyy" }, { MERGEFIELD Name }, {{body}}, {{title}}.

Text that looks like XML: <w:p><w:r><w:t>injected</w:t></w:r></w:p>, ]]>, <![CDATA[x]]>, <?xml version="1.0"?>.

Escaped XML in text: \<w:t\> and &lt;w:br/&gt;.

Placeholders of the template in the body: TITRE, x.yz, JJ/MM/AAAA, MM/AA, XX juin 2026, AUTEURS, JOURSEMAINE.

Quotes and apostrophes for XML attributes: " ' &quot; &apos;.

A long run of ampersands: &&&& and less-than signs: <<<< and greater-than: >>>>.

Bookmark-like names: _FormworkCode1, _FormworkQuote2, _Toc123456, _GoBack.

Custom XML namespace: urn:formwork:v1.
