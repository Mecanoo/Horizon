import { AnimatePresence, motion } from 'framer-motion'
import {
  Check,
  ChevronDown,
  ChevronUp,
  Flag,
  Pause,
  Play,
  Plus,
  RotateCcw,
  SlidersHorizontal,
  Timer as TimerIcon,
  Trash2,
  Watch,
  X,
} from 'lucide-react'
import { useRef, useState } from 'react'
import {
  formatPresetLabel,
  formatStopwatch,
  type UseTimersReturn,
} from '../hooks/useTimers'

interface Props {
  timer: UseTimersReturn
}

type DigitUnit = 'h' | 'm' | 's'

function splitSeconds(totalSecs: number): { h: number; m: number; s: number } {
  const clamped = Math.max(0, Math.min(86399, Math.round(totalSecs)))
  const h = Math.floor(clamped / 3600)
  const m = Math.floor((clamped % 3600) / 60)
  const s = clamped % 60
  return { h, m, s }
}

function DigitRoller({
  value,
  label,
  max,
  editable,
  onAdjust,
}: {
  value: number
  label: string
  max: number
  editable: boolean
  onAdjust: (delta: number) => void
}) {
  const dragRef = useRef<{ startY: number; lastSteps: number } | null>(null)
  const [dragging, setDragging] = useState(false)

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.stopPropagation()
    if (!editable) return
    e.currentTarget.setPointerCapture(e.pointerId)
    dragRef.current = { startY: e.clientY, lastSteps: 0 }
    setDragging(true)
  }

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current || !editable) return
    e.stopPropagation()
    const dy = dragRef.current.startY - e.clientY // drag up => positive
    const steps = Math.trunc(dy / 16)
    const diff = steps - dragRef.current.lastSteps
    if (diff !== 0) {
      dragRef.current.lastSteps = steps
      onAdjust(diff)
    }
  }

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) return
    e.stopPropagation()
    dragRef.current = null
    setDragging(false)
  }

  const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    e.stopPropagation()
    if (!editable) return
    e.preventDefault()
    const delta = e.deltaY < 0 ? 1 : -1
    onAdjust(delta)
  }

  return (
    <div
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onWheel={handleWheel}
      title={editable ? `Arrastra arriba/abajo o usa la rueda (0–${max})` : undefined}
      className={`group/digit relative flex flex-col items-center rounded-xl border px-3 py-2 select-none transition-colors ${
        editable
          ? dragging
            ? 'cursor-ns-resize border-[color:var(--win-accent-light)]/50 bg-white/[0.09]'
            : 'cursor-ns-resize border-white/[0.08] bg-white/[0.04] hover:border-white/[0.16] hover:bg-white/[0.07]'
          : 'border-white/[0.06] bg-white/[0.03]'
      }`}
    >
      {editable && (
        <button
          type="button"
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation()
            onAdjust(1)
          }}
          className="mb-0.5 flex h-4 w-8 cursor-pointer items-center justify-center rounded text-white/25 opacity-0 transition hover:bg-white/10 hover:text-white group-hover/digit:opacity-100"
          tabIndex={-1}
          aria-label={`Subir ${label}`}
        >
          <ChevronUp className="h-3 w-3" />
        </button>
      )}
      <span className="font-display text-[34px] leading-none font-semibold tracking-tight tabular-nums text-white">
        {String(value).padStart(2, '0')}
      </span>
      <span className="mt-1 text-[9.5px] font-semibold tracking-wider text-[#a1a8b5] uppercase">
        {label}
      </span>
      {editable && (
        <button
          type="button"
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation()
            onAdjust(-1)
          }}
          className="mt-0.5 flex h-4 w-8 cursor-pointer items-center justify-center rounded text-white/25 opacity-0 transition hover:bg-white/10 hover:text-white group-hover/digit:opacity-100"
          tabIndex={-1}
          aria-label={`Bajar ${label}`}
        >
          <ChevronDown className="h-3 w-3" />
        </button>
      )}
    </div>
  )
}

export function TimersTab({ timer }: Props) {
  const [editingPresets, setEditingPresets] = useState(false)
  const [newPresetName, setNewPresetName] = useState('')

  const isCountdownEditable = timer.status !== 'running'
  const displaySecs = Math.ceil(Math.max(0, timer.remainingMs) / 1000)
  const { h, m, s } = splitSeconds(displaySecs)

  const progress =
    timer.totalMs > 0
      ? Math.max(0, Math.min(1, timer.remainingMs / timer.totalMs))
      : 0

  const adjustUnit = (unit: DigitUnit, delta: number) => {
    if (!isCountdownEditable) return
    let nh = h
    let nm = m
    let ns = s
    if (unit === 'h') {
      nh = (nh + delta + 24) % 24
    } else if (unit === 'm') {
      nm = (nm + delta + 60) % 60
    } else {
      ns = (ns + delta + 60) % 60
    }
    const nextTotal = nh * 3600 + nm * 60 + ns
    timer.setDurationSeconds(Math.max(1, nextTotal))
  }

  const handleSavePreset = () => {
    const secs = Math.max(1, h * 3600 + m * 60 + s)
    timer.addPreset(newPresetName.trim() || formatPresetLabel(secs), secs)
    setNewPresetName('')
  }

  const etaText = (() => {
    if (timer.status === 'finished') return '¡Tiempo cumplido!'
    if (timer.status === 'paused') return 'En pausa · arrastra los dígitos para ajustar'
    if (timer.status === 'running' && timer.endAtMs !== null) {
      const end = new Date(timer.endAtMs)
      const hhmm = end.toLocaleTimeString('es-ES', {
        hour: '2-digit',
        minute: '2-digit',
      })
      return `${timer.label} · termina a las ${hhmm}`
    }
    return 'Arrastra arriba/abajo o usa la rueda sobre HH · MM · SS'
  })()

  const sw = formatStopwatch(timer.stopwatchElapsedMs)

  return (
    <div className="flex h-full flex-col gap-3">
      {/* Top Mode Switcher: Cuenta atrás | Cronómetro */}
      <div className="flex items-center justify-between gap-2">
        <div className="inline-flex rounded-lg border border-white/[0.08] bg-white/[0.03] p-0.5">
          <button
            type="button"
            onClick={() => timer.setMode('countdown')}
            className={`flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1 text-[11.5px] font-medium transition-colors ${
              timer.mode === 'countdown'
                ? 'bg-white/[0.10] text-white'
                : 'text-[#a1a8b5] hover:text-white/90'
            }`}
          >
            <TimerIcon
              className="h-3.5 w-3.5"
              style={
                timer.mode === 'countdown'
                  ? { color: 'var(--win-accent-light)' }
                  : undefined
              }
            />
            Cuenta atrás
          </button>
          <button
            type="button"
            onClick={() => timer.setMode('stopwatch')}
            className={`flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1 text-[11.5px] font-medium transition-colors ${
              timer.mode === 'stopwatch'
                ? 'bg-white/[0.10] text-white'
                : 'text-[#a1a8b5] hover:text-white/90'
            }`}
          >
            <Watch
              className="h-3.5 w-3.5"
              style={
                timer.mode === 'stopwatch'
                  ? { color: 'var(--win-accent-light)' }
                  : undefined
              }
            />
            Cronómetro
          </button>
        </div>

        {timer.mode === 'countdown' && (
          <button
            type="button"
            onClick={() => setEditingPresets((v) => !v)}
            className={`flex cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors ${
              editingPresets
                ? 'border-white/20 bg-white/[0.11] text-white'
                : 'border-white/[0.08] bg-white/[0.04] text-[#a1a8b5] hover:bg-white/[0.08] hover:text-white'
            }`}
          >
            <SlidersHorizontal className="h-3 w-3" />
            {editingPresets ? 'Listo' : 'Presets'}
          </button>
        )}
      </div>

      {timer.mode === 'countdown' ? (
        <div className="flex min-h-0 flex-1 flex-col gap-3">
          {/* Countdown Hero Card */}
          <div className="optical-surface flex flex-col items-center justify-center rounded-2xl px-4 py-4">
            <div className="flex items-center gap-2">
              <DigitRoller
                value={h}
                label="Horas"
                max={23}
                editable={isCountdownEditable}
                onAdjust={(d) => adjustUnit('h', d)}
              />
              <span className="pb-4 text-[26px] font-semibold text-white/30">:</span>
              <DigitRoller
                value={m}
                label="Min"
                max={59}
                editable={isCountdownEditable}
                onAdjust={(d) => adjustUnit('m', d)}
              />
              <span className="pb-4 text-[26px] font-semibold text-white/30">:</span>
              <DigitRoller
                value={s}
                label="Seg"
                max={59}
                editable={isCountdownEditable}
                onAdjust={(d) => adjustUnit('s', d)}
              />
            </div>

            {/* Subtle progress track */}
            <div className="mt-3.5 h-1.5 w-full max-w-[340px] overflow-hidden rounded-full bg-white/[0.08]">
              <motion.div
                className="h-full rounded-full"
                animate={{ width: `${Math.round(progress * 100)}%` }}
                transition={{ duration: 0.25 }}
                style={{
                  backgroundColor:
                    timer.status === 'finished'
                      ? '#f87171'
                      : timer.status === 'paused'
                        ? '#fbbf24'
                        : 'var(--win-accent-light)',
                }}
              />
            </div>

            <p className="mt-2 text-[11px] text-[#a1a8b5]">{etaText}</p>

            {/* Primary Controls */}
            <div className="mt-3 flex items-center gap-2">
              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.96 }}
                onClick={timer.togglePlayPause}
                className="fluent-accent-btn flex cursor-pointer items-center gap-1.5 rounded-lg px-5 py-2 text-[12px]"
              >
                {timer.status === 'running' ? (
                  <>
                    <Pause className="h-3.5 w-3.5 fill-current" />
                    Pausar
                  </>
                ) : (
                  <>
                    <Play className="h-3.5 w-3.5 fill-current" />
                    {timer.status === 'paused' ? 'Reanudar' : 'Iniciar'}
                  </>
                )}
              </motion.button>

              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.96 }}
                onClick={timer.stop}
                disabled={timer.status === 'idle' && timer.remainingMs === timer.totalMs}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/[0.1] bg-white/[0.05] px-3 py-2 text-[12px] font-medium text-white/85 transition hover:bg-white/[0.1] disabled:cursor-not-allowed disabled:opacity-35"
                title="Reiniciar"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                Reiniciar
              </motion.button>

              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.96 }}
                onClick={() => timer.addSeconds(60)}
                className="flex cursor-pointer items-center gap-1 rounded-lg border border-white/[0.1] bg-white/[0.05] px-2.5 py-2 text-[11.5px] font-medium text-white/80 transition hover:bg-white/[0.1]"
                title="Añadir 1 minuto"
              >
                +1m
              </motion.button>
            </div>
          </div>

          {/* Presets Bar + Inline Configurator */}
          <div className="optical-surface flex min-h-0 flex-1 flex-col justify-between rounded-2xl p-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold text-[#a1a8b5]">
                Presets rápidos
              </span>
              {editingPresets && (
                <span className="text-[10px] text-[#6d7482]">
                  Ajusta el tiempo arriba y guárdalo
                </span>
              )}
            </div>

            <div className="nusa-scroll mt-2 flex flex-wrap gap-1.5 overflow-y-auto">
              {timer.presets.map((preset) => {
                const isActive = timer.activePresetId === preset.id
                return (
                  <div
                    key={preset.id}
                    className={`group/preset inline-flex items-center rounded-lg border transition-colors ${
                      isActive
                        ? 'border-[color:var(--win-accent-light)]/50 bg-white/[0.10] text-white'
                        : 'border-white/[0.08] bg-white/[0.04] text-white/80 hover:border-white/[0.15] hover:bg-white/[0.08]'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => timer.selectPreset(preset, false)}
                      onDoubleClick={() => timer.selectPreset(preset, true)}
                      className="flex cursor-pointer items-center gap-1.5 px-2.5 py-1.5 text-[11.5px] font-medium"
                      title="Clic para cargar · Doble clic para iniciar"
                    >
                      <span
                        className="font-semibold tabular-nums"
                        style={
                          isActive ? { color: 'var(--win-accent-light)' } : undefined
                        }
                      >
                        {preset.label}
                      </span>
                      {preset.caption !== preset.label && (
                        <span className="text-[10.5px] text-[#a1a8b5]">
                          {preset.caption}
                        </span>
                      )}
                    </button>
                    {editingPresets && (
                      <button
                        type="button"
                        onClick={() => timer.removePreset(preset.id)}
                        className="mr-1 flex h-5 w-5 cursor-pointer items-center justify-center rounded text-white/45 transition hover:bg-rose-500/25 hover:text-rose-200"
                        title="Eliminar preset"
                      >
                        <X className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                )
              })}
            </div>

            <AnimatePresence>
              {editingPresets && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: 'auto' }}
                  exit={{ opacity: 0, height: 0 }}
                  className="mt-2.5 flex items-center gap-1.5 overflow-hidden border-t border-white/[0.08] pt-2.5"
                >
                  <input
                    type="text"
                    value={newPresetName}
                    onChange={(e) => setNewPresetName(e.target.value)}
                    onKeyDown={(e) => {
                      e.stopPropagation()
                      if (e.key === 'Enter') handleSavePreset()
                    }}
                    placeholder={`Nombre para ${formatPresetLabel(Math.max(1, h * 3600 + m * 60 + s))}...`}
                    className="min-w-0 flex-1 rounded-lg border border-white/[0.1] bg-black/25 px-2.5 py-1.5 text-[11.5px] text-white placeholder-[#6d7482] outline-none focus:border-[color:var(--win-accent-light)]/60"
                  />
                  <button
                    type="button"
                    onClick={handleSavePreset}
                    className="fluent-accent-btn flex cursor-pointer items-center gap-1 rounded-lg px-3 py-1.5 text-[11.5px]"
                  >
                    <Plus className="h-3.5 w-3.5" />
                    Guardar
                  </button>
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </div>
      ) : (
        /* Stopwatch Mode */
        <div className="flex min-h-0 flex-1 flex-col gap-3">
          <div className="optical-surface flex flex-col items-center justify-center rounded-2xl px-4 py-6">
            <div className="flex items-baseline gap-1">
              <span className="font-display text-[46px] leading-none font-semibold tracking-tight tabular-nums text-white">
                {sw.main}
              </span>
              <span
                className="font-mono-chip text-[20px] font-semibold tabular-nums"
                style={{ color: 'var(--win-accent-light)' }}
              >
                .{sw.centis}
              </span>
            </div>

            <div className="mt-5 flex items-center gap-2">
              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.96 }}
                onClick={timer.toggleStopwatch}
                className="fluent-accent-btn flex cursor-pointer items-center gap-1.5 rounded-lg px-5 py-2 text-[12px]"
              >
                {timer.stopwatchStatus === 'running' ? (
                  <>
                    <Pause className="h-3.5 w-3.5 fill-current" />
                    Pausar
                  </>
                ) : (
                  <>
                    <Play className="h-3.5 w-3.5 fill-current" />
                    {timer.stopwatchStatus === 'paused' ? 'Reanudar' : 'Iniciar'}
                  </>
                )}
              </motion.button>

              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.96 }}
                onClick={timer.recordStopwatchLap}
                disabled={timer.stopwatchStatus === 'idle'}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/[0.1] bg-white/[0.05] px-3 py-2 text-[12px] font-medium text-white/85 transition hover:bg-white/[0.1] disabled:cursor-not-allowed disabled:opacity-35"
              >
                <Flag className="h-3.5 w-3.5" />
                Vuelta
              </motion.button>

              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.96 }}
                onClick={timer.resetStopwatch}
                disabled={timer.stopwatchStatus === 'idle' && timer.stopwatchElapsedMs === 0}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/[0.1] bg-white/[0.05] px-3 py-2 text-[12px] font-medium text-white/85 transition hover:bg-white/[0.1] disabled:cursor-not-allowed disabled:opacity-35"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                Reiniciar
              </motion.button>
            </div>
          </div>

          <div className="optical-surface flex min-h-0 flex-1 flex-col rounded-2xl p-3">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-semibold text-[#a1a8b5]">
                Vueltas ({timer.stopwatchLaps.length})
              </span>
              {timer.stopwatchLaps.length > 0 && (
                <button
                  type="button"
                  onClick={timer.resetStopwatch}
                  className="flex cursor-pointer items-center gap-1 text-[10.5px] text-[#a1a8b5] hover:text-white"
                >
                  <Trash2 className="h-3 w-3" />
                  Limpiar
                </button>
              )}
            </div>
            {timer.stopwatchLaps.length === 0 ? (
              <div className="flex flex-1 items-center justify-center text-[11.5px] text-[#6d7482]">
                Pulsa Vuelta mientras corre el cronómetro para registrar parciales
              </div>
            ) : (
              <div className="nusa-scroll mt-2 flex flex-1 flex-col gap-1 overflow-y-auto pr-1">
                {timer.stopwatchLaps.map((lapMs, idx) => {
                  const lapNum = timer.stopwatchLaps.length - idx
                  const prevMs = timer.stopwatchLaps[idx + 1] ?? 0
                  const delta = formatStopwatch(Math.max(0, lapMs - prevMs))
                  const total = formatStopwatch(lapMs)
                  return (
                    <div
                      key={`${lapNum}-${lapMs}`}
                      className="flex items-center justify-between rounded-lg border border-white/[0.06] bg-white/[0.03] px-3 py-1.5 text-[11.5px]"
                    >
                      <span className="flex items-center gap-1.5 font-medium text-[#a1a8b5]">
                        <Check className="h-3 w-3 text-white/40" />
                        Vuelta {lapNum}
                      </span>
                      <div className="flex items-center gap-3 font-mono-chip tabular-nums">
                        <span className="text-[10.5px] text-[#6d7482]">
                          +{delta.main}.{delta.centis}
                        </span>
                        <span className="font-semibold text-white">
                          {total.main}.{total.centis}
                        </span>
                      </div>
                    </div>
                  )
                })}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  )
}
