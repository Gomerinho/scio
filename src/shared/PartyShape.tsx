import type { JSX } from "solid-js";

import type { Grouping, Party } from "./memory-types";

const SHAPES = [
  "M5 0.5 9.5 5 5 9.5 0.5 5Z",
  "M5 0.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 1 0 0-8.4Z",
  "M5 0.8 9.4 9H0.6Z",
  "M1 1h8v8H1Z",
] as const;

export function PartyShape(props: { readonly party: Party }): JSX.Element {
  return <svg viewBox="0 0 10 10" width="9" height="9" aria-hidden="true" class="shrink-0"><path d={SHAPES[props.party.id % SHAPES.length]} fill="currentColor" /></svg>;
}

export const partyOf = (grouping: Grouping | null | undefined): Party | null => (grouping === undefined || grouping === "alone" ? null : grouping);

export function byParty<T extends { readonly party: Grouping | null }>(team: readonly T[]): readonly T[] {
  const anchor = (seat: T, index: number): number =>
    partyOf(seat.party) === null ? index : team.findIndex((other) => partyOf(other.party)?.id === partyOf(seat.party)?.id);
  return team
    .map((seat, index) => ({ seat, key: anchor(seat, index), index }))
    .toSorted((a, b) => a.key - b.key || a.index - b.index)
    .map((entry) => entry.seat);
}
