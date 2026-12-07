import { invoke } from '@tauri-apps/api/core'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Check,
  ChevronDown,
  Headphones,
  Mic,
  Volume1,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import { useState } from 'react'
import type { AudioDeviceInfo, AudioState } from '../types'

interface Props {
  audio: AudioState
  onVolumeChange: (level: number) => void
  onToggleMute: () => void
  onRefresh: () => void
  onClose: () => void
}

type ExpandedPicker = 'output' | 'input' | null

export function AudioPanel({
  audio,
  onVolumeChange,
  onToggleMute,
  onRefresh,
  onClose,
}: Props) {
  const [expandedPicker, setExpandedPicker] = useState<ExpandedPicker>(null)
  const [switchingId, setSwitchingId] = useState<string | null>(null)

  const VolumeGlyph =
    audio.muted || audio.volume === 0
      ? VolumeX
      : audio.volume < 45
        ? Volume1
        : Volume2

  const defaultOutput =
    audio.output_devices.find((d) => d.is_default) ?? audio.output_devices[0] ?? null
  const defaultInput =
    audio.input_devices.find((d) => d.is_default) ?? audio.input_devices[0] ?? null

  const handleSelectDevice = async (deviceId: string) => {
    setSwitchingId(deviceId)
    try {
      await invoke('set_default_audio_device', { deviceId })
      onRefresh()
      setExpandedPicker(null)
    } catch {
      // Ignore
    } finally {
      setSwitchingId(null)
    }
  }

  const handleSessionVolume = async (pid: number, level: number) => {
    try {
      await invoke('set_session_volume', { pid, level })
      onRefresh()
    } catch {
      // Ignore
    }
  }

  const handleSessionMute = async (pid: number) => {
    try {
      await invoke('toggle_session_mute', { pid })
      onRefresh()
    } catch {
      // Ignore
    }
  }

  return (
    <div
      onClick={(e) => e.stopPropagation()}
      className="relative flex max-h-[410px] w-[340px] flex-col p-3.5 text-white"
    >

      <div className="relative z-10 mb-3 flex items-center justify-between">
        <div>
          <h3 className="font-display text-xs font-semibold tracking-tight text-white">
            Mezclador de audio
          </h3>
          <p className="text-[10.5px] text-white/45">
            Rueda del ratón en el dock para ajuste rápido
          </p>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-full text-white/50 transition hover:bg-white/12 hover:text-white"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="nusa-scroll relative z-10 min-h-0 flex-1 space-y-2.5 overflow-y-auto pr-0.5">
        {/* Master volume */}
        <div className="optical-surface rounded-2xl p-3">
          <div className="mb-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onToggleMute}
                className={`flex h-7 w-7 cursor-pointer items-center justify-center rounded-xl border transition ${
                  audio.muted
                    ? 'border-red-400/35 bg-red-500/20 text-red-200'
                    : 'border-white/12 bg-white/[0.08] text-white hover:bg-white/16'
                }`}
                title={audio.muted ? 'Activar sonido' : 'Silenciar'}
              >
                <VolumeGlyph className="h-3.5 w-3.5" />
              </button>
              <span className="text-xs font-medium text-white/90">Volumen general</span>
            </div>
            <span className="font-mono-chip text-[11px] tabular-nums text-white/65">
              {audio.muted ? 'MUTE' : `${audio.volume}%`}
            </span>
          </div>

          <input
            type="range"
            min={0}
            max={100}
            step={1}
            value={audio.muted ? 0 : audio.volume}
            onChange={(e) => onVolumeChange(Number(e.target.value))}
            className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
          />
        </div>

        {/* Output & Input Device Selectors */}
        {(audio.output_devices.length > 0 || audio.input_devices.length > 0) && (
          <div className="space-y-1.5">
            <div className="font-mono-chip px-1 text-[9.5px] uppercase tracking-[0.14em] text-white/40">
              Dispositivos
            </div>

            {audio.output_devices.length > 0 && (
              <DeviceSelectorRow
                label="Salida"
                icon={<Headphones className="h-3.5 w-3.5 text-white/75" />}
                currentName={defaultOutput?.name ?? 'Sin dispositivo'}
                devices={audio.output_devices}
                expanded={expandedPicker === 'output'}
                switchingId={switchingId}
                onToggle={() =>
                  setExpandedPicker((prev) => (prev === 'output' ? null : 'output'))
                }
                onSelect={(id) => void handleSelectDevice(id)}
              />
            )}

            {audio.input_devices.length > 0 && (
              <DeviceSelectorRow
                label="Entrada"
                icon={<Mic className="h-3.5 w-3.5 text-white/75" />}
                currentName={defaultInput?.name ?? 'Sin micrófono'}
                devices={audio.input_devices}
                expanded={expandedPicker === 'input'}
                switchingId={switchingId}
                onToggle={() =>
                  setExpandedPicker((prev) => (prev === 'input' ? null : 'input'))
                }
                onSelect={(id) => void handleSelectDevice(id)}
              />
            )}
          </div>
        )}

        {/* Active per-app sessions */}
        {audio.sessions.length > 0 && (
          <div className="space-y-1.5">
            <div className="font-mono-chip px-1 text-[9.5px] uppercase tracking-[0.14em] text-white/40">
              Aplicaciones activas
            </div>
            {audio.sessions.map((sess) => (
              <div
                key={sess.pid}
                className="rounded-xl border border-white/10 bg-white/[0.04] px-2.5 py-2"
              >
                <div className="mb-1.5 flex items-center justify-between gap-2">
                  <button
                    type="button"
                    onClick={() => void handleSessionMute(sess.pid)}
                    className="flex min-w-0 cursor-pointer items-center gap-1.5 text-left"
                    title={sess.muted ? 'Activar audio' : 'Silenciar app'}
                  >
                    {sess.muted ? (
                      <VolumeX className="h-3 w-3 shrink-0 text-red-300" />
                    ) : (
                      <Volume2 className="h-3 w-3 shrink-0 text-white/65" />
                    )}
                    <span className="truncate text-[11.5px] font-medium text-white/90">
                      {sess.name}
                    </span>
                  </button>
                  <span className="font-mono-chip shrink-0 text-[10.5px] tabular-nums text-white/50">
                    {sess.muted ? 'MUTE' : `${sess.volume}%`}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  step={1}
                  value={sess.muted ? 0 : sess.volume}
                  onChange={(e) => void handleSessionVolume(sess.pid, Number(e.target.value))}
                  className="h-1 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
                />
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  )
}

function DeviceSelectorRow({
  label,
  icon,
  currentName,
  devices,
  expanded,
  switchingId,
  onToggle,
  onSelect,
}: {
  label: string
  icon: React.ReactNode
  currentName: string
  devices: AudioDeviceInfo[]
  expanded: boolean
  switchingId: string | null
  onToggle: () => void
  onSelect: (id: string) => void
}) {
  return (
    <div className="overflow-hidden rounded-xl border border-white/10 bg-white/[0.045]">
      <button
        type="button"
        onClick={onToggle}
        className="flex w-full cursor-pointer items-center justify-between gap-2 px-2.5 py-2 text-left transition hover:bg-white/[0.06]"
      >
        <div className="flex min-w-0 items-center gap-2">
          <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-white/[0.06]">
            {icon}
          </div>
          <div className="min-w-0">
            <div className="font-mono-chip text-[9px] uppercase tracking-[0.12em] text-white/40">
              {label}
            </div>
            <div className="truncate text-[11.5px] font-medium text-white/90">{currentName}</div>
          </div>
        </div>
        <ChevronDown
          className={`h-3.5 w-3.5 shrink-0 text-white/45 transition-transform duration-200 ${
            expanded ? 'rotate-180 text-white/80' : ''
          }`}
        />
      </button>

      <AnimatePresence initial={false}>
        {expanded && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.16 }}
            className="overflow-hidden border-t border-white/8 bg-black/25"
          >
            <div className="nusa-scroll max-h-[128px] space-y-0.5 overflow-y-auto p-1.5">
              {devices.map((dev) => (
                <button
                  key={dev.id}
                  type="button"
                  disabled={switchingId === dev.id}
                  onClick={() => onSelect(dev.id)}
                  className={`flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-left text-[11px] transition ${
                    dev.is_default
                      ? 'bg-white/12 font-medium text-white'
                      : 'text-white/70 hover:bg-white/[0.08] hover:text-white'
                  }`}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <span
                      className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                        dev.is_default
                          ? 'bg-[#34D399] shadow-[0_0_8px_rgba(52,211,153,0.85)]'
                          : 'bg-white/20'
                      }`}
                    />
                    <span className="truncate">{dev.name}</span>
                  </span>
                  {dev.is_default && <Check className="h-3 w-3 shrink-0 text-[#34D399]" />}
                </button>
              ))}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
