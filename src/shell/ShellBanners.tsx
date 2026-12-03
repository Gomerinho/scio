import { Show, type JSX } from "solid-js";

import type { ScioStore } from "../shared/store";
import type { Updater } from "../shared/updater";
import { UpdateBanner } from "../UpdateBanner";
import { Banner } from "./Banner";

export function ShellBanners(props: {
  readonly store: ScioStore;
  readonly updater: Updater;
  readonly memoryError: string | null;
}): JSX.Element {
  return (
    <>
      <Show when={props.store.overlayStatus().hotkeyError}>
        {(err) => <Banner tone="warning" icon="alert">{() => err()}</Banner>}
      </Show>
      <Show when={props.memoryError}>
        {(msg) => <Banner tone="error" icon="alert">{() => msg()}</Banner>}
      </Show>
      <UpdateBanner updater={props.updater} />
    </>
  );
}
