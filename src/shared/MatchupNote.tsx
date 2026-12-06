import { createEffect, createMemo, createResource, createSignal, on, onCleanup, Show, type Accessor, type JSX } from "solid-js";

import { t } from "./i18n";
import { fetchMatchupNote, saveMatchupNote } from "./ipc-memory";
import { errorMessage } from "./store-effects";
import type { InGameState, MatchDecision } from "./types";

const OPENING_WINDOW_SEC = 120;
const AUTOSAVE_DELAY_MS = 500;
export const MAX_NOTE_LENGTH = 280;

export interface NotePair {
  readonly champion: string;
  readonly opponent: string;
}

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

  const flush = (): void => {
    autosave.cancel();
    const old = target;
    const value = draft();
    if (old !== null && value !== saved) {
      void saveMatchupNote(old.champion, old.opponent, value).catch((err: unknown) => {
        setFailed(true);
        setStatus(`Note ${old.champion} vs ${old.opponent} non enregistrée : ${errorMessage(err)}`);
      });
    }
  };

  const save = (): void => {
    autosave.cancel();
    const current = target;
    const value = draft();
    if (current === null || loading() || value === saved) {
      return;
    }
    void saveMatchupNote(current.champion, current.opponent, value).then(
      (note) => {
        if (target === current) {
          saved = note;
          setFailed(false);
          setStatus(t("Enregistrée"));
        }
      },
      (err: unknown) => {
        if (target === current) {
          setFailed(true);
          setStatus(errorMessage(err));
        }
      },
    );
  };

  const autosave = createDebouncer(AUTOSAVE_DELAY_MS, save);

  createEffect(on(() => `${pair().champion}\u0000${pair().opponent}`, () => {
    flush();
    const next = pair();
    target = next;
    saved = "";
    setDraft("");
    setStatus(null);
    setFailed(false);
    setLoading(true);
    void fetchMatchupNote(next.champion, next.opponent).then(
      (note) => {
        if (target === next) {
          saved = note;
          setDraft(note);
          setLoading(false);
        }
      },
      (err: unknown) => {
        if (target === next) {
          setFailed(true);
          setStatus(errorMessage(err));
        }
      },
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

export function MatchupNoteEditor(
  props: NotePair & {
    readonly onClose?: () => void;
    readonly onDraft?: (draft: string) => void;
    readonly withSave?: boolean;
    readonly rows?: number;
    readonly extra?: () => JSX.Element;
  },
): JSX.Element {
  const note = createNoteState(() => ({ champion: props.champion, opponent: props.opponent }));
  createEffect(() => {
    if (!note.loading()) {
      props.onDraft?.(note.draft());
    }
  });
  const label = (): string => `Note ${props.champion} vs ${props.opponent}`;

  return (
    <div class="space-y-2 px-4 pt-3.5">
      <header class="flex items-center gap-3">
        <h2 class="scio-label">{t("Note sur")} {props.opponent}</h2>
        <span class="ml-auto text-xs tabular-nums text-muted">{note.draft().length}/{MAX_NOTE_LENGTH}</span>
        <Show when={props.onClose}>
          {(close) => (
            <button type="button" class="btn btn-ghost btn-xs" onClick={() => { close()(); }}>
              {t("Fermer")}
            </button>
          )}
        </Show>
      </header>
      <textarea
        class="textarea textarea-bordered w-full text-sm"
        rows={props.rows ?? 3}
        maxLength={MAX_NOTE_LENGTH}
        aria-label={label()}
        placeholder="Ex. All-in niveau 3, garde ton flash pour son E."
        disabled={note.loading()}
        value={note.draft()}
        onInput={(event) => { note.edit(event.currentTarget.value); }}
        onBlur={() => { note.save(); }}
        onKeyDown={(event) => {
          if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
            event.preventDefault();
            note.save();
          }
        }}
      />
      <div class="flex items-center gap-3">
        {props.extra?.()}
        <Show
          when={note.status()}
          fallback={
            <Show when={props.withSave !== true}>
              <p class="text-xs text-muted">{t("Enregistrée en quittant le champ")}</p>
            </Show>
          }
        >
          {(text) => (
            <p class="text-xs" classList={{ "text-error": note.failed(), "text-success": !note.failed() }} role="status">
              {text()}
            </p>
          )}
        </Show>
        <Show when={props.withSave === true}>
          <button
            type="button"
            class="ml-auto inline-flex h-8 items-center rounded-full bg-signal px-4 text-[13px] font-bold text-signal-ink transition-[filter] hover:brightness-110 disabled:opacity-50"
            disabled={note.loading()}
            onClick={() => { note.save(); }}
          >
            {t("Enregistrer la note")}
          </button>
        </Show>
      </div>
    </div>
  );
}

export function MatchupNoteBanner(props: NotePair): JSX.Element {
  const [note] = createResource(
    () => ({ champion: props.champion, opponent: props.opponent }),
    (pair) => fetchMatchupNote(pair.champion, pair.opponent).catch(() => ""),
  );

  return (
    <Show when={note()}>
      {(text) => (
        <p class="scio-surface rounded-box px-3 py-2 text-sm">
          <span class="scio-label mr-2">Ta note</span>
          {text()}
        </p>
      )}
    </Show>
  );
}

export function OpeningMatchupNote(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly class?: string;
}): JSX.Element {
  const early = createMemo(() => props.game.gameTimeSec < OPENING_WINDOW_SEC);
  const lane = createMemo(() => props.decision?.gold.laneDiff ?? null);
  const champion = createMemo(() => lane()?.localChampion ?? "");
  const opponent = createMemo(() => lane()?.opponentChampion ?? "");

  return (
    <Show when={early() && opponent().length > 0}>
      <div class={props.class}>
        <MatchupNoteBanner champion={champion()} opponent={opponent()} />
      </div>
    </Show>
  );
}
