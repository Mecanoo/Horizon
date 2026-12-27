import { invoke } from '@tauri-apps/api/core'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Download,
  LayoutGrid,
  RotateCcw,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  X,
} from 'lucide-react'
import { useEffect, useState } from 'react'
import type {
  DockSettings,
  IconSizePreset,
  JellyPreset,
  LauncherHotkeyPreset,
} from '../types'

interface Props {
  settings: DockSettings
  onUpdate: <K extends keyof DockSettings>(key: K, value: DockSettings[K]) => void
  onReset: () => void
  onReimportPinned: () => void
  onClose: () => void
}

type TabId = 'general' | 'glass' | 'dock'

const TABS: { id: TabId; label: string; icon: React.ReactNode }[] = [
  { id: 'general', label: 'General', icon: <SlidersHorizontal className="h-3 w-3" /> },
  { id: 'glass', label: 'Cristal', icon: <Sparkles className="h-3 w-3" /> },
  { id: 'dock', label: 'Dock', icon: <LayoutGrid className="h-3 w-3" /> },
]

const JELLY_OPTIONS: { id: JellyPreset; label: string }[] = [
  { id: 'suave', label: 'Suave' },
  { id: 'gelatina', label: 'Gelatina' },
  { id: 'extremo', label: 'Extremo' },
]

const SIZE_OPTIONS: { id: IconSizePreset; label: string }[] = [
  { id: 'compacto', label: 'Compacto' },
  { id: 'estandar', label: 'Estándar' },
  { id: 'amplio', label: 'Amplio' },
]

const HOTKEY_OPTIONS: { id: LauncherHotkeyPreset; label: string }[] = [
  { id: 'alt_space', label: 'Alt + Esp' },
  { id: 'ctrl_space', label: 'Ctrl + Esp' },
  { id: 'alt_q', label: 'Alt + Q' },
  { id: 'none', label: 'Off' },
]

export function SettingsPanel({
  settings,
  onUpdate,
  onReset,
  onReimportPinned,
  onClose,
}: Props) {
  const [activeTab, setActiveTab] = useState<TabId>('general')
  const [autostart, setAutostart] = useState(false)

  useEffect(() => {
    void invoke<boolean>('get_autostart_enabled')
      .then((enabled) => setAutostart(enabled))
      .catch(() => {})
  }, [])

  const toggleAutostart = async (next: boolean) => {
    try {
      const saved = await invoke<boolean>('set_autostart_enabled', { enabled: next })
      setAutostart(saved)
    } catch {
      // Ignore
    }
  }

  return (
    <div
      onClick={(e) => e.stopPropagation()}
      className="relative flex h-[372px] w-[440px] flex-col p-4 text-white"
    >

      {/* Header */}
      <div className="relative z-10 mb-3 flex items-center justify-between">
        <div>
          <h2 className="font-display text-sm font-semibold tracking-tight text-white">
            Ajustes
          </h2>
          <p className="text-[11px] text-[#A1A6B3]">Configuración de Harbor</p>
        </div>

        <div className="flex items-center gap-1.5">
          <motion.button
            whileTap={{ scale: 0.9 }}
            onClick={onReset}
            className="flex cursor-pointer items-center gap-1 rounded-lg border border-white/10 bg-white/[0.05] px-2 py-1 text-[11px] text-white/65 transition hover:bg-white/12 hover:text-white"
            title="Restablecer ajustes"
          >
            <RotateCcw className="h-3 w-3" />
            Reset
          </motion.button>
          <motion.button
            whileTap={{ scale: 0.88 }}
            onClick={onClose}
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full border border-white/12 bg-white/[0.07] text-white/75 transition hover:bg-white/18 hover:text-white"
            aria-label="Cerrar ajustes"
          >
            <X className="h-3.5 w-3.5" />
          </motion.button>
        </div>
      </div>

      {/* Category Segmented Rail */}
      <div className="relative z-10 mb-3 grid grid-cols-3 gap-1 rounded-2xl border border-white/10 bg-white/[0.04] p-1">
        {TABS.map((tab) => {
          const isActive = activeTab === tab.id
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveTab(tab.id)}
              className={`relative flex cursor-pointer items-center justify-center gap-1.5 rounded-xl py-1.5 text-[11px] font-medium transition-colors ${
                isActive ? 'text-[#0B0C10]' : 'text-white/60 hover:text-white'
              }`}
            >
              {isActive && (
                <motion.span
                  layoutId="dock-settings-tab-pill"
                  transition={{ type: 'spring', stiffness: 440, damping: 28 }}
                  className="absolute inset-0 rounded-xl bg-white shadow-[0_2px_10px_rgba(255,255,255,0.2)]"
                />
              )}
              <span className="relative z-10 flex items-center gap-1">
                {tab.icon}
                <span>{tab.label}</span>
              </span>
            </button>
          )
        })}
      </div>

      {/* Content */}
      <div className="nusa-scroll relative z-10 min-h-0 flex-1 overflow-y-auto pr-1">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={activeTab}
            initial={{ opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.14 }}
            className="space-y-3"
          >
            {activeTab === 'general' && (
              <>
                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Sustitución de barra de tareas</SectionLabel>
                  <ToggleRow
                    label="Ocultar barra nativa de Windows"
                    description="Se restaura automáticamente al cerrar Harbor"
                    checked={settings.hideNativeTaskbar}
                    onChange={(v) => onUpdate('hideNativeTaskbar', v)}
                  />
                  <div className="pt-0.5">
                    <div className="mb-1.5 flex items-center justify-between">
                      <span className="text-xs font-medium text-white/90">
                        Atajo del lanzador
                      </span>
                      <span className="text-[10px] text-white/40">Win sola + atajo</span>
                    </div>
                    <div className="grid grid-cols-4 gap-1 rounded-xl border border-white/10 bg-black/30 p-1">
                      {HOTKEY_OPTIONS.map((opt) => {
                        const active = settings.launcherHotkey === opt.id
                        return (
                          <button
                            key={opt.id}
                            type="button"
                            onClick={() => onUpdate('launcherHotkey', opt.id)}
                            className={`cursor-pointer rounded-lg py-1 text-[10.5px] font-medium transition ${
                              active
                                ? 'bg-white text-[#0B0C10] shadow-sm'
                                : 'text-white/60 hover:bg-white/[0.06] hover:text-white'
                            }`}
                          >
                            {opt.label}
                          </button>
                        )
                      })}
                    </div>
                  </div>
                  <div className="flex items-center justify-between gap-2 rounded-xl border border-white/8 bg-black/25 px-2.5 py-1.5 text-[10.5px] text-white/55">
                    <span className="flex items-center gap-1.5">
                      <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-[#34D399]" />
                      Rescate rápido siempre disponible en el icono de bandeja
                    </span>
                  </div>
                </div>

                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Comportamiento inteligente</SectionLabel>
                  <ToggleRow
                    label="Auto-Hide inteligente"
                    description="Se oculta cuando una ventana toca abajo y reaparece al rozar el borde"
                    checked={settings.smartAutoHide}
                    onChange={(v) => onUpdate('smartAutoHide', v)}
                  />
                  <ToggleRow
                    label="Ocultar en pantalla completa"
                    description="Desaparece automáticamente en juegos y vídeos"
                    checked={settings.autoHideFullscreen}
                    onChange={(v) => onUpdate('autoHideFullscreen', v)}
                  />
                  <ToggleRow
                    label="Iniciar con Windows"
                    description="Abre Harbor automáticamente al encender el PC"
                    checked={autostart}
                    onChange={(v) => void toggleAutostart(v)}
                  />
                  <ToggleRow
                    label="Cerrar paneles al hacer clic fuera"
                    checked={settings.closeOnOutsideClick}
                    onChange={(v) => onUpdate('closeOnOutsideClick', v)}
                  />
                </div>
              </>
            )}

            {activeTab === 'glass' && (
              <div className="optical-surface space-y-4 rounded-[18px] p-4">
                <SectionLabel>Cristal óptico y física</SectionLabel>

                <div>
                  <div className="mb-1.5 flex items-center justify-between text-xs">
                    <span className="text-white/90">Opacidad del cristal</span>
                    <span className="font-mono-chip text-[11px] tabular-nums text-white/55">
                      {settings.glassOpacity}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={45}
                    max={95}
                    step={1}
                    value={settings.glassOpacity}
                    onChange={(e) => onUpdate('glassOpacity', Number(e.target.value))}
                    className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
                  />
                </div>

                <div>
                  <div className="mb-2 text-xs text-white/90">Tamaño de iconos</div>
                  <div className="grid grid-cols-3 gap-1.5 rounded-xl border border-white/10 bg-black/30 p-1">
                    {SIZE_OPTIONS.map((opt) => {
                      const active = settings.iconSize === opt.id
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => onUpdate('iconSize', opt.id)}
                          className={`cursor-pointer rounded-lg py-1.5 text-[11px] font-medium transition ${
                            active
                              ? 'bg-white text-[#0B0C10] shadow-sm'
                              : 'text-white/60 hover:bg-white/[0.06] hover:text-white'
                          }`}
                        >
                          {opt.label}
                        </button>
                      )
                    })}
                  </div>
                </div>

                <div>
                  <div className="mb-2 text-xs text-white/90">Rebote gelatinoso</div>
                  <div className="grid grid-cols-3 gap-1.5 rounded-xl border border-white/10 bg-black/30 p-1">
                    {JELLY_OPTIONS.map((opt) => {
                      const active = settings.jellyPreset === opt.id
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => onUpdate('jellyPreset', opt.id)}
                          className={`cursor-pointer rounded-lg py-1.5 text-[11px] font-medium transition ${
                            active
                              ? 'bg-white text-[#0B0C10] shadow-sm'
                              : 'text-white/60 hover:bg-white/[0.06] hover:text-white'
                          }`}
                        >
                          {opt.label}
                        </button>
                      )
                    })}
                  </div>
                </div>
              </div>
            )}

            {activeTab === 'dock' && (
              <>
                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Elementos de la isla</SectionLabel>
                  <ToggleRow
                    label="Etiquetas y vista de ventanas al pasar el cursor"
                    description="Muestra el nombre o las ventanas abiertas encima del icono"
                    checked={settings.showHoverLabels}
                    onChange={(v) => onUpdate('showHoverLabels', v)}
                  />
                  <ToggleRow
                    label="Mezclador de volumen rápido"
                    description="Rueda del ratón para subir/bajar y clic para mezclador"
                    checked={settings.showVolumeControl}
                    onChange={(v) => onUpdate('showVolumeControl', v)}
                  />
                  <ToggleRow
                    label="Botón de No molestar"
                    description="Silencia y oculta las notificaciones de Zenith con un clic"
                    checked={settings.showDndControl}
                    onChange={(v) => onUpdate('showDndControl', v)}
                  />
                  <ToggleRow
                    label="Integración con Enlace Móvil"
                    description="Muestra tu teléfono y acceso rápido a su pantalla en el lanzador"
                    checked={settings.showPhoneLink}
                    onChange={(v) => onUpdate('showPhoneLink', v)}
                  />
                </div>

                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Apps ancladas</SectionLabel>
                  <p className="text-[11px] text-white/55">
                    Haz clic derecho en cualquier icono del dock para anclarlo, moverlo o quitarlo.
                  </p>
                  <button
                    type="button"
                    onClick={onReimportPinned}
                    className="flex cursor-pointer items-center gap-1.5 rounded-xl border border-white/12 bg-white/[0.06] px-3 py-1.5 text-[11px] font-medium text-white/85 transition hover:bg-white/14"
                  >
                    <Download className="h-3.5 w-3.5" />
                    Importar anclados desde la barra de Windows
                  </button>
                </div>
              </>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  )
}

function SectionLabel({ children }: { children: React.ReactNode }) {
  return (
    <div className="font-mono-chip text-[10px] uppercase tracking-[0.14em] text-white/40">
      {children}
    </div>
  )
}

function ToggleRow({
  label,
  description,
  checked,
  onChange,
}: {
  label: string
  description?: string
  checked: boolean
  onChange: (next: boolean) => void
}) {
  return (
    <div className="flex items-center justify-between gap-3">
      <div className="min-w-0">
        <div className="text-xs font-medium text-white/90">{label}</div>
        {description && <div className="text-[10.5px] text-white/45">{description}</div>}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={`relative h-5 w-9 shrink-0 cursor-pointer rounded-full border transition ${
          checked
            ? 'border-white/30 bg-white'
            : 'border-white/15 bg-white/10 hover:bg-white/15'
        }`}
      >
        <motion.span
          layout
          transition={{ type: 'spring', stiffness: 520, damping: 30 }}
          className={`absolute top-0.5 h-3.5 w-3.5 rounded-full ${
            checked ? 'right-0.5 bg-[#0B0C10]' : 'left-0.5 bg-white/80'
          }`}
        />
      </button>
    </div>
  )
}
