import { t } from "../shared/i18n";
import type { OverlayWidget, WidgetLayout } from "../shared/types";

export interface PointerOrigin { readonly clientX: number; readonly clientY: number }
export interface CanvasSize { readonly width: number; readonly height: number }
export interface FrameSize { readonly width: number; readonly height: number; readonly parentWidth: number; readonly parentHeight: number }
export interface Box { readonly x: number; readonly y: number; readonly w: number; readonly h: number }
export interface DragRequest { readonly widget: OverlayWidget; readonly origin: PointerOrigin; readonly rect: CanvasSize; readonly size: FrameSize | null }
export interface HudZone extends Box { readonly id: string; readonly label: string; readonly hidden: string; readonly warning: string | null }

export const HUD_ZONES: readonly HudZone[] = [
  { id: "score", label: "Scores", hidden: " · cachés", x: 1046, y: 0, w: 234, h: 24, warning: "Il cache les scores et le chrono" },
  { id: "feed", label: "Fil des kills", hidden: "", x: 1036, y: 84, w: 236, h: 110, warning: null },
  { id: "chat", label: "Chat", hidden: "", x: 8, y: 452, w: 372, h: 176, warning: null },
  { id: "bar", label: "Sorts et objets", hidden: " · cachés", x: 432, y: 604, w: 416, h: 116, warning: "Il cache ta barre de sorts" },
  { id: "mm", label: "Minimap", hidden: " · cachée", x: 1060, y: 498, w: 220, h: 222, warning: "Il cache la minimap" },
];

export const STUDIO_WIDGETS: Readonly<Record<"rift" | "aram", readonly OverlayWidget[]>> = {
  rift: ["goldDiff", "objectives", "items", "summoners"],
  aram: ["goldDiff", "items", "summoners", "mayhem"],
};

const HINTS: Readonly<Record<OverlayWidget, string>> = {
  goldDiff: "Écart d'or de ton équipe, puis face à ton vis-à-vis. Dessous, la menace n°1 et ses deux alertes. Au survol : l'or de chaque ennemi.",
  objectives: "N'apparaît que si un objectif arrive dans moins de 2 minutes. Bip à 60, 30 et 10 s si les alertes sonores sont actives.",
  items: "L'objet à acheter et ce que ton or permet au prochain retour. Au survol : la page de build complète, un clic change la cible.",
  summoners: "Clique un sort quand l'ennemi l'utilise. La recharge compte les Bottes de lucidité et le Savoir cosmique.",
  mayhem: "Bonus et malus d'équilibrage de ton champion. En Mayhem, la note de chaque augment s'affiche sur les cartes du jeu.",
};

export const widgetHint = (widget: OverlayWidget): string => t(HINTS[widget]);

function band(value: number, words: readonly [string, string, string]): string {
  if (value < 30) { return words[0]; }
  return value > 60 ? words[2] : words[1];
}

export const positionWords = (layout: WidgetLayout): string =>
  t(`${band(layout.y, ["En haut", "Au milieu", "En bas"])} ${band(layout.x, ["à gauche", "au centre", "à droite"])}`);

const overlaps = (a: Box, b: Box): boolean =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

export const coveredZones = (box: Box): readonly HudZone[] =>
  HUD_ZONES.filter((zone) => zone.warning !== null && overlaps(box, zone));

export const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value));

export function maxOffset(size: FrameSize | null): { readonly x: number; readonly y: number } {
  if (size === null || size.parentWidth === 0 || size.parentHeight === 0) { return { x: 92, y: 92 }; }
  return { x: Math.max(0, 100 - (size.width / size.parentWidth) * 100), y: Math.max(0, 100 - (size.height / size.parentHeight) * 100) };
}

export function clampToFrame(layout: WidgetLayout, size: FrameSize | null): WidgetLayout {
  const max = maxOffset(size);
  return { ...layout, x: clamp(layout.x, 0, max.x), y: clamp(layout.y, 0, max.y) };
}

export function measureFrame(element: () => HTMLElement | null | undefined): FrameSize | null {
  const el = element();
  const parent = el?.parentElement ?? null;
  if (el === null || el === undefined || parent === null) { return null; }
  return { width: el.offsetWidth, height: el.offsetHeight, parentWidth: parent.clientWidth, parentHeight: parent.clientHeight };
}

export function observeFrame(element: () => HTMLElement | undefined, onSize: (size: FrameSize) => void): () => void {
  const el = element();
  const parent = el?.parentElement ?? null;
  if (el === undefined || parent === null) { return () => {}; }
  const observer = new ResizeObserver(() => {
    const size = measureFrame(element);
    if (size !== null) { onSize(size); }
  });
  observer.observe(el);
  observer.observe(parent);
  return () => { observer.disconnect(); };
}

export function observeContent(wrapper: () => HTMLElement | undefined, onBox: (box: Box) => void): () => void {
  const host = wrapper();
  if (host === undefined) { return () => {}; }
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
