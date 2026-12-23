// What the selects and switches of the Layout tab offer, in the UI language.

import type * as api from "#lib/api/layout.ts";
import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
import { formatNumber } from "#lib/ui/number.ts";
import {
  type Choice,
  formatSample,
  imageWidths,
  LINE_SPACINGS,
  PAGE_FORMATS,
  PAGE_POSITIONS,
  positionText,
  TOC_LEVELS,
} from "./layout";

interface Option<T extends string> {
  value: T;
  label: string;
}

/** The options of each row for a variant in `lang` whose pictures are at most `imageWidth` percent wide. Reactive. */
export function layoutOptions(lang: string, imageWidth: number | null) {
  const template: Option<"template"> = { value: "template", label: t("layout.asTemplate") };
  const choices: Option<Choice>[] = [
    template,
    { value: "on", label: t("layout.yes") },
    { value: "off", label: t("layout.no") },
  ];
  const tableWidths: Option<api.TableWidth | "template">[] = [
    template,
    { value: "content", label: t("layout.widthContent") },
    { value: "page", label: t("layout.widthPage") },
  ];
  const borders: Option<api.TableBorders | "template">[] = [
    template,
    { value: "grid", label: t("layout.bordersGrid") },
    { value: "horizontal", label: t("layout.bordersHorizontal") },
  ];
  const imageAligns: Option<api.PageNumberPosition | "template">[] = [
    template,
    { value: "left", label: t("layout.left") },
    { value: "center", label: t("layout.center") },
    { value: "right", label: t("layout.right") },
  ];
  /** Rows no template can carry (page break after headings, captions, number columns, lists kept with their introduction, TOC fill, proofing): "As the template" changes nothing. */
  const nothingOrOn: Option<"template" | "on">[] = [
    { value: "template", label: t("layout.asTemplateNothing") },
    { value: "on", label: t("layout.yes") },
  ];
  /** The page break after the TOC: unset, Formwork adds one. */
  const tocBreaks: Option<"template" | "off">[] = [
    { value: "template", label: t("layout.asTemplateBreak") },
    { value: "off", label: t("layout.no") },
  ];
  const custom: Option<"template" | "custom">[] = [template, { value: "custom", label: t("layout.custom") }];
  const padding: Option<"template" | "custom">[] = [template, { value: "custom", label: t("layout.paddingCustom") }];
  return {
    choices,
    tableWidths,
    borders,
    imageAligns,
    nothingOrOn,
    tocBreaks,
    custom,
    padding,
    pageFormats: [template, ...PAGE_FORMATS.map((format) => ({ value: format, label: formatSample(format, lang) }))],
    pagePositions: [template, ...PAGE_POSITIONS.map((position) => ({ value: position, label: positionText(position, t) }))],
    spacings: [
      template,
      ...LINE_SPACINGS.map((spacing) => ({ value: String(spacing), label: formatNumber(spacing, uiLanguage()) })),
      { value: "other", label: t("layout.other") },
    ],
    imageWidths: [
      template,
      ...imageWidths(imageWidth).map((width) => ({ value: String(width), label: t("layout.percent", { count: width }) })),
    ],
    tocLevels: [
      template,
      ...TOC_LEVELS.map((count) => ({
        value: String(count),
        label: count === 1 ? t("layout.tocLevel1") : t("layout.tocLevelsTo", { count }),
      })),
    ],
  };
}
