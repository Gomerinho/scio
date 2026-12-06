import { setOverlayHitRegions, subscribeOverlayClick, type HitRegion } from "../shared/ipc";
import { ALL_WIDGETS } from "./OverlayLayoutChrome";

const MIN_MEASURE_INTERVAL_MS = 250;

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
  let timer = 0;
  let lastRun = 0;
  const publish = (): void => {
    timer = 0;
    lastRun = performance.now();
    const regions = measureHitRegions();
    const serialized = JSON.stringify(regions);
    if (serialized !== lastSent) {
      lastSent = serialized;
      void setOverlayHitRegions(regions);
    }
  };
  const schedule = (): void => {
    if (timer === 0) {
      timer = window.setTimeout(publish, Math.max(0, MIN_MEASURE_INTERVAL_MS - (performance.now() - lastRun)));
    }
  };
  const observed = new Set<Element>();
  const resizeObserver = new ResizeObserver(schedule);
  const syncObserved = (): void => {
    const current = new Set(document.querySelectorAll("[data-widget] .scio-surface"));
    for (const el of observed) {
      if (!current.has(el)) {
        resizeObserver.unobserve(el);
        observed.delete(el);
      }
    }
    for (const el of current) {
      if (!observed.has(el)) {
        resizeObserver.observe(el);
        observed.add(el);
      }
    }
  };
  const observer = new MutationObserver((records) => {
    const childChanged = records.some((record) => record.type === "childList");
    if (childChanged) {
      syncObserved();
    }
    if (
      childChanged
      || records.some((record) => record.target instanceof HTMLElement && record.target.dataset["widget"] !== undefined)
    ) {
      schedule();
    }
  });
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["style"],
  });
  syncObserved();
  window.addEventListener("resize", schedule);
  schedule();
  return () => {
    observer.disconnect();
    resizeObserver.disconnect();
    observed.clear();
    window.removeEventListener("resize", schedule);
    window.clearTimeout(timer);
    void setOverlayHitRegions([]);
  };
}

export function forwardOverlayClicks(isLocked: () => boolean): () => void {
  const unlisten = subscribeOverlayClick(({ x, y }) => {
    if (!isLocked()) {
      return;
    }
    const button = document.elementFromPoint(x * window.innerWidth, y * window.innerHeight)?.closest("button");
    if (button?.disabled === false) {
      button.click();
    }
  });
  return () => {
    void unlisten.then((stop) => { stop(); });
  };
}
