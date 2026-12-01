import type { AiProvider, DataSourceMode, EloBracket, FlashKey, Language, OverlayWidget } from "./types";

export interface WidgetLayout {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly opacity: number;
}

export interface ChampionPoolConfig {
  readonly top: readonly string[];
  readonly jungle: readonly string[];
  readonly mid: readonly string[];
  readonly bottom: readonly string[];
  readonly support: readonly string[];
}

export interface HotkeyConfig {
  readonly toggleOverlay: string;
  readonly editLayout: string;
  readonly interactiveUnlock: string;
  readonly flashTimers: boolean;
}

export interface ModeLayout {
  readonly enabledWidgets: readonly OverlayWidget[];
  readonly widgets: Readonly<Record<OverlayWidget, WidgetLayout>>;
}

export interface OverlayConfig extends ModeLayout {
  readonly opacity: number;
  readonly soundAlerts: boolean;
  readonly adaptiveHud: boolean;
  readonly aram: ModeLayout;
}

export interface AiConfig {
  readonly provider: AiProvider;
  readonly maxCallsPerGame: number;
  readonly model: string;
  readonly baseUrl: string;
}

export interface AppConfig {
  readonly language: Language;
  readonly eloBracket: EloBracket;
  readonly autostart: boolean;
  readonly autoHideMainOnGameStart: boolean;
  readonly autoCheckUpdates: boolean;
  readonly dataSource: DataSourceMode;
  readonly flashKey: FlashKey;
  readonly lcuLockfilePath: string;
  readonly championPool: ChampionPoolConfig;
  readonly hotkeys: HotkeyConfig;
  readonly overlay: OverlayConfig;
  readonly ai: AiConfig;
}
