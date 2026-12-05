import { onCleanup, onMount } from "solid-js";

function closeOnEscape(close: () => void): (event: { readonly key: string }) => void {
  return (event) => {
    if (event.key === "Escape") {
      close();
    }
  };
}

export function useEscape(close: () => void): void {
  onMount(() => {
    const onKey = closeOnEscape(close);
    document.addEventListener("keydown", onKey);
    onCleanup(() => { document.removeEventListener("keydown", onKey); });
  });
}
