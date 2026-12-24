import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { ExploreResult } from "../shared/types";
import { POOL_ROLES } from "./champions-model";
import type { ChampionsPageProps } from "./explore-state";
import { PoolSheetBody } from "./PoolRoleRow";
import { MatchupsSheet, Sheet } from "./Sheets";

export function ChampionDrawers(props: { readonly page: ChampionsPageProps; readonly data: ExploreResult | undefined; readonly onClose: () => void }): JSX.Element {
  return (
    <>
      <Show when={props.data}>
        {(data) => (
          <MatchupsSheet
            champion={data().champion}
            matchups={data().matchups}
            base={data().winRate}
            personal={props.page.memory.stats().rift.matchups}
            onPick={(name) => { props.page.shell.state.pickOpponent(name); props.onClose(); }}
            onClose={() => { props.onClose(); }}
          />
        )}
      </Show>
      <Show when={props.page.shell.poolOpen()}>
        <Sheet
          title={t("Ton champion pool")}
          subtitle={t("Mis en avant dans la recherche Champions et dans le Draft de Champ Select.")}
          onClose={() => { if (props.page.shell.closePool()) { props.page.onBackToHub(); } }}
        >
          {() => (
            <PoolSheetBody
              roles={POOL_ROLES}
              pool={props.page.shell.pool.pool()}
              names={props.page.store.championNames()}
              stats={props.page.memory.stats().rift}
              onImportHistory={props.page.memory.importHistory}
              onChange={props.page.shell.pool.change}
            />
          )}
        </Sheet>
      </Show>
    </>
  );
}
