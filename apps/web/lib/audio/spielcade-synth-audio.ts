import type { TelemetryFrame } from '@spielcade/wasm-abi';

/**
 * Spielcade Engine v2.5 — Cinematic Travel-Vibe Grand-Tour WebAudio Engine (v3.0)
 *
 * Replaces harsh robotic sawtooth synths with a warm, organic studio-mastered scenic driving soundscape:
 *   1. Warm Cinematic Road-Trip Music Bed (Felt Rhodes Electric Piano Maj9/Add9 chords + lush stereo
 *      ambient delay/reverb + warm analog sub-bass + soft brushed acoustic travel groove at 92 BPM)
 *   2. Natural Stereo Open-Road Wind Rush & Deep Velvety Tire-on-Asphalt Rolling Hum (4-stage pink noise)
 *   3. Warm Tube-Saturated Grand-Tourer Exhaust Note (deep low-passed fundamental + subtle acoustic harmonics,
 *      zero harsh buzzsaw oscillation!)
 *   4. Organic Surface Foley (soft filtered rubber drift whisper, misty puddle spray, muffled suspension curb thud,
 *      and warm Rhodes harmonic checkpoint swells) — 0 KB audio download!
 */

const CHORD_PROGRESSION: ReadonlyArray<{
  rootHz: number;
  notesHz: readonly number[];
}> = [
  // Cmaj9 -> warm sunlit coastal departure
  { rootHz: 65.41, notesHz: [261.63, 329.63, 392.0, 493.88, 587.33] },
  // Am9 -> scenic valley reflection
  { rootHz: 55.0, notesHz: [220.0, 261.63, 329.63, 392.0, 493.88] },
  // Fmaj7#11 -> wide open mountain horizon
  { rootHz: 87.31, notesHz: [174.61, 261.63, 329.63, 392.0, 493.88] },
  // G6/9 -> golden-hour cruising lift
  { rootHz: 98.0, notesHz: [196.0, 246.94, 293.66, 329.63, 440.0] },
];

function createWarmTubeCurve(amount = 1.6): Float32Array<ArrayBuffer> {
  const n = 256;
  const curve = new Float32Array(new ArrayBuffer(n * 4));
  for (let i = 0; i < n; i++) {
    const x = (i * 2) / (n - 1) - 1;
    curve[i] = Math.tanh(x * amount) / Math.tanh(amount);
  }
  return curve;
}

export class SpielcadeSynthAudio {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;

  // Warm Cinematic Travel-Vibe Music Bus
  private musicBus: GainNode | null = null;
  private reverbSend: GainNode | null = null;
  private musicTimer: ReturnType<typeof setInterval> | null = null;
  private barStep = 0;
  private currentSpeedKmh = 0;
  private isCurrentlyPlaying = false;

  // Deep Warm Luxury Grand-Tourer Exhaust Stack (tube-warmed, heavily low-passed — zero buzzsaw!)
  private engSubOsc: OscillatorNode | null = null;
  private engFundOsc: OscillatorNode | null = null;
  private engWarmOsc: OscillatorNode | null = null;
  private engFilter: BiquadFilterNode | null = null;
  private engGain: GainNode | null = null;

  // Natural Stereo Open-Road Wind Rush & Velvety Tire Rolling Hum
  private windFilter: BiquadFilterNode | null = null;
  private windGain: GainNode | null = null;
  private roadRollFilter: BiquadFilterNode | null = null;
  private roadRollGain: GainNode | null = null;

  // Organic Drift Tire Whisper, Rain Spray & Muffled Curb Suspension Thud
  private driftFilter: BiquadFilterNode | null = null;
  private driftGain: GainNode | null = null;
  private curbFilter: BiquadFilterNode | null = null;
  private curbGain: GainNode | null = null;
  private boostAirFilter: BiquadFilterNode | null = null;
  private boostAirGain: GainNode | null = null;

  private pinkNoiseBuf: AudioBuffer | null = null;
  private muted = false;
  private started = false;
  private lastCheckpoints = 0;
  private lastInteractionCount = 0;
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

      // Master bus with gentle dynamics compressor for smooth studio travel polish
      const compressor = ctx.createDynamicsCompressor();
      compressor.threshold.value = -16;
      compressor.knee.value = 18;
      compressor.ratio.value = 3.2;
      compressor.attack.value = 0.015;
      compressor.release.value = 0.18;

      const master = ctx.createGain();
      master.gain.value = this.muted ? 0.0 : 0.34;
      master.connect(compressor);
      compressor.connect(ctx.destination);
      this.masterGain = master;

      // ------------------------------------------------------------------
      // 1. Studio 4-Stage Paul Kellet Pink Noise Buffer (Velvet Wind / Tire / Water / Percussion)
      // ------------------------------------------------------------------
      const bufSize = ctx.sampleRate * 3;
      const pinkBuf = ctx.createBuffer(2, bufSize, ctx.sampleRate);
      for (let ch = 0; ch < 2; ch++) {
        const data = pinkBuf.getChannelData(ch);
        let b0 = 0,
          b1 = 0,
          b2 = 0,
          b3 = 0,
          b4 = 0,
          b5 = 0;
        for (let i = 0; i < bufSize; i++) {
          const w = Math.random() * 2 - 1;
          b0 = 0.99886 * b0 + w * 0.0555179;
          b1 = 0.99332 * b1 + w * 0.0750759;
          b2 = 0.96900 * b2 + w * 0.1538520;
          b3 = 0.86650 * b3 + w * 0.3104856;
          b4 = 0.55000 * b4 + w * 0.5329522;
          b5 = -0.7616 * b5 - w * 0.0168980;
          data[i] = (b0 + b1 + b2 + b3 + b4 + b5 + w * 0.5362) * 0.11;
        }
      }
      this.pinkNoiseBuf = pinkBuf;

      // ------------------------------------------------------------------
      // 2. Cinematic Travel-Vibe Ambient Music Bus + Lush Stereo Ambient Delay/Reverb
      // ------------------------------------------------------------------
      const musicBus = ctx.createGain();
      musicBus.gain.value = 0.52;
      const tapeLp = ctx.createBiquadFilter();
      tapeLp.type = 'lowpass';
      tapeLp.frequency.value = 1850;
      tapeLp.Q.value = 0.6;
      musicBus.connect(tapeLp);
      tapeLp.connect(master);
      this.musicBus = musicBus;

      // Lush cross-fed stereo ambient echo simulating open coastal mountain acoustics
      const revSend = ctx.createGain();
      revSend.gain.value = 0.42;
      const delayL = ctx.createDelay(1.0);
      const delayR = ctx.createDelay(1.0);
      delayL.delayTime.value = 0.326; // Dotted-8th feel at 92 BPM
      delayR.delayTime.value = 0.489;
      const fbL = ctx.createGain();
      const fbR = ctx.createGain();
      fbL.gain.value = 0.38;
      fbR.gain.value = 0.34;
      const dampL = ctx.createBiquadFilter();
      const dampR = ctx.createBiquadFilter();
      dampL.type = 'lowpass';
      dampR.type = 'lowpass';
      dampL.frequency.value = 1350;
      dampR.frequency.value = 1250;

      revSend.connect(delayL);
      revSend.connect(delayR);
      delayL.connect(dampL);
      dampL.connect(fbL);
      fbL.connect(delayR);
      delayR.connect(dampR);
      dampR.connect(fbR);
      fbR.connect(delayL);
      dampL.connect(musicBus);
      dampR.connect(musicBus);
      this.reverbSend = revSend;

      // ------------------------------------------------------------------
      // 3. Refined Warm Grand-Tourer Exhaust Note (Soft Tube Saturation + Muffler Lowpass)
      // ------------------------------------------------------------------
      const engShaper = ctx.createWaveShaper();
      engShaper.curve = createWarmTubeCurve(1.45);
      engShaper.oversample = '2x';

      const engFilter = ctx.createBiquadFilter();
      engFilter.type = 'lowpass';
      engFilter.frequency.value = 210;
      engFilter.Q.value = 1.1; // Gentle warm acoustic resonance — ZERO piercing buzz!

      const engGain = ctx.createGain();
      engGain.gain.value = 0.0;

      const subOsc = ctx.createOscillator();
      subOsc.type = 'sine';
      subOsc.frequency.value = 34;
      const subMix = ctx.createGain();
      subMix.gain.value = 0.55;

      const fundOsc = ctx.createOscillator();
      fundOsc.type = 'sine';
      fundOsc.frequency.value = 68;
      const fundMix = ctx.createGain();
      fundMix.gain.value = 0.48;

      const warmOsc = ctx.createOscillator();
      warmOsc.type = 'triangle';
      warmOsc.frequency.value = 102; // Musical 5th harmonic warmth (V10/V8 purr)
      const warmMix = ctx.createGain();
      warmMix.gain.value = 0.22;

      subOsc.connect(subMix);
      fundOsc.connect(fundMix);
      warmOsc.connect(warmMix);
      subMix.connect(engShaper);
      fundMix.connect(engShaper);
      warmMix.connect(engShaper);
      engShaper.connect(engFilter);
      engFilter.connect(engGain);
      engGain.connect(master);

      subOsc.start();
      fundOsc.start();
      warmOsc.start();

      this.engSubOsc = subOsc;
      this.engFundOsc = fundOsc;
      this.engWarmOsc = warmOsc;
      this.engFilter = engFilter;
      this.engGain = engGain;

      // ------------------------------------------------------------------
      // 4. Natural Open-Road Wind Rush + Velvety Tire-on-Tarmac Rolling Hum
      // ------------------------------------------------------------------
      const makeNoiseLoop = () => {
        const s = ctx.createBufferSource();
        s.buffer = pinkBuf;
        s.loop = true;
        s.start();
        return s;
      };

      const windSrc = makeNoiseLoop();
      const windFilter = ctx.createBiquadFilter();
      windFilter.type = 'bandpass';
      windFilter.frequency.value = 320;
      windFilter.Q.value = 0.65;
      const windGain = ctx.createGain();
      windGain.gain.value = 0.0;
      windSrc.connect(windFilter);
      windFilter.connect(windGain);
      windGain.connect(master);
      this.windFilter = windFilter;
      this.windGain = windGain;

      const rollSrc = makeNoiseLoop();
      const rollFilter = ctx.createBiquadFilter();
      rollFilter.type = 'lowpass';
      rollFilter.frequency.value = 130;
      rollFilter.Q.value = 0.8;
      const rollGain = ctx.createGain();
      rollGain.gain.value = 0.0;
      rollSrc.connect(rollFilter);
      rollFilter.connect(rollGain);
      rollGain.connect(master);
      this.roadRollFilter = rollFilter;
      this.roadRollGain = rollGain;

      // ------------------------------------------------------------------
      // 5. Organic Drift Tire Whisper, Muffled Curb Suspension Thud & Turbo Air Whoosh
      // ------------------------------------------------------------------
      const driftSrc = makeNoiseLoop();
      const driftFilter = ctx.createBiquadFilter();
      driftFilter.type = 'bandpass';
      driftFilter.frequency.value = 840;
      driftFilter.Q.value = 1.4;
      const driftGain = ctx.createGain();
      driftGain.gain.value = 0.0;
      driftSrc.connect(driftFilter);
      driftFilter.connect(driftGain);
      driftGain.connect(master);
      this.driftFilter = driftFilter;
      this.driftGain = driftGain;

      // Muffled rubber suspension thud over FIA curbs (filtered noise — zero robotic oscillator!)
      const curbSrc = makeNoiseLoop();
      const curbFilter = ctx.createBiquadFilter();
      curbFilter.type = 'bandpass';
      curbFilter.frequency.value = 95;
      curbFilter.Q.value = 2.4;
      const curbGain = ctx.createGain();
      curbGain.gain.value = 0.0;
      curbSrc.connect(curbFilter);
      curbFilter.connect(curbGain);
      curbGain.connect(master);
      this.curbFilter = curbFilter;
      this.curbGain = curbGain;

      // Smooth aerodynamic turbo air swell on Nitro Overdrive (no laser sine whine!)
      const boostSrc = makeNoiseLoop();
      const boostFilter = ctx.createBiquadFilter();
      boostFilter.type = 'bandpass';
      boostFilter.frequency.value = 540;
      boostFilter.Q.value = 1.1;
      const boostGain = ctx.createGain();
      boostGain.gain.value = 0.0;
      boostSrc.connect(boostFilter);
      boostFilter.connect(boostGain);
      boostGain.connect(master);
      this.boostAirFilter = boostFilter;
      this.boostAirGain = boostGain;

      // ------------------------------------------------------------------
      // 6. Launch 92 BPM Scenic Grand-Tour Travel Music Sequencer (8th-note steps ~ 326ms)
      // ------------------------------------------------------------------
      this.barStep = 0;
      this.scheduleTravelStep();
      this.musicTimer = setInterval(() => this.scheduleTravelStep(), 326);

      this.started = true;
    } catch {
      // Gracefully no-op if browser blocks WebAudio
    }
  }

  /** Plays one musical 8th-note step of our chill coastal-highway travel soundtrack. */
  private scheduleTravelStep() {
    if (!this.ctx || !this.musicBus || !this.reverbSend || this.muted) return;
    if (this.ctx.state !== 'running') return;

    const now = this.ctx.currentTime + 0.03;
    const stepInBar = this.barStep % 8; // 8 eighth-notes per bar (4/4 @ 92 BPM)
    const chordIdx = Math.floor(this.barStep / 16) % CHORD_PROGRESSION.length; // 2 bars per lush chord
    const barInChord = Math.floor(this.barStep / 8) % 2;
    const chord = CHORD_PROGRESSION[chordIdx];
    const cruiseEnergy = this.isCurrentlyPlaying ? Math.min(1, this.currentSpeedKmh / 140) : 0.25;

    // 1. Warm Felt Rhodes Chord Pad on downbeat of each 2-bar harmonic phrase
    if (stepInBar === 0 && barInChord === 0) {
      chord.notesHz.forEach((freq, idx) => {
        // Gentle strummed Rhodes voicing with subtle human spread
        this.playRhodesNote(freq, now + idx * 0.032, 3.6, 0.058 + cruiseEnergy * 0.018);
      });
      // Deep warm acoustic bass root anchor
      this.playWarmBass(chord.rootHz, now, 3.2, 0.14 + cruiseEnergy * 0.04);
    }

    // 2. Gentle Sunset Guitar / Rhodes Travel Arpeggio shimmering through mountain valley
    if (stepInBar === 2 || stepInBar === 5 || (barInChord === 1 && stepInBar === 7)) {
      const note = chord.notesHz[(stepInBar + barInChord * 2) % chord.notesHz.length];
      const octaveUp = barInChord === 1 && stepInBar === 5 ? 2.0 : 1.0;
      this.playRhodesNote(note * octaveUp, now, 1.45, 0.038 + cruiseEnergy * 0.022);
    }

    // 3. Soft Brushed Lo-Fi Travel Percussion (kicks in smoothly while cruising the scenic highway!)
    if (this.isCurrentlyPlaying && this.currentSpeedKmh > 28) {
      const grooveVol = Math.min(1, (this.currentSpeedKmh - 28) / 85);
      // Warm muted heartbeat kick on beat 1 & syncopated "and" of 3
      if (stepInBar === 0 || stepInBar === 5) {
        this.playSoftKick(now, 0.14 * grooveVol);
      }
      // Silky brushed shaker / acoustic hi-hat pulse on off-beats
      if (stepInBar % 2 === 1) {
        this.playBrushedShaker(now, 0.028 * grooveVol);
      }
    }

    this.barStep = (this.barStep + 1) % 64;
  }

  private playRhodesNote(freq: number, startTime: number, duration: number, volume: number) {
    if (!this.ctx || !this.musicBus || !this.reverbSend) return;
    const osc = this.ctx.createOscillator();
    const tine = this.ctx.createOscillator();
    const tineGain = this.ctx.createGain();
    const env = this.ctx.createGain();

    osc.type = 'sine';
    osc.frequency.setValueAtTime(freq, startTime);

    // Subtle soft electric-piano bell tine on attack (fades in 180ms -> pure velvet warmth!)
    tine.type = 'sine';
    tine.frequency.setValueAtTime(freq * 2.0, startTime);
    tineGain.gain.setValueAtTime(volume * 0.22, startTime);
    tineGain.gain.exponentialRampToValueAtTime(0.0001, startTime + 0.22);

    env.gain.setValueAtTime(0.0001, startTime);
    env.gain.linearRampToValueAtTime(volume, startTime + 0.045);
    env.gain.exponentialRampToValueAtTime(0.0001, startTime + duration);

    osc.connect(env);
    tine.connect(tineGain);
    tineGain.connect(env);
    env.connect(this.musicBus);
    env.connect(this.reverbSend);

    osc.start(startTime);
    tine.start(startTime);
    osc.stop(startTime + duration + 0.05);
    tine.stop(startTime + 0.26);
  }

  private playWarmBass(freq: number, startTime: number, duration: number, volume: number) {
    if (!this.ctx || !this.musicBus) return;
    const osc = this.ctx.createOscillator();
    const lp = this.ctx.createBiquadFilter();
    const env = this.ctx.createGain();

    osc.type = 'triangle';
    osc.frequency.setValueAtTime(freq, startTime);
    lp.type = 'lowpass';
    lp.frequency.value = 195;

    env.gain.setValueAtTime(0.0001, startTime);
    env.gain.linearRampToValueAtTime(volume, startTime + 0.06);
    env.gain.exponentialRampToValueAtTime(0.0001, startTime + duration);

    osc.connect(lp);
    lp.connect(env);
    env.connect(this.musicBus);
    osc.start(startTime);
    osc.stop(startTime + duration + 0.05);
  }

  private playSoftKick(startTime: number, volume: number) {
    if (!this.ctx || !this.musicBus) return;
    const osc = this.ctx.createOscillator();
    const env = this.ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(102, startTime);
    osc.frequency.exponentialRampToValueAtTime(42, startTime + 0.11);

    env.gain.setValueAtTime(0.0001, startTime);
    env.gain.linearRampToValueAtTime(volume, startTime + 0.01);
    env.gain.exponentialRampToValueAtTime(0.0001, startTime + 0.19);

    osc.connect(env);
    env.connect(this.musicBus);
    osc.start(startTime);
    osc.stop(startTime + 0.22);
  }

  private playBrushedShaker(startTime: number, volume: number) {
    if (!this.ctx || !this.musicBus || !this.pinkNoiseBuf) return;
    const src = this.ctx.createBufferSource();
    src.buffer = this.pinkNoiseBuf;
    const hp = this.ctx.createBiquadFilter();
    hp.type = 'bandpass';
    hp.frequency.value = 4600;
    hp.Q.value = 1.4;
    const env = this.ctx.createGain();
    env.gain.setValueAtTime(0.0001, startTime);
    env.gain.linearRampToValueAtTime(volume, startTime + 0.012);
    env.gain.exponentialRampToValueAtTime(0.0001, startTime + 0.075);

    src.connect(hp);
    hp.connect(env);
    env.connect(this.musicBus);
    src.start(startTime, Math.random() * 1.5, 0.1);
  }

  public setMuted(muted: boolean) {
    this.muted = muted;
    if (this.ctx && this.masterGain) {
      this.masterGain.gain.setTargetAtTime(muted ? 0.0 : 0.34, this.ctx.currentTime, 0.05);
    }
  }

  public setPaused(paused: boolean) {
    if (!this.ctx || !this.masterGain) return;
    const target = this.muted || paused ? 0.0 : 0.34;
    this.masterGain.gain.setTargetAtTime(target, this.ctx.currentTime, 0.06);
  }

  public update(frame: TelemetryFrame) {
    if (!this.started || !this.ctx) return;
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume().catch(() => {});
    }

    const now = this.ctx.currentTime;
    const isOnFoot =
      frame.playerMode === 'ON FOOT' ||
      frame.playerMode === 'EXITING' ||
      frame.playerMode === 'RESTING';
    const engineActive = frame.engineRunning !== false && !isOnFoot;
    const speed = isOnFoot ? 0 : Math.max(0, Math.min(360, frame.speedKmh ?? 0));
    const speedNorm = speed / 300;
    const isPlaying = frame.state === 'playing';
    this.currentSpeedKmh = speed;
    this.isCurrentlyPlaying = isPlaying;

    // 1. Warm Deep Grand-Tourer Exhaust Purr (silences cleanly when Ignition `I` is cut or On Foot!)
    if (this.engSubOsc && this.engFundOsc && this.engWarmOsc && this.engFilter && this.engGain) {
      const hasRpm = typeof frame.rpm === 'number' && frame.rpm > 0;
      const rpmNorm = hasRpm
        ? Math.max(0, Math.min(1, ((frame.rpm ?? 1100) - 1050) / 7700))
        : speedNorm;
      // Rich deep low-octave V8/V10 cruising range (44 Hz idle -> 148 Hz redline)
      const baseHz = 44 + rpmNorm * 104 + (frame.isBoosting ? 14 : 0);
      this.engSubOsc.frequency.setTargetAtTime(baseHz * 0.5, now, 0.07);
      this.engFundOsc.frequency.setTargetAtTime(baseHz, now, 0.07);
      this.engWarmOsc.frequency.setTargetAtTime(baseHz * 1.5, now, 0.07);
      // Warm acoustic exhaust muffler cutoff stays silky below 760 Hz
      this.engFilter.frequency.setTargetAtTime(
        175 + rpmNorm * 540 + (frame.isBoosting ? 140 : 0),
        now,
        0.08
      );
      this.engGain.gain.setTargetAtTime(
        isPlaying && engineActive ? 0.042 + rpmNorm * 0.085 + (frame.isBoosting ? 0.025 : 0) : 0.0,
        now,
        0.08
      );
    }

    // Softly duck cabin radio music when engine ignition is cut or stepping outside the car!
    if (this.musicBus) {
      const targetMusicGain = !isPlaying ? 0.0 : !engineActive ? 0.14 : 0.52;
      this.musicBus.gain.setTargetAtTime(targetMusicGain, now, 0.18);
    }

    // 2. Natural Stereo Mountain Wind Rush & Deep Velvety Tire Rolling Hum
    if (this.windGain && this.windFilter && this.roadRollGain && this.roadRollFilter) {
      const airCurve = Math.pow(speedNorm, 1.35);
      this.windGain.gain.setTargetAtTime(isPlaying ? 0.018 + airCurve * 0.22 : 0.01, now, 0.12);
      this.windFilter.frequency.setTargetAtTime(240 + airCurve * 580, now, 0.12);

      const rollCurve = Math.pow(Math.min(1, speed / 220), 1.1);
      this.roadRollGain.gain.setTargetAtTime(isPlaying ? rollCurve * 0.26 : 0.0, now, 0.10);
      this.roadRollFilter.frequency.setTargetAtTime(95 + rollCurve * 165, now, 0.10);
    }

    // 3. Smooth Pneumatic Turbo Air Release on High-Speed Upshift / Boost Lift (zero beeps!)
    const boosting = isPlaying && Boolean(frame.isBoosting);
    if (typeof frame.gear === 'number' && isPlaying) {
      if (frame.gear > this.lastGear && this.lastGear >= 1 && speed > 75) {
        this.triggerSoftAirRelease(0.08);
      }
      this.lastGear = frame.gear;
    }
    if (this.wasBoosting && !boosting && isPlaying && speed > 110) {
      this.triggerSoftAirRelease(0.11);
    }
    this.wasBoosting = boosting;

    // 4. Organic Rubber Drift Whisper & Rain-Sheen Mist Spray
    if (this.driftGain && this.driftFilter) {
      const slipDeg = Math.min(55, frame.driftAngleDeg ?? 0);
      const driftActive = isPlaying && (Boolean(frame.isDrifting) || slipDeg >= 15) && speed > 55;
      const puddleActive = isPlaying && Boolean(frame.onPuddle) && speed > 55;
      const slipScale = Math.max(0.25, Math.min(1.0, slipDeg / 36));

      const gainTarget = driftActive
        ? 0.13 * slipScale
        : puddleActive
          ? 0.15 * Math.min(1, speed / 180)
          : 0.0;
      const freqTarget = driftActive
        ? 720 + slipDeg * 14
        : puddleActive
          ? 1650 + speedNorm * 650
          : 820;
      const qTarget = driftActive ? 1.5 : 0.7;

      this.driftGain.gain.setTargetAtTime(gainTarget, now, 0.08);
      this.driftFilter.frequency.setTargetAtTime(freqTarget, now, 0.09);
      this.driftFilter.Q.setTargetAtTime(qTarget, now, 0.09);
    }

    // 5. Muffled Rubber Suspension Thud Over FIA Apex Curbs
    if (this.curbGain && this.curbFilter) {
      const curbActive = isPlaying && Boolean(frame.onCurb) && speed > 35;
      this.curbFilter.frequency.setTargetAtTime(85 + speedNorm * 65, now, 0.05);
      this.curbGain.gain.setTargetAtTime(curbActive ? 0.24 : 0.0, now, 0.04);
    }

    // 6. Aerodynamic Overdrive Rush on Nitro
    if (this.boostAirGain && this.boostAirFilter) {
      this.boostAirFilter.frequency.setTargetAtTime(boosting ? 460 + speedNorm * 420 : 320, now, 0.10);
      this.boostAirGain.gain.setTargetAtTime(boosting ? 0.16 : 0.0, now, 0.09);
    }

    // 7. Warm Acoustic Rhodes Harmonic Swell on Sector Gates & Finish Arrival
    const cp = frame.checkpoints ?? 0;
    if (cp > this.lastCheckpoints && isPlaying) {
      const chord = CHORD_PROGRESSION[cp % CHORD_PROGRESSION.length];
      this.playRhodesNote(chord.notesHz[2] * 2.0, now, 1.1, 0.075);
      this.playRhodesNote(chord.notesHz[4] * 2.0, now + 0.06, 1.3, 0.06);
    }
    this.lastCheckpoints = cp;

    // 7b. Warm Rhodes Street-Life Interaction Chime (Pan/Tea Stall, Fuchka Cart, Bench Rest, Maidan Vista!)
    const ic = frame.interactionCount ?? 0;
    if (ic > this.lastInteractionCount && isPlaying) {
      this.playRhodesNote(523.25, now, 0.55, 0.085); // C5
      this.playRhodesNote(659.25, now + 0.08, 0.85, 0.08); // E5
      this.playRhodesNote(783.99, now + 0.16, 1.05, 0.07); // G5
    }
    this.lastInteractionCount = ic;

    if (frame.state === 'finished' && this.lastState !== 'finished') {
      const finale = [261.63, 329.63, 392.0, 493.88, 587.33, 783.99];
      finale.forEach((f, i) => this.playRhodesNote(f, now + i * 0.09, 2.8, 0.085));
    }
    this.lastState = frame.state;
  }

  /** Soft filtered pneumatic turbo air whoosh (natural & subtle, zero harsh hiss). */
  private triggerSoftAirRelease(volume: number) {
    if (!this.ctx || !this.masterGain || !this.pinkNoiseBuf || this.muted) return;
    const t = this.ctx.currentTime;
    const src = this.ctx.createBufferSource();
    src.buffer = this.pinkNoiseBuf;

    const bp = this.ctx.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.setValueAtTime(1650, t);
    bp.frequency.exponentialRampToValueAtTime(620, t + 0.24);
    bp.Q.value = 1.6;

    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(volume, t + 0.025);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.26);

    src.connect(bp);
    bp.connect(g);
    g.connect(this.masterGain);
    src.start(t, Math.random() * 1.2, 0.3);
  }

  public destroy() {
    this.started = false;
    if (this.musicTimer) {
      clearInterval(this.musicTimer);
      this.musicTimer = null;
    }
    if (this.ctx) {
      void this.ctx.close().catch(() => {});
      this.ctx = null;
    }
    this.masterGain = null;
    this.musicBus = null;
    this.reverbSend = null;
    this.engSubOsc = null;
    this.engFundOsc = null;
    this.engWarmOsc = null;
    this.engFilter = null;
    this.engGain = null;
    this.windFilter = null;
    this.windGain = null;
    this.roadRollFilter = null;
    this.roadRollGain = null;
    this.driftFilter = null;
    this.driftGain = null;
    this.curbFilter = null;
    this.curbGain = null;
    this.boostAirFilter = null;
    this.boostAirGain = null;
    this.pinkNoiseBuf = null;
  }
}
