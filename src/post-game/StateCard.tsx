import { For, Match, Show, Switch, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { LoadState } from "../shared/memory";
import { Skeleton } from "../shared/Skeleton";
import { Portrait, PortraitName } from "../shell/Portrait";

export interface Preview { readonly title: string; readonly detail: string }

export function RestingPortrait(props: { readonly champion: string | null }): JSX.Element {
  return (
    <Portrait champion={props.champion} dim>
      {() => <PortraitName name={props.champion ?? t("Historique")} />}
    </Portrait>
  );
}

export function StateCard(props: { readonly title: string; readonly previews?: readonly Preview[]; readonly children?: () => JSX.Element }): JSX.Element {
  return (
    <section class="rounded-sm border border-line bg-panel p-8">
      <h2 class="text-title text-balance">{props.title}</h2>
      <Show when={props.previews}>
        {(previews) => (
          <ul class="mt-6 space-y-4">
            <For each={previews()}>{(preview) => <li><p class="text-lg font-semibold">{preview.title}</p><p class="mt-1 text-muted">{preview.detail}</p></li>}</For>
          </ul>
        )}
      </Show>
      {props.children?.()}
    </section>
  );
}

export function LoadFailed(props: { readonly title: string; readonly onRetry: () => void }): JSX.Element {
  return (
    <StateCard title={props.title}>
      {() => <button type="button" class="mt-6 h-9 rounded-sm bg-base-300 px-4 font-semibold hover:bg-frame" onClick={() => { props.onRetry(); }}>{t("Réessayer")}</button>}
    </StateCard>
  );
}

export function TabState(props: {
  readonly state: LoadState;
  readonly empty: boolean;
  readonly champion: string | null;
  readonly failedTitle: string;
  readonly onRetry: () => void;
  readonly whenEmpty: () => JSX.Element;
  readonly children: () => JSX.Element;
}): JSX.Element {
  const ready = (): boolean => props.state === "ready" && !props.empty;
  return (
    <>
      <Show when={!ready()}><RestingPortrait champion={props.champion} /></Show>
      <Switch fallback={<Skeleton />}>
        <Match when={ready()}>{props.children()}</Match>
        <Match when={props.state === "ready"}>{props.whenEmpty()}</Match>
        <Match when={props.state === "failed"}><LoadFailed title={t(props.failedTitle)} onRetry={props.onRetry} /></Match>
      </Switch>
    </>
  );
}
