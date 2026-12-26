// Countdown beep and shutter click, made on the spot (no audio files).

let ctx: AudioContext | null = null;

function audio(): AudioContext | null {
  try {
    ctx ??= new AudioContext();
    if (ctx.state === 'suspended') void ctx.resume();
    return ctx;
  } catch {
    return null;
  }
}

/** One countdown tick; the last one is higher. */
export function beep(last = false): void {
  const a = audio();
  if (!a) return;
  const osc = a.createOscillator();
  const gain = a.createGain();
  osc.frequency.value = last ? 1175 : 784;
  gain.gain.setValueAtTime(0.16, a.currentTime);
  gain.gain.exponentialRampToValueAtTime(0.001, a.currentTime + 0.16);
  osc.connect(gain).connect(a.destination);
  osc.start();
  osc.stop(a.currentTime + 0.17);
}

/** Camera click: two short bursts of filtered noise (mirror up, mirror down). */
export function shutterSound(): void {
  const a = audio();
  if (!a) return;
  const burst = (at: number, freq: number, vol: number) => {
    const len = Math.floor(a.sampleRate * 0.05);
    const buf = a.createBuffer(1, len, a.sampleRate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < len; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / len) ** 4;
    const src = a.createBufferSource();
    src.buffer = buf;
    const filter = a.createBiquadFilter();
    filter.type = 'bandpass';
    filter.frequency.value = freq;
    filter.Q.value = 0.8;
    const gain = a.createGain();
    gain.gain.value = vol;
    src.connect(filter).connect(gain).connect(a.destination);
    src.start(a.currentTime + at);
  };
  burst(0, 2600, 0.7);
  burst(0.085, 1700, 0.5);
}
