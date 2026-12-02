import { DEFAULT_MODE_LAYOUT, DEFAULT_WIDGET_LAYOUTS } from "./ipc-defaults";
import type { InGameState, ModeLayout, OverlayConfig, OverlayWidget } from "./types";

export type LayoutPreset = "minimal" | "standard";

export const LAYOUT_PRESETS: readonly { readonly id: LayoutPreset; readonly label: string }[] = [
  { id: "minimal", label: "Minimaliste" },
  { id: "standard", label: "Standard" },
];

export function isAramGame(game: InGameState | null): boolean {
  return game !== null && game.aramModifiers !== null;
}

export function configForMode(config: OverlayConfig, aram: boolean): OverlayConfig {
  return aram ? { ...config, ...config.aram } : config;
}

export function mergeModeConfig(config: OverlayConfig, aram: boolean, next: OverlayConfig): OverlayConfig {
  const layout: ModeLayout = { enabledWidgets: next.enabledWidgets, widgets: next.widgets };
  return aram
    ? { ...next, enabledWidgets: config.enabledWidgets, widgets: config.widgets, aram: layout }
    : { ...next, aram: config.aram };
}

export function presetLayout(preset: LayoutPreset, aram: boolean): ModeLayout {
  if (preset === "standard") {
    return DEFAULT_MODE_LAYOUT;
  }
  const enabledWidgets: readonly OverlayWidget[] = aram
    ? ["items", "summoners", "mayhem"]
    : ["items", "summoners", "objectives"];
  return { enabledWidgets, widgets: DEFAULT_WIDGET_LAYOUTS };
}

export function withModeLayout(config: OverlayConfig, aram: boolean, layout: ModeLayout): OverlayConfig {
  return mergeModeConfig(config, aram, { ...configForMode(config, aram), ...layout });
}

export function withGlobalOpacity(config: OverlayConfig, opacity: number): OverlayConfig {
  const apply = (layout: ModeLayout): ModeLayout => ({
    ...layout,
    widgets: {
      goldDiff: { ...layout.widgets.goldDiff, opacity },
      objectives: { ...layout.widgets.objectives, opacity },
      items: { ...layout.widgets.items, opacity },
      summoners: { ...layout.widgets.summoners, opacity },
      mayhem: { ...layout.widgets.mayhem, opacity },
    },
  });
  return { ...config, ...apply(config), opacity, aram: apply(config.aram) };
}
