import type { TelemetryFrame } from '@spielcade/wasm-abi';

/**
 * Spielcade Engine v2.0 — Procedural WebAudio v2 Motorsport Soundscape
 *
 * Synthesizes a 3-oscillator V10/cyber-turbine engine harmonic stack tied to 6-speed
 * Rapier3D RPM, authentic turbo blow-off valve (BOV) & exhaust crackle on shifts/boost-lift,
 * slip-angle-driven wet-asphalt tire screech, standing puddle hydroplane splash, and
 * tactile low-frequency suspension rumble over raised apex curbs — 0 KB audio download!
 */
export class SpielcadeSynthAudio {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private engineOsc1: OscillatorNode | null = null;
  private engineOsc2: OscillatorNode | null = null;
  private engineSubOsc: OscillatorNode | null = null;
  private engineFilter: BiquadFilterNode | null = null;
  private engineGain: GainNode | null = null;
  private driftFilter: BiquadFilterNode | null = null;
  private driftGain: GainNode | null = null;
  private curbOsc: OscillatorNode | null = null;
  private curbGain: GainNode | null = null;
  private nitroOsc: OscillatorNode | null = null;
  private nitroGain: GainNode | null = null;
  private noiseBuf: AudioBuffer | null = null;
  private muted = false;
  private started = false;
  private lastCheckpoints = 0;
  private lastGear = 1;
  private wasBoosting = false;
  private lastState: string | null = null;

  public start() {
    if (this.started || typeof window === 'undefined') return;
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;

    try {
      const ctx = new AudioCtx();
      this.ctx = ctx;

      const master = ctx.createGain();
      master.gain.value = this.muted ? 0.0 : 0.24;
      master.connect(ctx.destination);
      this.masterGain = master;

      // 1. 3-Oscillator V10 / Cyber-Turbine Engine Stack (Fundamental + 2nd Harmonic + Sub-Octave)
      const filter = ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.value = 340;
      filter.Q.value = 2.8;

      const engGain = ctx.createGain();
      engGain.gain.value = 0.08;

      const osc1 = ctx.createOscillator();
      osc1.type = 'sawtooth';
      osc1.frequency.value = 62;

      const osc2 = ctx.createOscillator();
      osc2.type = 'triangle';
      osc2.frequency.value = 124.8;

      const subOsc = ctx.createOscillator();
      subOsc.type = 'sine';
      subOsc.frequency.value = 31;
      const subGain = ctx.createGain();
      subGain.gain.value = 0.55;

      osc1.connect(filter);
      osc2.connect(filter);
      subOsc.connect(subGain);
      subGain.connect(filter);
      filter.connect(engGain);
      engGain.connect(master);
      osc1.start();
      osc2.start();
      subOsc.start();

      this.engineOsc1 = osc1;
      this.engineOsc2 = osc2;
      this.engineSubOsc = subOsc;
      this.engineFilter = filter;
      this.engineGain = engGain;

      // 2. Shared Pink-Filtered Noise Buffer for Tire Screech, Puddle Splash & Turbo BOV
      const bufSize = ctx.sampleRate * 2;
      const noiseBuf = ctx.createBuffer(1, bufSize, ctx.sampleRate);
      const data = noiseBuf.getChannelData(0);
      let b0 = 0;
      for (let i = 0; i < bufSize; i++) {
        const white = Math.random() * 2 - 1;
        b0 = 0.92 * b0 + white * 0.08;
        data[i] = b0 * 3.8;
      }
      this.noiseBuf = noiseBuf;

      const noiseSrc = ctx.createBufferSource();
      noiseSrc.buffer = noiseBuf;
      noiseSrc.loop = true;

      const dFilter = ctx.createBiquadFilter();
      dFilter.type = 'bandpass';
      dFilter.frequency.value = 1150;
      dFilter.Q.value = 2.2;

      const dGain = ctx.createGain();
      dGain.gain.value = 0.0;

      noiseSrc.connect(dFilter);
      dFilter.connect(dGain);
      dGain.connect(master);
      noiseSrc.start();

      this.driftFilter = dFilter;
      this.driftGain = dGain;

      // 3. Dedicated Tactile Apex Curb Suspension Thump Oscillator
      const cOsc = ctx.createOscillator();
      cOsc.type = 'triangle';
      cOsc.frequency.value = 72;
      const cGain = ctx.createGain();
      cGain.gain.value = 0.0;
      cOsc.connect(cGain);
      cGain.connect(master);
      cOsc.start();
      this.curbOsc = cOsc;
      this.curbGain = cGain;

      // 4. Nitro Overdrive Plasma Turbine Shimmer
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
      this.masterGain.gain.setTargetAtTime(muted ? 0.0 : 0.24, this.ctx.currentTime, 0.04);
    }
  }

  public setPaused(paused: boolean) {
    if (!this.ctx || !this.masterGain) return;
    const target = this.muted || paused ? 0.0 : 0.24;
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

    // 1. 6-Speed RPM-Driven Harmonic Engine Stack
    if (this.engineOsc1 && this.engineOsc2 && this.engineSubOsc && this.engineFilter && this.engineGain) {
      const hasRpm = typeof frame.rpm === 'number' && frame.rpm > 0;
      const rpmNorm = hasRpm
        ? Math.max(0, Math.min(1, ((frame.rpm ?? 1200) - 1100) / 7550))
        : ratio;
      const baseHz = 50 + rpmNorm * 255 + (frame.isBoosting ? 38 : 0);
      this.engineOsc1.frequency.setTargetAtTime(baseHz, now, 0.05);
      this.engineOsc2.frequency.setTargetAtTime(baseHz * 1.995, now, 0.05);
      this.engineSubOsc.frequency.setTargetAtTime(baseHz * 0.5, now, 0.05);
      this.engineFilter.frequency.setTargetAtTime(
        280 + rpmNorm * 2850 + (frame.isBoosting ? 1050 : 0),
        now,
        0.055
      );
      this.engineGain.gain.setTargetAtTime(isPlaying ? 0.075 + rpmNorm * 0.15 : 0.0, now, 0.055);
    }

    // 2. Authentic Turbo Blow-Off Valve (BOV) & Exhaust Shift Pop on Upshifts / Boost Release
    const boosting = isPlaying && Boolean(frame.isBoosting);
    if (typeof frame.gear === 'number' && isPlaying) {
      if (frame.gear > this.lastGear && this.lastGear >= 1 && speed > 55) {
        this.triggerTurboBlowOff(0.14);
      } else if (frame.gear < this.lastGear && speed > 90) {
        // Subtle downshift exhaust rev-match bark
        this.playChime(142 + frame.gear * 22, 0.06);
      }
      this.lastGear = frame.gear;
    }
    if (this.wasBoosting && !boosting && isPlaying && speed > 110) {
      this.triggerTurboBlowOff(0.19);
    }
    this.wasBoosting = boosting;

    // 3. Surface-Aware Slip Tire Screech & Standing Puddle Hydroplane Splash
    if (this.driftGain && this.driftFilter) {
      const slipDeg = Math.min(55, frame.driftAngleDeg ?? 0);
      const driftActive = isPlaying && (Boolean(frame.isDrifting) || slipDeg >= 14) && speed > 55;
      const puddleActive = isPlaying && Boolean(frame.onPuddle) && speed > 60;
      const mult = Math.max(1, Math.min(4, frame.driftMultiplier ?? 1));
      const slipScale = Math.max(0.35, Math.min(1.0, slipDeg / 34));

      const gainTarget = driftActive
        ? (0.11 + (mult - 1) * 0.045) * slipScale
        : puddleActive
          ? 0.13 * Math.min(1, speed / 180)
          : 0.0;
      const freqTarget = driftActive
        ? 1050 + slipDeg * 24 + mult * 180
        : puddleActive
          ? 2100 + ratio * 700
          : 1100;
      const qTarget = driftActive ? 3.2 : puddleActive ? 0.9 : 1.8;

      this.driftGain.gain.setTargetAtTime(gainTarget, now, 0.055);
      this.driftFilter.frequency.setTargetAtTime(freqTarget, now, 0.065);
      this.driftFilter.Q.setTargetAtTime(qTarget, now, 0.065);
    }

    // 4. Tactile Apex Rumble Curb Suspension Thump
    if (this.curbOsc && this.curbGain) {
      const curbActive = isPlaying && Boolean(frame.onCurb) && speed > 35;
      const curbFreq = 58 + (speed / 300) * 68;
      this.curbOsc.frequency.setTargetAtTime(curbFreq, now, 0.04);
      this.curbGain.gain.setTargetAtTime(curbActive ? 0.16 : 0.0, now, 0.035);
    }

    // 5. Nitro Overdrive Plasma Shimmer
    if (this.nitroGain && this.nitroOsc) {
      this.nitroOsc.frequency.setTargetAtTime(boosting ? 340 + ratio * 180 : 210, now, 0.075);
      this.nitroGain.gain.setTargetAtTime(boosting ? 0.11 : 0.0, now, 0.055);
    }

    // 6. Checkpoint Progression Chimes & Victory Fanfare
    const cp = frame.checkpoints ?? 0;
    if (cp > this.lastCheckpoints && isPlaying) {
      this.playChime(523.25 * Math.pow(1.06, cp % 8), 0.16);
    }
    this.lastCheckpoints = cp;

    if (frame.state === 'finished' && this.lastState !== 'finished') {
      this.playChime(523.25, 0.18, 0.0);
      this.playChime(659.25, 0.18, 0.1);
      this.playChime(783.99, 0.22, 0.2);
      this.playChime(1046.5, 0.38, 0.3);
    }
    this.lastState = frame.state;
  }

  /** Synthesizes a pressurized turbo blow-off valve hiss + crisp exhaust shift snap. */
  private triggerTurboBlowOff(volume: number) {
    if (!this.ctx || !this.masterGain || !this.noiseBuf || this.muted) return;
    const t = this.ctx.currentTime;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuf;

    const hp = this.ctx.createBiquadFilter();
    hp.type = 'bandpass';
    hp.frequency.setValueAtTime(3400, t);
    hp.frequency.exponentialRampToValueAtTime(1150, t + 0.18);
    hp.Q.value = 3.6;

    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(volume, t + 0.014);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.20);

    src.connect(hp);
    hp.connect(g);
    g.connect(this.masterGain);
    src.start(t);
    src.stop(t + 0.22);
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
    this.engineSubOsc = null;
    this.engineFilter = null;
    this.engineGain = null;
    this.driftFilter = null;
    this.driftGain = null;
    this.curbOsc = null;
    this.curbGain = null;
    this.nitroOsc = null;
    this.nitroGain = null;
    this.noiseBuf = null;
  }
}
