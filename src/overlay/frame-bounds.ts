import type { OverlayWidget, WidgetLayout } from "../shared/types";

export interface PointerOrigin {
  readonly clientX: number;
  readonly clientY: number;
}

export interface CanvasSize {
  readonly width: number;
  readonly height: number;
}

export interface FrameSize {
  readonly width: number;
  readonly height: number;
  readonly parentWidth: number;
  readonly parentHeight: number;
}

export interface Box {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

export interface DragRequest {
  readonly widget: OverlayWidget;
  readonly origin: PointerOrigin;
  readonly rect: CanvasSize;
  readonly size: FrameSize | null;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function maxOffset(size: FrameSize | null): { readonly x: number; readonly y: number } {
  if (size === null || size.parentWidth === 0 || size.parentHeight === 0) {
    return { x: 92, y: 92 };
  }
  return {
    x: Math.max(0, 100 - (size.width / size.parentWidth) * 100),
    y: Math.max(0, 100 - (size.height / size.parentHeight) * 100),
  };
}

export function clampToFrame(layout: WidgetLayout, size: FrameSize | null): WidgetLayout {
  const max = maxOffset(size);
  return { ...layout, x: clamp(layout.x, 0, max.x), y: clamp(layout.y, 0, max.y) };
}

export function measureFrame(element: () => HTMLElement | null | undefined): FrameSize | null {
  const el = element();
  const parent = el?.parentElement ?? null;
  if (el === null || el === undefined || parent === null) {
    return null;
  }
  return { width: el.offsetWidth, height: el.offsetHeight, parentWidth: parent.clientWidth, parentHeight: parent.clientHeight };
}

export function observeFrame(element: () => HTMLElement | undefined, onSize: (size: FrameSize) => void): () => void {
  const el = element();
  const parent = el?.parentElement ?? null;
  if (el === undefined || parent === null) {
    return () => {};
  }
  const observer = new ResizeObserver(() => {
    const size = measureFrame(element);
    if (size !== null) {
      onSize(size);
    }
  });
  observer.observe(el);
  observer.observe(parent);
  return () => { observer.disconnect(); };
}

export function observeContent(wrapper: () => HTMLElement | undefined, onBox: (box: Box) => void): () => void {
  const host = wrapper();
  if (host === undefined) {
    return () => {};
  }
  const observer = new ResizeObserver(() => {
    const root = host.firstElementChild;
    if (root instanceof HTMLElement) {
      observer.observe(root);
      onBox({ x: root.offsetLeft, y: root.offsetTop, w: root.offsetWidth, h: root.offsetHeight });
    }
  });
  observer.observe(host);
  return () => { observer.disconnect(); };
}
