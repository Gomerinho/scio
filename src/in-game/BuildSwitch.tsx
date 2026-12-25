import { Show, type JSX } from "solid-js";

import { BuildPicker } from "../shared/BuildPicker";
import { activePage } from "../shared/format";
import { t } from "../shared/i18n";
import type { BuildPage } from "../shared/types";

export function BuildSwitch(props: { readonly pages: readonly BuildPage[]; readonly activeId: string | null; readonly onSelect: (pageId: string) => void }): JSX.Element {
  return (
    <Show when={props.pages.length > 1}>
      <section class="mt-8">
        <h2 class="mb-4 text-lg font-semibold">{t("Changer de build")}</h2>
        <BuildPicker compact pages={props.pages} activeId={activePage(props.pages, props.activeId)?.id ?? null} onSelect={props.onSelect} />
      </section>
    </Show>
  );
}
