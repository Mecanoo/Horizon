export type NotificationSoundPreset = 'cristal' | 'gota' | 'pulso'

let sharedCtx: AudioContext | null = null

function getAudioContext(): AudioContext | null {
  try {
    if (!sharedCtx) {
      const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext
      if (!Ctx) return null
      sharedCtx = new Ctx()
    }
    if (sharedCtx.state === 'suspended') {
      void sharedCtx.resume()
    }
    return sharedCtx
  } catch {
    return null
  }
}

export function playNotificationSound(
  preset: NotificationSoundPreset = 'cristal',
  volumePercent = 55,
) {
  const ctx = getAudioContext()
  if (!ctx) return

  const vol = Math.max(0.02, Math.min(1, volumePercent / 100)) * 0.28
  const now = ctx.currentTime

  if (preset === 'cristal') {
    // Two-note optical glass chime (E6 -> B6) with soft shimmer harmonic
    const notes = [
      { freq: 1318.5, start: 0, dur: 0.28, gain: vol },
      { freq: 1975.5, start: 0.085, dur: 0.36, gain: vol * 0.85 },
    ]
    for (const n of notes) {
      const osc = ctx.createOscillator()
      const g = ctx.createGain()
      osc.type = 'sine'
      osc.frequency.setValueAtTime(n.freq, now + n.start)

      g.gain.setValueAtTime(0.0001, now + n.start)
      g.gain.linearRampToValueAtTime(n.gain, now + n.start + 0.012)
      g.gain.exponentialRampToValueAtTime(0.0001, now + n.start + n.dur)

      osc.connect(g)
      g.connect(ctx.destination)
      osc.start(now + n.start)
      osc.stop(now + n.start + n.dur + 0.02)
    }
    return
  }

  if (preset === 'gota') {
    // Liquid droplet upward glide (G5 -> C6)
    const osc = ctx.createOscillator()
    const g = ctx.createGain()
    osc.type = 'sine'
    osc.frequency.setValueAtTime(784, now)
    osc.frequency.exponentialRampToValueAtTime(1174.6, now + 0.09)

    g.gain.setValueAtTime(0.0001, now)
    g.gain.linearRampToValueAtTime(vol * 1.05, now + 0.01)
    g.gain.exponentialRampToValueAtTime(0.0001, now + 0.22)

    osc.connect(g)
    g.connect(ctx.destination)
    osc.start(now)
    osc.stop(now + 0.24)
    return
  }

  // 'pulso': minimal futuristic soft bell (A5 + soft octave overtone)
  const osc1 = ctx.createOscillator()
  const osc2 = ctx.createOscillator()
  const g = ctx.createGain()

  osc1.type = 'sine'
  osc2.type = 'triangle'
  osc1.frequency.setValueAtTime(880, now)
  osc2.frequency.setValueAtTime(1760, now)

  const g2 = ctx.createGain()
  g2.gain.value = 0.15

  g.gain.setValueAtTime(0.0001, now)
  g.gain.linearRampToValueAtTime(vol, now + 0.01)
  g.gain.exponentialRampToValueAtTime(0.0001, now + 0.3)

  osc1.connect(g)
  osc2.connect(g2)
  g2.connect(g)
  g.connect(ctx.destination)

  osc1.start(now)
  osc2.start(now)
  osc1.stop(now + 0.32)
  osc2.stop(now + 0.32)
}

export function playIncomingCallSound(volumePercent = 55) {
  const ctx = getAudioContext()
  if (!ctx) return

  const vol = Math.max(0.02, Math.min(1, volumePercent / 100)) * 0.24
  const now = ctx.currentTime

  // Two airy optical glass triplets (G5 -> B5 -> D6)
  const pulses = [0, 0.42]
  const freqs = [784.0, 987.77, 1174.66]

  for (const offset of pulses) {
    freqs.forEach((freq, idx) => {
      const start = now + offset + idx * 0.08
      const osc = ctx.createOscillator()
      const g = ctx.createGain()
      osc.type = 'sine'
      osc.frequency.setValueAtTime(freq, start)

      g.gain.setValueAtTime(0.0001, start)
      g.gain.linearRampToValueAtTime(vol, start + 0.015)
      g.gain.exponentialRampToValueAtTime(0.0001, start + 0.28)

      osc.connect(g)
      g.connect(ctx.destination)
      osc.start(start)
      osc.stop(start + 0.3)
    })
  }
}

export function playTimerCompleteSound(volumePercent = 60) {
  const ctx = getAudioContext()
  if (!ctx) return

  const vol = Math.max(0.03, Math.min(1, volumePercent / 100)) * 0.28
  const now = ctx.currentTime

  // Three crisp optical glass alarm pulses (C6 -> E6 -> G6)
  const pulses = [0, 0.42, 0.84]
  const freqs = [1046.5, 1318.51, 1567.98]

  for (const offset of pulses) {
    freqs.forEach((freq, idx) => {
      const start = now + offset + idx * 0.065
      const osc = ctx.createOscillator()
      const g = ctx.createGain()
      osc.type = 'sine'
      osc.frequency.setValueAtTime(freq, start)

      g.gain.setValueAtTime(0.0001, start)
      g.gain.linearRampToValueAtTime(vol, start + 0.012)
      g.gain.exponentialRampToValueAtTime(0.0001, start + 0.26)

      osc.connect(g)
      g.connect(ctx.destination)
      osc.start(start)
      osc.stop(start + 0.28)
    })
  }
}
