<!-- Settings › Home: the start view, the side of the folder column and the number of
     recent files, which the home page of the Convert tab reads; clearing the history;
     the pinned folders. -->
<script lang="ts">
  import type * as api from "#lib/api/settings.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import HistoryRow from "#lib/screens/home/HistoryRow.svelte";
  import PinnedFoldersCard from "#lib/screens/home/PinnedFoldersCard.svelte";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Card from "#lib/ui/Card.svelte";
  import RadioCard from "#lib/ui/RadioCard.svelte";
  import Select from "#lib/ui/Select.svelte";
  import { drawn, save } from "./save.svelte";
  import { recentCountChoices } from "./sections";
  import SettingRow from "./SettingRow.svelte";

  const settings = $derived(appSettings.settings);

  const VIEWS: { value: api.StartView; label: MessageKey }[] = [
    { value: "advanced", label: "settings.viewAdvanced" },
    { value: "simple", label: "settings.viewSimple" },
  ];
  const SIDES: { value: api.ColumnSide; label: MessageKey }[] = [
    { value: "left", label: "settings.columnLeft" },
    { value: "right", label: "settings.columnRight" },
  ];
</script>

{#key drawn.revision}
  <div class="full">
    <Card title={t("settings.layoutHeading")}>
      <div class="groups">
        <div class="group">
          <p class="caption" id="start-view-label">{t("settings.startView")}</p>
          <div class="cards" role="radiogroup" aria-labelledby="start-view-label">
            {#each VIEWS as view (view.value)}
              <RadioCard
                name="start-view"
                checked={settings.start_view === view.value}
                onselect={() => save({ start_view: view.value })}
              >
                {#snippet picture()}
                  <span class="layout" class:simple={view.value === "simple"} aria-hidden="true">
                    <span class="column"></span><span class="main"></span>
                  </span>
                {/snippet}
                {t(view.label)}
              </RadioCard>
            {/each}
          </div>
        </div>
        <div class="group">
          <p class="caption" id="column-label">{t("settings.column")}</p>
          <div class="cards" role="radiogroup" aria-labelledby="column-label">
            {#each SIDES as side (side.value)}
              <RadioCard
                name="folder-column"
                checked={settings.folder_column === side.value}
                onselect={() => save({ folder_column: side.value })}
              >
                {#snippet picture()}
                  <span class="layout {side.value}" aria-hidden="true">
                    <span class="column"></span><span class="main"></span>
                  </span>
                {/snippet}
                {t(side.label)}
              </RadioCard>
            {/each}
          </div>
        </div>
      </div>
    </Card>
  </div>

  <Card title={t("settings.recentHeading")}>
    <SettingRow label={t("settings.recentCount")}>
      {#snippet children(labelId)}
        <Select
          labelledby={labelId}
          options={recentCountChoices(settings.recent_count).map((count) => ({
            value: String(count),
            label: t("settings.recentLast", { count }),
          }))}
          value={String(settings.recent_count)}
          onchange={(count) => save({ recent_count: Number(count) })}
        />
      {/snippet}
    </SettingRow>
    <HistoryRow />
  </Card>

  <PinnedFoldersCard />
{/key}

<style>
  .groups {
    display: flex;
    flex-wrap: wrap;
    gap: 14px 28px;
  }

  .caption {
    margin: 0 0 8px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .cards {
    display: flex;
    gap: 10px;
    --theme-card-w: var(--layout-card-w);
    --theme-card-h: var(--layout-card-h);
  }

  /* A small window: the folder column on one side and the main card. */
  .layout {
    position: relative;
    display: block;
    height: 100%;
    border-radius: 6px;
    background: var(--stage);
    box-shadow: inset 0 0 0 1px var(--line-in);
  }

  .column {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 24%;
    border-radius: 6px 0 0 6px;
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
  }

  .layout.right .column {
    right: 0;
    left: auto;
    border-radius: 0 6px 6px 0;
  }

  .layout.simple .column {
    display: none;
  }

  .main {
    position: absolute;
    top: 16%;
    bottom: 16%;
    left: 34%;
    right: 10%;
    border-radius: 3px;
    background: var(--card);
    box-shadow: inset 0 0 0 1px var(--line-in);
  }

  .layout.simple .main {
    left: 20%;
    right: 20%;
  }

  .layout.right .main {
    left: 10%;
    right: 34%;
  }
</style>
