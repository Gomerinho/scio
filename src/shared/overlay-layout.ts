import type { InGameState, ModeLayout, OverlayConfig } from "./types";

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
