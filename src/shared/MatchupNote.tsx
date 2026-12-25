import { createEffect, createMemo, createResource, createSignal, on, onCleanup, Show, type Accessor, type JSX } from "solid-js";

import { t } from "./i18n";
import { fetchMatchupNote, saveMatchupNote } from "./ipc";
import { errorMessage } from "./store-effects";
import type { InGameState, MatchDecision } from "./types";

const OPENING_WINDOW_SEC = 120;
const AUTOSAVE_DELAY_MS = 500;
export const MAX_NOTE_LENGTH = 280;
const NEAR_LIMIT = 40;

export interface NotePair { readonly champion: string; readonly opponent: string }

export interface NoteState {
  readonly draft: Accessor<string>;
  readonly loading: Accessor<boolean>;
  readonly status: Accessor<string | null>;
  readonly failed: Accessor<boolean>;
  readonly edit: (value: string) => void;
  readonly save: () => void;
}

function createDebouncer(delayMs: number, run: () => void): { schedule: () => void; cancel: () => void } {
  let timer = 0;
  const cancel = (): void => {
    if (timer !== 0) {
      window.clearTimeout(timer);
      timer = 0;
    }
  };
  return {
    cancel,
    schedule: () => {
      cancel();
      timer = window.setTimeout(() => { timer = 0; run(); }, delayMs);
    },
  };
}

export function createNoteState(pair: Accessor<NotePair>): NoteState {
  const [draft, setDraft] = createSignal("");
  const [loading, setLoading] = createSignal(true);
  const [status, setStatus] = createSignal<string | null>(null);
  const [failed, setFailed] = createSignal(false);
  let target: NotePair | null = null;
  let saved = "";

  const fail = (message: string): void => { setFailed(true); setStatus(message); };
  const flush = (): void => {
    autosave.cancel();
    const old = target;
    const value = draft();
    if (old !== null && value !== saved) {
      void saveMatchupNote(old.champion, old.opponent, value).catch((err: unknown) => {
        fail(`Note ${old.champion} vs ${old.opponent} non enregistrée : ${errorMessage(err)}`);
      });
    }
  };

  const save = (): void => {
    autosave.cancel();
    const current = target;
    const value = draft();
    if (current === null || loading() || value === saved) { return; }
    void saveMatchupNote(current.champion, current.opponent, value).then(
      (note) => { if (target === current) { saved = note; setFailed(false); setStatus(t("Enregistrée")); } },
      (err: unknown) => { if (target === current) { fail(errorMessage(err)); } },
    );
  };

  const autosave = createDebouncer(AUTOSAVE_DELAY_MS, save);

  const pairKey = createMemo(() => `${pair().champion}\u0000${pair().opponent}`);
  createEffect(on(pairKey, () => {
    flush();
    const next = pair();
    target = next;
    saved = "";
    setDraft("");
    setStatus(null);
    setFailed(false);
    setLoading(true);
    void fetchMatchupNote(next.champion, next.opponent).then(
      (note) => { if (target === next) { saved = note; setDraft(note); setLoading(false); } },
      (err: unknown) => { if (target === next) { fail(errorMessage(err)); } },
    );
  }));
  onCleanup(flush);

  const edit = (value: string): void => {
    setDraft(value);
    setStatus(null);
    autosave.schedule();
  };
  return { draft, loading, status, failed, edit, save };
}

function remaining(draft: string): string {
  const left = MAX_NOTE_LENGTH - draft.length;
  return left > NEAR_LIMIT ? "" : `${String(left)} ${t("caractères restants")}`;
}

export function MatchupNoteEditor(props: NotePair & { readonly onClose?: () => void; readonly onDraft?: (draft: string) => void }): JSX.Element {
  const note = createNoteState(() => ({ champion: props.champion, opponent: props.opponent }));
  createEffect(() => { if (!note.loading()) { props.onDraft?.(note.draft()); } });
  return (
    <section>
      <header class="flex items-baseline gap-4">
        <h2 class="text-lg font-semibold">{t("Ta note contre")} {props.opponent}</h2>
        <Show when={props.onClose}>
          {(close) => <button type="button" class="ml-auto font-semibold text-muted hover:text-base-content" onClick={() => { close()(); }}>{t("Fermer")}</button>}
        </Show>
      </header>
      <textarea
        class="mt-2 block w-full resize-none rounded-sm bg-panel px-3 py-2 placeholder:text-muted"
        rows={3} maxLength={MAX_NOTE_LENGTH} aria-label={`Note ${props.champion} vs ${props.opponent}`}
        placeholder="Ex. All-in niveau 3, garde ton flash pour son E." disabled={note.loading()} value={note.draft()}
        onInput={(event) => { note.edit(event.currentTarget.value); }}
        onBlur={() => { note.save(); }}
        onKeyDown={(event) => { if ((event.ctrlKey || event.metaKey) && event.key === "Enter") { event.preventDefault(); note.save(); } }}
      />
      <p class="mt-1 min-h-4 text-xs" classList={{ "text-error": note.failed(), "text-muted": !note.failed() }} role="status">
        {note.status() ?? remaining(note.draft())}
      </p>
    </section>
  );
}

export function OpeningMatchupNote(props: { readonly game: InGameState; readonly decision: MatchDecision | null; readonly class?: string }): JSX.Element {
  const pair = createMemo<NotePair | null>(() => {
    const lane = props.game.gameTimeSec < OPENING_WINDOW_SEC ? (props.decision?.gold.laneDiff ?? null) : null;
    return lane !== null && lane.opponentChampion.length > 0 ? { champion: lane.localChampion, opponent: lane.opponentChampion } : null;
  }, null, { equals: (a, b) => a?.champion === b?.champion && a?.opponent === b?.opponent });
  const [note] = createResource(pair, (p) => fetchMatchupNote(p.champion, p.opponent).catch(() => ""));
  return (
    <Show when={pair() === null ? undefined : note()}>
      {(text) => <div class={props.class}><p class="scio-surface rounded-box px-3 py-2 text-sm"><span class="scio-label mr-2">Ta note</span>{text()}</p></div>}
    </Show>
  );
}
