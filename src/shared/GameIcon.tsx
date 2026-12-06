import { createSignal, Show, type JSX } from "solid-js";

interface GameIconProps {
  readonly src: string | null;
  readonly label: string;
  readonly size: number;
  readonly round?: boolean;
  readonly radius?: number | undefined;
  readonly class?: string | undefined;
  readonly title?: string;
}

function initials(label: string): string {
  const words = label.replaceAll(/[^\p{L}\p{N} ]/gu, "").split(" ").filter((word) => word.length > 2);
  if (words.length >= 2) {
    return `${words[0]?.[0] ?? ""}${words[1]?.[0] ?? ""}`.toUpperCase();
  }
  return label.slice(0, 2).toUpperCase();
}

export function GameIcon(props: GameIconProps): JSX.Element {
  const [failedSrc, setFailedSrc] = createSignal<string | null>(null);
  const visibleSrc = (): string | null => (props.src === failedSrc() ? null : props.src);
  const box = (): JSX.CSSProperties => ({
    width: `${String(props.size)}px`,
    height: `${String(props.size)}px`,
    "font-size": `${String(Math.max(9, Math.round(props.size * 0.34)))}px`,
    ...(props.radius === undefined ? {} : { "border-radius": `${String(props.radius)}px` }),
  });

  return (
    <span
      class={`relative inline-flex shrink-0 items-center justify-center overflow-hidden bg-base-300 font-semibold text-base-content/60 select-none ${props.round === true ? "rounded-full" : "rounded-[3px]"} ${props.class ?? ""}`}
      style={box()}
      title={props.title ?? props.label}
    >
      <Show when={visibleSrc()} fallback={<span aria-label={props.label}>{initials(props.label)}</span>}>
        {(src) => (
          <img
            src={src()}
            alt={props.label}
            draggable={false}
            decoding="async"
            class="h-full w-full object-cover"
            classList={{ "scale-110": props.round === true }}
            onError={() => {
              setFailedSrc(src());
            }}
          />
        )}
      </Show>
    </span>
  );
}
