import type { PlayerSnapshot } from "../shared/types";

export interface Teams {
  readonly local: PlayerSnapshot | null;
  readonly allies: readonly PlayerSnapshot[];
  readonly enemies: readonly PlayerSnapshot[];
}

export function splitTeams(players: readonly PlayerSnapshot[]): Teams {
  const local = players.find((player) => player.isLocalPlayer) ?? null;
  const allyTeam = local?.team ?? players[0]?.team ?? "";
  return {
    local,
    allies: players.filter((player) => player.team === allyTeam),
    enemies: players.filter((player) => player.team !== allyTeam),
  };
}

export function decimal(value: number): string {
  return value.toFixed(1).replace(".", ",");
}

export function perMinute(value: number, gameTimeSec: number): string {
  return gameTimeSec < 60 ? "—" : decimal(value / (gameTimeSec / 60));
}

export function kdaRatio(player: PlayerSnapshot): string {
  return player.deaths === 0 ? "Parfait" : decimal((player.kills + player.assists) / player.deaths);
}
