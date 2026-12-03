import type { JSX } from "solid-js";

import { Icon, type IconName } from "../shared/Icon";

type BannerTone = "warning" | "error" | "info";

const BORDERS: Readonly<Record<BannerTone, string>> = {
  warning: "border-l-warning",
  error: "border-l-error",
  info: "border-l-info",
};

const TEXTS: Readonly<Record<BannerTone, string>> = {
  warning: "text-warning",
  error: "text-error",
  info: "text-info",
};

export function Banner(props: { readonly tone: BannerTone; readonly icon: IconName; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <div
      role={props.tone === "info" ? "status" : "alert"}
      class={`flex flex-wrap items-center gap-2.5 rounded-[10px] border border-line border-l-[3px] bg-panel px-3 py-2 text-[13px] ${BORDERS[props.tone]}`}
    >
      <Icon name={props.icon} size={14} class={TEXTS[props.tone]} />
      {props.children()}
    </div>
  );
}
