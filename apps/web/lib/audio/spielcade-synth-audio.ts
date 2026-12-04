import type { TelemetryFrame } from '@spielcade/wasm-abi';

/**
 * Spielcade 2.0 — Zero-Download Procedural WebAudio Soundscape
 *
 * Synthesizes an authentic cyber-turbine engine drone, monsoon wet-asphalt
 * tire drift hiss, nitro overdrive shimmer, and harmonic checkpoint chimes
 * directly from live 10 Hz WASM telemetry — 0 KB audio asset overhead!
 */
export class SpielcadeSynthAudio {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private engineOsc1: OscillatorNode | null = null;
  private engineOsc2: OscillatorNode | null = null;
  private engineFilter: BiquadFilterNode | null = null;
  private engineGain: GainNode | null = null;
  private driftFilter: BiquadFilterNode | null = null;
  private driftGain: GainNode | null = null;
  private nitroOsc: OscillatorNode | null = null;
  private nitroGain: GainNode | null = null;
  private muted = false;
  private started = false;
  private lastCheckpoints = 0;
  private lastGear = 1;
  private lastState: string | null = null;

  public start() {
    if (this.started || typeof window === 'undefined') return;
    const AudioCtx =
      window.AudioContext || (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;

    try {
      const ctx = new AudioCtx();
      this.ctx = ctx;

      const master = ctx.createGain();
      master.gain.value = this.muted ? 0.0 : 0.22;
      master.connect(ctx.destination);
      this.masterGain = master;

      // 1. Twin detuned Cyber-Turbine Engine Drone
      const filter = ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.value = 340;
      filter.Q.value = 2.6;

      const engGain = ctx.createGain();
      engGain.gain.value = 0.08;

      const osc1 = ctx.createOscillator();
      osc1.type = 'sawtooth';
      osc1.frequency.value = 62;

      const osc2 = ctx.createOscillator();
      osc2.type = 'triangle';
      osc2.frequency.value = 124.8;

      osc1.connect(filter);
      osc2.connect(filter);
      filter.connect(engGain);
      engGain.connect(master);
      osc1.start();
      osc2.start();

      this.engineOsc1 = osc1;
      this.engineOsc2 = osc2;
      this.engineFilter = filter;
      this.engineGain = engGain;

      // 2. Wet-Asphalt Tire Drift & Rain Spray Noise Bus
      const bufSize = ctx.sampleRate * 2;
      const noiseBuf = ctx.createBuffer(1, bufSize, ctx.sampleRate);
      const data = noiseBuf.getChannelData(0);
      let b0 = 0;
      for (let i = 0; i < bufSize; i++) {
        const white = Math.random() * 2 - 1;
        b0 = 0.94 * b0 + white * 0.06;
        data[i] = b0 * 3.5;
      }
      const noiseSrc = ctx.createBufferSource();
      noiseSrc.buffer = noiseBuf;
      noiseSrc.loop = true;

      const dFilter = ctx.createBiquadFilter();
      dFilter.type = 'bandpass';
      dFilter.frequency.value = 1150;
      dFilter.Q.value = 1.9;

      const dGain = ctx.createGain();
      dGain.gain.value = 0.0;

      noiseSrc.connect(dFilter);
      dFilter.connect(dGain);
      dGain.connect(master);
      noiseSrc.start();

      this.driftFilter = dFilter;
      this.driftGain = dGain;

      // 3. Nitro Overdrive Sub-Harmonic Shimmer
      const nOsc = ctx.createOscillator();
      nOsc.type = 'sine';
      nOsc.frequency.value = 220;
      const nGain = ctx.createGain();
      nGain.gain.value = 0.0;
      nOsc.connect(nGain);
      nGain.connect(master);
      nOsc.start();

      this.nitroOsc = nOsc;
      this.nitroGain = nGain;
      this.started = true;
    } catch {
      // Gracefully no-op if browser blocks WebAudio
    }
  }

  public setMuted(muted: boolean) {
    this.muted = muted;
    if (this.ctx && this.masterGain) {
      this.masterGain.gain.setTargetAtTime(muted ? 0.0 : 0.22, this.ctx.currentTime, 0.04);
    }
  }

  public setPaused(paused: boolean) {
    if (!this.ctx || !this.masterGain) return;
    const target = this.muted || paused ? 0.0 : 0.22;
    this.masterGain.gain.setTargetAtTime(target, this.ctx.currentTime, 0.05);
  }

  public update(frame: TelemetryFrame) {
    if (!this.started || !this.ctx) return;
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume().catch(() => {});
    }

    const now = this.ctx.currentTime;
    const speed = Math.max(0, Math.min(360, frame.speedKmh ?? 0));
    const ratio = speed / 340;
    const isPlaying = frame.state === 'playing';

    // Sweep 6-speed turbine engine harmonics directly from live Rapier3D RPM (falls back to speed)
    if (this.engineOsc1 && this.engineOsc2 && this.engineFilter && this.engineGain) {
      const hasRpm = typeof frame.rpm === 'number' && frame.rpm > 0;
      const rpmNorm = hasRpm
        ? Math.max(0, Math.min(1, ((frame.rpm ?? 1200) - 1100) / 7550))
        : ratio;
      const baseHz = 52 + rpmNorm * 245 + (frame.isBoosting ? 36 : 0);
      this.engineOsc1.frequency.setTargetAtTime(baseHz, now, 0.055);
      this.engineOsc2.frequency.setTargetAtTime(baseHz * 1.995, now, 0.055);
      this.engineFilter.frequency.setTargetAtTime(
        300 + rpmNorm * 2650 + (frame.isBoosting ? 950 : 0),
        now,
        0.06
      );
      this.engineGain.gain.setTargetAtTime(isPlaying ? 0.075 + rpmNorm * 0.145 : 0.0, now, 0.06);
    }

    // Subtle turbo blow-off / exhaust crackle on upshifts
    if (typeof frame.gear === 'number' && isPlaying) {
      if (frame.gear > this.lastGear && this.lastGear >= 1 && speed > 50) {
        this.playChime(185 + frame.gear * 28, 0.07);
      }
      this.lastGear = frame.gear;
    }

    // Wet-asphalt tire screech, standing puddle hydroplane spray & curb rumble
    if (this.driftGain && this.driftFilter) {
      const driftActive = isPlaying && Boolean(frame.isDrifting) && speed > 65;
      const puddleActive = isPlaying && Boolean(frame.onPuddle) && speed > 70;
      const curbActive = isPlaying && Boolean(frame.onCurb) && speed > 45;
      const mult = Math.max(1, Math.min(4, frame.driftMultiplier ?? 1));
      const gainTarget = driftActive
        ? 0.13 + (mult - 1) * 0.05
        : puddleActive
          ? 0.095
          : curbActive
            ? 0.075
            : 0.0;
      const freqTarget = driftActive
        ? 1020 + mult * 280
        : puddleActive
          ? 1750
          : curbActive
            ? 240
            : 1100;
      this.driftGain.gain.setTargetAtTime(gainTarget, now, 0.06);
      this.driftFilter.frequency.setTargetAtTime(freqTarget, now, 0.07);
    }

    // Nitro overdrive plasma shimmer
    if (this.nitroGain && this.nitroOsc) {
      const boosting = isPlaying && Boolean(frame.isBoosting);
      this.nitroOsc.frequency.setTargetAtTime(boosting ? 330 + ratio * 160 : 210, now, 0.08);
      this.nitroGain.gain.setTargetAtTime(boosting ? 0.11 : 0.0, now, 0.06);
    }

    // Checkpoint chime on monotonic progression
    const cp = frame.checkpoints ?? 0;
    if (cp > this.lastCheckpoints && isPlaying) {
      this.playChime(523.25 * Math.pow(1.06, cp % 8), 0.16);
    }
    if (cp < this.lastCheckpoints) {
      this.lastCheckpoints = cp;
    } else {
      this.lastCheckpoints = cp;
    }

    // Finish line harmonic fanfare
    if (frame.state === 'finished' && this.lastState !== 'finished') {
      this.playChime(523.25, 0.18, 0.0);
      this.playChime(659.25, 0.18, 0.10);
      this.playChime(783.99, 0.22, 0.20);
      this.playChime(1046.5, 0.38, 0.30);
    }
    this.lastState = frame.state;
  }

  private playChime(freq: number, duration: number, delay = 0) {
    if (!this.ctx || !this.masterGain || this.muted) return;
    const t = this.ctx.currentTime + delay;
    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    osc.type = 'triangle';
    osc.frequency.setValueAtTime(freq, t);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(0.24, t + 0.015);
    g.gain.exponentialRampToValueAtTime(0.0001, t + duration);
    osc.connect(g);
    g.connect(this.masterGain);
    osc.start(t);
    osc.stop(t + duration + 0.02);
  }

  public destroy() {
    this.started = false;
    if (this.ctx) {
      void this.ctx.close().catch(() => {});
      this.ctx = null;
    }
    this.masterGain = null;
    this.engineOsc1 = null;
    this.engineOsc2 = null;
    this.engineFilter = null;
    this.engineGain = null;
    this.driftFilter = null;
    this.driftGain = null;
    this.nitroOsc = null;
    this.nitroGain = null;
  }
}
