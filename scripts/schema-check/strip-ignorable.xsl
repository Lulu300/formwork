<?xml version="1.0" encoding="UTF-8"?>
<!--
  Removes the markup a consumer may ignore (ECMA-376 Part 3, Markup Compatibility), so that
  a part can be validated against the ECMA-376 Transitional schemas (SPEC §15):
  - elements and attributes in a namespace whose prefix an mc:Ignorable attribute lists;
  - the mc attributes themselves;
  - mc:AlternateContent, replaced by the content of its mc:Fallback.
  Used by scripts/schema-check.sh, with xsltproc.
-->
<xsl:stylesheet version="1.0"
    xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
    xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
  <xsl:output method="xml" encoding="UTF-8"/>

  <xsl:template match="text()|comment()|processing-instruction()">
    <xsl:copy/>
  </xsl:template>

  <xsl:template match="*">
    <xsl:variable name="uri" select="namespace-uri()"/>
    <xsl:if test="not(ancestor-or-self::*[@mc:Ignorable]/namespace::*[. = $uri]
        [contains(concat(' ', normalize-space(../@mc:Ignorable), ' '), concat(' ', name(), ' '))])">
      <xsl:copy>
        <xsl:apply-templates select="@*|node()"/>
      </xsl:copy>
    </xsl:if>
  </xsl:template>

  <xsl:template match="@*">
    <xsl:variable name="uri" select="namespace-uri()"/>
    <xsl:if test="not(ancestor::*[@mc:Ignorable]/namespace::*[. = $uri]
        [contains(concat(' ', normalize-space(../@mc:Ignorable), ' '), concat(' ', name(), ' '))])">
      <xsl:copy/>
    </xsl:if>
  </xsl:template>

  <xsl:template match="@mc:*"/>

  <xsl:template match="mc:AlternateContent">
    <xsl:apply-templates select="mc:Fallback/node()"/>
  </xsl:template>
</xsl:stylesheet>
