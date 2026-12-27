// Short sounds made in the browser, with no files. Both switches are kept there.
let audio = null;
let tune = null;
const on = { sound: true, music: false };

function context() {
  const Kind = globalThis.AudioContext ?? globalThis.webkitAudioContext;
  if (!Kind) return null;
  audio ??= new Kind();
  if (audio.state === "suspended") audio.resume().catch(() => {});
  return audio;
}

function tone(from, to, start, length, kind = "square", loud = 0.05) {
  const at = audio.currentTime + start;
  const source = audio.createOscillator();
  const gain = audio.createGain();
  source.type = kind;
  source.frequency.setValueAtTime(from, at);
  source.frequency.exponentialRampToValueAtTime(to, at + length);
  gain.gain.setValueAtTime(loud, at);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  source.connect(gain).connect(audio.destination);
  source.start(at);
  source.stop(at + length);
}

const SOUNDS = {
  pick: () => [660, 990].forEach((f, i) => tone(f, f, i * 0.06, 0.09)),
  coin: () => [988, 1319].forEach((f, i) => tone(f, f, i * 0.07, 0.14)),
  drop: () => tone(300, 180, 0, 0.12),
  think: () => [220, 247, 220, 262].forEach((f, i) => tone(f, f, i * 0.12, 0.1, "triangle", 0.09)),
  no: () => { tone(180, 70, 0, 0.3, "sawtooth"); tone(120, 50, 0.05, 0.3); },
  true: () => [523, 523].forEach((f, i) => tone(f, f, i * 0.12, 0.1, "triangle", 0.09)),
  won: () => [523, 659, 784, 1047, 1319].forEach((f, i) => tone(f, f, i * 0.09, 0.2)),
  hurt: () => tone(400, 90, 0, 0.2, "sawtooth"),
  swing: () => tone(700, 1500, 0, 0.07, "triangle", 0.06),
  pop: () => tone(500, 1200, 0, 0.1),
  dash: () => tone(200, 600, 0, 0.12, "triangle", 0.07),
  push: () => tone(120, 80, 0, 0.16, "sawtooth", 0.035),
  splash: () => { tone(700, 120, 0, 0.22, "triangle", 0.1); tone(300, 90, 0.05, 0.25, "sine", 0.1); },
  gate: () => [147, 196, 247].forEach((f, i) => tone(f, f, i * 0.07, 0.12, "triangle", 0.09)),
  squeak: () => { tone(1500, 2300, 0, 0.07, "triangle", 0.07); tone(2100, 1300, 0.08, 0.09, "triangle", 0.07); },
  more: () => tone(988, 988, 0, 0.35, "triangle", 0.09),
  less: () => tone(740, 740, 0, 0.35, "triangle", 0.09),
  thud: () => tone(95, 45, 0, 0.11, "triangle", 0.12),
  shoot: () => tone(900, 300, 0, 0.14, "triangle", 0.05),
  door: () => [196, 262, 330].forEach((f, i) => tone(f, f, i * 0.1, 0.18, "triangle", 0.09)),
};
export function play(name) {
  if (on.sound && context()) SOUNDS[name]();
}

// A quiet loop of 32 steps: a bass, and a tune over it.
const BASS = [110, 0, 110, 0, 131, 0, 131, 0, 98, 0, 98, 0, 82, 0, 98, 0];
const LEAD = [440, 0, 523, 659, 0, 587, 523, 0, 392, 0, 494, 587, 0, 523, 494, 0, 440, 0, 523, 659, 0, 784, 659, 0, 587, 0, 494, 392, 0, 494, 440, 0];
export function music(wanted) {
  on.music = wanted;
  clearInterval(tune);
  tune = null;
  if (!wanted || !context()) return;
  let step = 0;
  tune = setInterval(() => {
    if (document.hidden) return;
    const bass = BASS[step % BASS.length];
    const lead = LEAD[step % LEAD.length];
    if (bass) tone(bass, bass, 0, 0.2, "triangle", 0.06);
    if (lead) tone(lead, lead, 0, 0.16, "square", 0.012);
    step += 1;
  }, 170);
}
export function sound(wanted) {
  on.sound = wanted;
}
