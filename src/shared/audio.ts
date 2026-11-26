export type AlertUrgency = "t60" | "t30" | "t10";

interface ToneSpec {
  readonly freq: number;
  readonly duration: number;
}

const TONES: Readonly<Record<AlertUrgency, ToneSpec>> = {
  t10: { freq: 880, duration: 0.14 },
  t30: { freq: 660, duration: 0.11 },
  t60: { freq: 520, duration: 0.09 },
};

let sharedAudioContext: AudioContext | null = null;

function getAudioContext(): AudioContext | null {
  if (typeof AudioContext === "undefined") {
    return null;
  }
  sharedAudioContext ??= new AudioContext();
  if (sharedAudioContext.state === "suspended") {
    void sharedAudioContext.resume();
  }
  return sharedAudioContext;
}

export function playObjectiveReminderTone(urgency: AlertUrgency): void {
  const ctx = getAudioContext();
  if (ctx === null) {
    return;
  }
  try {
    const { freq, duration } = TONES[urgency];
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const now = ctx.currentTime;

    osc.type = "sine";
    osc.frequency.setValueAtTime(freq, now);
    gain.gain.setValueAtTime(0.001, now);
    gain.gain.exponentialRampToValueAtTime(0.08, now + 0.015);
    gain.gain.exponentialRampToValueAtTime(0.001, now + duration);

    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + duration + 0.02);
  } catch {
    sharedAudioContext = null;
  }
}
