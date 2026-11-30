import { setOverlayHitRegions, type HitRegion } from "../shared/ipc";
import { ALL_WIDGETS } from "./OverlayLayoutChrome";

function measureHitRegions(): readonly HitRegion[] {
  return ALL_WIDGETS.flatMap((widget) =>
    [...document.querySelectorAll(`[data-widget="${widget}"] .scio-surface:not(.pointer-events-none)`)].map((surface) => {
      const rect = surface.getBoundingClientRect();
      return {
        widget,
        x: rect.left / window.innerWidth,
        y: rect.top / window.innerHeight,
        width: rect.width / window.innerWidth,
        height: rect.height / window.innerHeight,
      };
    }),
  );
}

export function publishHitRegions(): () => void {
  let lastSent = "";
  let frame = 0;
  const publish = (): void => {
    frame = 0;
    const regions = measureHitRegions();
    const serialized = JSON.stringify(regions);
    if (serialized !== lastSent) {
      lastSent = serialized;
      void setOverlayHitRegions(regions);
    }
  };
  const schedule = (): void => {
    if (frame === 0) {
      frame = window.requestAnimationFrame(publish);
    }
  };
  const observer = new MutationObserver(schedule);
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: ["style", "class"],
  });
  window.addEventListener("resize", schedule);
  schedule();
  return () => {
    observer.disconnect();
    window.removeEventListener("resize", schedule);
    window.cancelAnimationFrame(frame);
    void setOverlayHitRegions([]);
  };
}
