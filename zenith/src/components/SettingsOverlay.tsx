import { invoke } from '@tauri-apps/api/core'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Bell,
  Blocks,
  Plus,
  RefreshCw,
  RotateCcw,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  X,
} from 'lucide-react'
import { useEffect, useState } from 'react'
import type {
  AppSettings,
  CalendarProvider,
  HudConflictPriority,
  JellyPreset,
  LinkedCalendar,
  PillSizeMode,
  WidgetId,
} from '../hooks/useSettings'
import { type NotificationSoundPreset, playNotificationSound } from '../utils/sound'

export interface AgyModel {
  id: string
  label: string
}

interface Props {
  settings: AppSettings
  onUpdate: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => void
  onReset: () => void
  onClose: () => void
  calendarCount: number
  calendarLoading: boolean
  calendarError: string | null
  onSyncCalendars: () => void
  agyModels: AgyModel[]
  agyModelsLoading: boolean
  onRefreshModels: () => void
  onTestNotification: () => void
  onTestIncomingCall: () => void
  discordRpcConnected: boolean
  discordRpcUser: string | null
  discordRpcConnecting: boolean
  discordRpcError: string | null
  discordSecretInput: string
  onDiscordSecretInputChange: (value: string) => void
  discordHasSavedSecret: boolean
  onClearDiscordSecret: () => void
  onConnectDiscordRpc: () => void
  onDisconnectDiscordRpc: () => void
}

type SettingsTab = 'general' | 'glass' | 'integrations' | 'alerts'

const SETTINGS_TABS: { id: SettingsTab; label: string; icon: React.ReactNode }[] = [
  { id: 'general', label: 'General', icon: <SlidersHorizontal className="h-3 w-3" /> },
  { id: 'glass', label: 'Cristal', icon: <Sparkles className="h-3 w-3" /> },
  { id: 'integrations', label: 'Apps', icon: <Blocks className="h-3 w-3" /> },
  { id: 'alerts', label: 'Voz y Avisos', icon: <Bell className="h-3 w-3" /> },
]

const JELLY_OPTIONS: { id: JellyPreset; label: string }[] = [
  { id: 'suave', label: 'Suave' },
  { id: 'gelatina', label: 'Gelatina' },
  { id: 'extremo', label: 'Extremo' },
]

const PILL_SIZE_MODE_OPTIONS: { id: PillSizeMode; label: string }[] = [
  { id: 'auto', label: 'Automático' },
  { id: 'manual', label: 'Manual' },
]

const PILL_WIDTH_PRESETS: { label: string; width: number }[] = [
  { label: 'Compacta', width: 300 },
  { label: 'Media', width: 420 },
  { label: 'Ancha', width: 540 },
]

const PRIORITY_OPTIONS: { id: HudConflictPriority; label: string }[] = [
  { id: 'calls', label: 'Llamadas' },
  { id: 'music', label: 'Música' },
]

const SOUND_OPTIONS: { id: NotificationSoundPreset; label: string }[] = [
  { id: 'cristal', label: 'Cristal' },
  { id: 'gota', label: 'Gota' },
  { id: 'pulso', label: 'Pulso' },
]

const WIDGET_TOGGLES: { id: WidgetId; label: string; description: string }[] = [
  { id: 'clock', label: 'Hora y calendario', description: 'Reloj, fecha y próximos eventos' },
  { id: 'shelf', label: 'Archivos (Shelf)', description: 'Bandeja temporal para arrastrar archivos' },
  { id: 'timers', label: 'Temporizadores', description: 'Cuenta atrás, Pomodoro y alertas' },
  { id: 'music', label: 'Música y letras', description: 'Controles de reproducción y letras' },
  { id: 'chat', label: 'Antigravity (IA)', description: 'Chat rápido y acciones del PC' },
  { id: 'system', label: 'Sistema y clima', description: 'CPU, RAM, red y previsión meteorológica' },
  { id: 'notifications', label: 'Notificaciones', description: 'Historial de avisos de Windows' },
]

const CALENDAR_SWATCHES = [
  '#60A5FA', // azul
  '#34D399', // esmeralda
  '#FBBF24', // ámbar
  '#F472B6', // rosa
  '#A78BFA', // violeta
  '#FB7185', // coral
  '#22D3EE', // cian
  '#E5E7EB', // plata
]

const PROVIDER_META: Record<
  CalendarProvider,
  { label: string; color: string; placeholder: string }
> = {
  google: {
    label: 'Google',
    color: '#60A5FA',
    placeholder: 'https://calendar.google.com/calendar/ical/.../basic.ics',
  },
  samsung: {
    label: 'Samsung',
    color: '#34D399',
    placeholder: 'URL .ics de tu cuenta Google/Outlook vinculada en Samsung',
  },
  ical: {
    label: 'iCal / .ics',
    color: '#F472B6',
    placeholder: 'https://... o webcal://...',
  },
}

export function SettingsOverlay({
  settings,
  onUpdate,
  onReset,
  onClose,
  calendarCount,
  calendarLoading,
  calendarError,
  onSyncCalendars,
  agyModels,
  agyModelsLoading,
  onRefreshModels,
  onTestNotification,
  onTestIncomingCall,
  discordRpcConnected,
  discordRpcUser,
  discordRpcConnecting,
  discordRpcError,
  discordSecretInput,
  onDiscordSecretInputChange,
  discordHasSavedSecret,
  onClearDiscordSecret,
  onConnectDiscordRpc,
  onDisconnectDiscordRpc,
}: Props) {
  const [activeTab, setActiveTab] = useState<SettingsTab>('general')
  const [autostart, setAutostart] = useState(false)
  const [provider, setProvider] = useState<CalendarProvider>('google')
  const [calName, setCalName] = useState('')
  const [calUrl, setCalUrl] = useState('')
  const [calColor, setCalColor] = useState<string>(PROVIDER_META.google.color)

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

  const addCalendar = () => {
    const trimmedUrl = calUrl.trim()
    if (!trimmedUrl) return
    const meta = PROVIDER_META[provider]
    const next: LinkedCalendar = {
      id: `cal-${Date.now()}`,
      name: calName.trim() || `${meta.label} Calendar`,
      provider,
      url: trimmedUrl,
      color: calColor || meta.color,
    }
    onUpdate('calendars', [...settings.calendars, next])
    setCalName('')
    setCalUrl('')
  }

  const updateCalendarColor = (id: string, color: string) => {
    onUpdate(
      'calendars',
      settings.calendars.map((c) => (c.id === id ? { ...c, color } : c)),
    )
  }

  const removeCalendar = (id: string) => {
    onUpdate(
      'calendars',
      settings.calendars.filter((c) => c.id !== id),
    )
  }

  const isWidgetActive = (id: WidgetId) =>
    id === 'music'
      ? settings.enabledWidgets.music && settings.showMusicHud
      : settings.enabledWidgets[id]

  const enabledWidgetCount = WIDGET_TOGGLES.filter((w) => isWidgetActive(w.id)).length

  const toggleWidget = (id: WidgetId, next: boolean) => {
    if (!next && enabledWidgetCount <= 1) return
    if (id === 'music' && next && !settings.showMusicHud) {
      onUpdate('showMusicHud', true)
    }
    onUpdate('enabledWidgets', { ...settings.enabledWidgets, [id]: next })
  }

  return (
    <motion.div
      initial={{ opacity: 0, y: 14, scale: 0.97 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: 10, scale: 0.97 }}
      transition={{ type: 'spring', stiffness: 380, damping: 26 }}
      onPointerDown={(e) => e.stopPropagation()}
      className="absolute inset-0 z-20 flex flex-col bg-[#0B0C10]/97 px-4 pt-4 pb-3 backdrop-blur-2xl"
    >
      {/* Header */}
      <div className="mb-3 flex items-center justify-between">
        <div>
          <h2 className="font-display text-sm font-semibold tracking-tight text-white">Ajustes</h2>
          <p className="text-[11px] text-[#A1A6B3]">Configuración de Zenith</p>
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
      <div className="mb-3 grid grid-cols-4 gap-1 rounded-2xl border border-white/10 bg-white/[0.04] p-1">
        {SETTINGS_TABS.map((tab) => {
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
                  layoutId="settings-tab-pill"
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

      {/* Category Content */}
      <div className="nusa-scroll min-h-0 flex-1 overflow-y-auto pr-1">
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
                  <SectionLabel>Ventana y comportamiento</SectionLabel>
                  <ToggleRow
                    label="Iniciar con Windows"
                    description="Abre Zenith automáticamente al encender el PC"
                    checked={autostart}
                    onChange={(v) => void toggleAutostart(v)}
                  />
                  <ToggleRow
                    label="Minimizar al hacer clic fuera"
                    description="Se contrae automáticamente al perder el foco"
                    checked={settings.closeOnOutsideClick}
                    onChange={(v) => onUpdate('closeOnOutsideClick', v)}
                  />
                  <ToggleRow
                    label="Mantener siempre visible"
                    description="Sigue encima de apps maximizadas, vídeos y juegos"
                    checked={!settings.autoHideFullscreen}
                    onChange={(v) => onUpdate('autoHideFullscreen', !v)}
                  />
                  <ToggleRow
                    label="Desplegar al mantener el ratón (0,5 s)"
                    description="Abre el menú rápido (o el completo si no hay llamada ni música) tras 0,5 s sobre la píldora"
                    checked={settings.hoverAutoExpand}
                    onChange={(v) => onUpdate('hoverAutoExpand', v)}
                  />
                  {settings.showMusicHud && settings.enabledWidgets.music && (
                    <ToggleRow
                      label="Abrir en Música si suena algo"
                      description="Si no hay música, abre directamente en Hora"
                      checked={settings.autoOpenMusic}
                      onChange={(v) => onUpdate('autoOpenMusic', v)}
                    />
                  )}
                </div>

                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <div className="flex items-center justify-between">
                    <SectionLabel>Widgets visibles</SectionLabel>
                    <span className="font-mono-chip text-[10px] tabular-nums text-white/45">
                      {enabledWidgetCount}/{WIDGET_TOGGLES.length}
                    </span>
                  </div>
                  {WIDGET_TOGGLES.map((w) => {
                    const isActive = isWidgetActive(w.id)
                    return (
                      <ToggleRow
                        key={w.id}
                        label={w.label}
                        description={w.description}
                        checked={isActive}
                        disabled={isActive && enabledWidgetCount <= 1}
                        onChange={(v) => toggleWidget(w.id, v)}
                      />
                    )
                  })}
                  {enabledWidgetCount <= 1 && (
                    <p className="text-[10.5px] text-white/45">
                      Debe quedar al menos 1 widget activo.
                    </p>
                  )}
                </div>

                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Elementos en el HUD cerrado</SectionLabel>
                  <ToggleRow
                    label="Menú y HUD de música"
                    description="Píldora, carátula, letras y pestaña Música"
                    checked={settings.showMusicHud}
                    onChange={(v) => onUpdate('showMusicHud', v)}
                  />
                  {settings.showMusicHud && (
                    <ToggleRow
                      label="Letras sincronizadas"
                      description="Muestra el verso actual en la píldora"
                      checked={settings.hudLyrics}
                      onChange={(v) => onUpdate('hudLyrics', v)}
                    />
                  )}
                  <ToggleRow
                    label="Clima y temperatura"
                    checked={settings.showWeatherHud}
                    onChange={(v) => onUpdate('showWeatherHud', v)}
                  />
                  <ToggleRow
                    label="Batería Bluetooth y mando"
                    checked={settings.showBluetoothHud}
                    onChange={(v) => onUpdate('showBluetoothHud', v)}
                  />
                  <ToggleRow
                    label="Aviso de próximo evento"
                    description="15 min antes de un evento de tu calendario"
                    checked={settings.showUpcomingEvents}
                    onChange={(v) => onUpdate('showUpcomingEvents', v)}
                  />
                </div>

                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Reloj</SectionLabel>
                  <ToggleRow
                    label="Formato 24 horas"
                    checked={settings.use24Hour}
                    onChange={(v) => onUpdate('use24Hour', v)}
                  />
                  <ToggleRow
                    label="Mostrar segundos"
                    checked={settings.showSeconds}
                    onChange={(v) => onUpdate('showSeconds', v)}
                  />
                </div>
              </>
            )}

            {activeTab === 'glass' && (
              <>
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
                    <div className="mb-1.5 flex items-center justify-between text-xs">
                      <span className="text-white/90">Tinte ambiental de carátula</span>
                      <span className="font-mono-chip text-[11px] tabular-nums text-white/55">
                        {settings.albumTint}%
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={35}
                      step={1}
                      value={settings.albumTint}
                      onChange={(e) => onUpdate('albumTint', Number(e.target.value))}
                      className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
                    />
                  </div>

                  <div>
                    <div className="mb-2 text-xs text-white/90">Rebote gelatinoso</div>
                    <div className="grid grid-cols-3 gap-1.5 rounded-xl border border-white/10 bg-black/30 p-1">
                      {JELLY_OPTIONS.map((opt) => {
                        const active = settings.jellyPreset === opt.id
                        return (
                          <button
                            key={opt.id}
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

                <div className="optical-surface space-y-3.5 rounded-[18px] p-4">
                  <SectionLabel>Tamaño de la píldora</SectionLabel>

                  <div className="grid grid-cols-2 gap-1.5 rounded-xl border border-white/10 bg-black/30 p-1">
                    {PILL_SIZE_MODE_OPTIONS.map((opt) => {
                      const active = settings.pillSizeMode === opt.id
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => onUpdate('pillSizeMode', opt.id)}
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

                  <p className="text-[11px] leading-relaxed text-[#A1A6B3]">
                    {settings.pillSizeMode === 'auto'
                      ? 'Se adapta dinámicamente al contenido y se ensancha al reproducir música para evitar que se corte la letra (hasta 620 px).'
                      : 'Mantiene un ancho fijo para la píldora cerrada.'}
                  </p>

                  {settings.pillSizeMode === 'manual' && (
                    <div className="space-y-2.5 pt-0.5">
                      <div>
                        <div className="mb-1.5 flex items-center justify-between text-xs">
                          <span className="text-white/90">Ancho personalizado</span>
                          <span className="font-mono-chip text-[11px] tabular-nums text-white/65">
                            {settings.pillManualWidth} px
                          </span>
                        </div>
                        <input
                          type="range"
                          min={260}
                          max={620}
                          step={8}
                          value={settings.pillManualWidth}
                          onChange={(e) => onUpdate('pillManualWidth', Number(e.target.value))}
                          className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
                        />
                      </div>

                      <div className="grid grid-cols-3 gap-1.5">
                        {PILL_WIDTH_PRESETS.map((preset) => {
                          const active = Math.abs(settings.pillManualWidth - preset.width) <= 8
                          return (
                            <button
                              key={preset.label}
                              type="button"
                              onClick={() => onUpdate('pillManualWidth', preset.width)}
                              className={`cursor-pointer rounded-xl border py-1.5 text-[10.5px] font-medium transition ${
                                active
                                  ? 'border-white/30 bg-white/16 text-white'
                                  : 'border-white/10 bg-white/[0.04] text-white/60 hover:bg-white/[0.09] hover:text-white'
                              }`}
                            >
                              {preset.label} · {preset.width}px
                            </button>
                          )
                        })}
                      </div>
                    </div>
                  )}
                </div>
              </>
            )}

            {activeTab === 'integrations' && (
              <>
                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <div className="flex items-center justify-between">
                    <SectionLabel>Calendarios vinculados</SectionLabel>
                    {settings.calendars.length > 0 && (
                      <button
                        onClick={onSyncCalendars}
                        className="flex cursor-pointer items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] text-white/65 transition hover:bg-white/10 hover:text-white"
                      >
                        <RefreshCw
                          className={`h-2.5 w-2.5 ${calendarLoading ? 'animate-spin' : ''}`}
                        />
                        {calendarLoading ? 'Sincronizando...' : `${calendarCount} eventos`}
                      </button>
                    )}
                  </div>

                  <div className="grid grid-cols-3 gap-1 rounded-xl border border-white/10 bg-black/30 p-1">
                    {(['google', 'samsung', 'ical'] as CalendarProvider[]).map((p) => {
                      const active = provider === p
                      return (
                        <button
                          key={p}
                          onClick={() => {
                            setProvider(p)
                            setCalColor(PROVIDER_META[p].color)
                          }}
                          className={`cursor-pointer rounded-lg py-1 text-[11px] font-medium transition ${
                            active
                              ? 'bg-white text-[#0B0C10] shadow-sm'
                              : 'text-white/60 hover:bg-white/[0.06] hover:text-white'
                          }`}
                        >
                          {PROVIDER_META[p].label}
                        </button>
                      )
                    })}
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center gap-2">
                      <input
                        type="text"
                        value={calName}
                        onChange={(e) => setCalName(e.target.value)}
                        placeholder={`Nombre (ej. Personal ${PROVIDER_META[provider].label})`}
                        className="min-w-0 flex-1 rounded-xl border border-white/12 bg-black/35 px-2.5 py-1.5 text-xs text-white placeholder-white/30 focus:border-white/35 focus:outline-none select-text"
                      />
                    </div>

                    {/* Color swatches + custom picker */}
                    <div className="flex items-center justify-between gap-2 px-0.5 pt-0.5">
                      <div className="flex items-center gap-1.5">
                        {CALENDAR_SWATCHES.map((hex) => {
                          const selected = calColor.toLowerCase() === hex.toLowerCase()
                          return (
                            <button
                              key={hex}
                              type="button"
                              onClick={() => setCalColor(hex)}
                              className={`h-4 w-4 cursor-pointer rounded-full transition ${
                                selected
                                  ? 'scale-115 ring-2 ring-white ring-offset-1 ring-offset-[#0B0C10]'
                                  : 'opacity-70 hover:opacity-100'
                              }`}
                              style={{ backgroundColor: hex }}
                              title={hex}
                            />
                          )
                        })}
                      </div>
                      <label
                        className="flex cursor-pointer items-center gap-1 rounded-lg border border-white/12 bg-white/[0.05] px-1.5 py-0.5 text-[10px] text-white/65 transition hover:bg-white/12 hover:text-white"
                        title="Elegir color personalizado"
                      >
                        <span
                          className="h-2.5 w-2.5 rounded-full"
                          style={{ backgroundColor: calColor }}
                        />
                        <span>Otro</span>
                        <input
                          type="color"
                          value={calColor}
                          onChange={(e) => setCalColor(e.target.value)}
                          className="sr-only"
                        />
                      </label>
                    </div>

                    <div className="flex items-center gap-1.5">
                      <input
                        type="url"
                        value={calUrl}
                        onChange={(e) => setCalUrl(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') addCalendar()
                        }}
                        placeholder={PROVIDER_META[provider].placeholder}
                        className="min-w-0 flex-1 rounded-xl border border-white/12 bg-black/35 px-2.5 py-1.5 text-xs text-white placeholder-white/30 focus:border-white/35 focus:outline-none select-text"
                      />
                      <motion.button
                        whileTap={{ scale: 0.9 }}
                        onClick={addCalendar}
                        disabled={!calUrl.trim()}
                        className="flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-xl bg-white px-2.5 text-[11px] font-semibold text-[#0B0C10] transition hover:bg-white/90 disabled:opacity-35"
                      >
                        <Plus className="h-3.5 w-3.5" />
                        Añadir
                      </motion.button>
                    </div>
                  </div>

                  <p className="text-[10px] leading-relaxed text-white/40">
                    {provider === 'google'
                      ? 'Google Calendar → Configuración → Integrar calendario → "Dirección secreta en formato iCal".'
                      : provider === 'samsung'
                        ? 'Usa el enlace secreto .ics de la cuenta Google/Outlook sincronizada con Samsung Calendar.'
                        : 'Compatible con cualquier feed .ics o webcal://.'}
                  </p>

                  {calendarError && (
                    <div className="rounded-lg border border-red-400/25 bg-red-500/10 px-2.5 py-1.5 text-[10.5px] text-red-200">
                      {calendarError}
                    </div>
                  )}

                  {settings.calendars.length > 0 && (
                    <div className="space-y-1.5 pt-1">
                      {settings.calendars.map((c) => (
                        <div
                          key={c.id}
                          className="flex items-center justify-between gap-2 rounded-xl border border-white/10 bg-black/25 px-2.5 py-1.5"
                        >
                          <div className="flex min-w-0 items-center gap-2">
                            <label
                              className="relative flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded-full ring-1 ring-white/25 transition hover:scale-115"
                              style={{ backgroundColor: c.color }}
                              title="Cambiar color del calendario"
                            >
                              <input
                                type="color"
                                value={c.color}
                                onChange={(e) => updateCalendarColor(c.id, e.target.value)}
                                className="sr-only"
                              />
                            </label>
                            <span className="truncate text-xs font-medium text-white/90">
                              {c.name}
                            </span>
                            <span className="font-mono-chip shrink-0 text-[9.5px] uppercase text-white/40">
                              {c.provider}
                            </span>
                          </div>
                          <button
                            onClick={() => removeCalendar(c.id)}
                            className="cursor-pointer rounded-md p-1 text-white/40 transition hover:bg-white/10 hover:text-red-300"
                            title="Eliminar calendario"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                <div className="optical-surface space-y-3 rounded-[18px] p-3.5">
                  <SectionLabel>Clima y Antigravity</SectionLabel>

                  <div>
                    <label className="mb-1 block text-xs text-white/90">
                      Ciudad para el clima{' '}
                      <span className="text-[10px] text-white/40">(vacío = automática)</span>
                    </label>
                    <input
                      type="text"
                      value={settings.weatherCity}
                      onChange={(e) => onUpdate('weatherCity', e.target.value)}
                      placeholder="Ej. Madrid, Barcelona, Valencia..."
                      className="w-full rounded-xl border border-white/12 bg-black/35 px-3 py-1.5 text-xs text-white placeholder-white/30 focus:border-white/35 focus:outline-none select-text"
                    />
                  </div>

                  <div>
                    <div className="mb-1.5 flex items-center justify-between">
                      <label className="text-xs text-white/90">Modelo de Antigravity</label>
                      <button
                        onClick={onRefreshModels}
                        className="flex cursor-pointer items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] text-white/55 transition hover:bg-white/10 hover:text-white"
                      >
                        <RefreshCw
                          className={`h-2.5 w-2.5 ${agyModelsLoading ? 'animate-spin' : ''}`}
                        />
                        {agyModelsLoading ? 'Cargando...' : 'Actualizar'}
                      </button>
                    </div>
                    <select
                      value={settings.agyModel}
                      onChange={(e) => onUpdate('agyModel', e.target.value)}
                      className="w-full cursor-pointer rounded-xl border border-white/12 bg-[#111319] px-3 py-1.5 text-xs text-white focus:border-white/35 focus:outline-none"
                    >
                      <option value="">Predeterminado (CLI)</option>
                      {agyModels.map((m) => (
                        <option key={m.id} value={m.label}>
                          {m.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
              </>
            )}

            {activeTab === 'alerts' && (
              <>
                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Notificaciones de Windows</SectionLabel>
                  <ToggleRow
                    label="Mostrar notificaciones en el HUD"
                    description="Despliega avisos con avatar y abre la app al pulsar"
                    checked={settings.showNotifications}
                    onChange={(v) => onUpdate('showNotifications', v)}
                  />
                  {settings.showNotifications && (
                    <>
                      <ToggleRow
                        label="Sonido al recibir notificación"
                        description="Reproduce un tono sutil incluso en No molestar"
                        checked={settings.notificationSound}
                        onChange={(v) => onUpdate('notificationSound', v)}
                      />

                      {settings.notificationSound && (
                        <div className="space-y-2.5 pt-0.5">
                          <div className="grid grid-cols-3 gap-1.5 rounded-xl border border-white/10 bg-black/30 p-1">
                            {SOUND_OPTIONS.map((opt) => {
                              const active = settings.notificationSoundPreset === opt.id
                              return (
                                <button
                                  key={opt.id}
                                  type="button"
                                  onClick={() => {
                                    onUpdate('notificationSoundPreset', opt.id)
                                    playNotificationSound(opt.id, settings.notificationSoundVolume)
                                  }}
                                  className={`cursor-pointer rounded-lg py-1 text-[11px] font-medium transition ${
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

                          <div>
                            <div className="mb-1 flex items-center justify-between text-[11px]">
                              <span className="text-white/75">Volumen del aviso</span>
                              <span className="font-mono-chip tabular-nums text-white/50">
                                {settings.notificationSoundVolume}%
                              </span>
                            </div>
                            <input
                              type="range"
                              min={10}
                              max={100}
                              step={5}
                              value={settings.notificationSoundVolume}
                              onChange={(e) =>
                                onUpdate('notificationSoundVolume', Number(e.target.value))
                              }
                              onMouseUp={() =>
                                playNotificationSound(
                                  settings.notificationSoundPreset,
                                  settings.notificationSoundVolume,
                                )
                              }
                              className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
                            />
                          </div>
                        </div>
                      )}

                      <button
                        onClick={onTestNotification}
                        className="cursor-pointer rounded-lg border border-white/12 bg-white/[0.06] px-2.5 py-1 text-[10.5px] font-medium text-white/75 transition hover:bg-white/14 hover:text-white"
                      >
                        Probar notificación en el HUD
                      </button>
                    </>
                  )}
                </div>

                <div className="optical-surface space-y-2.5 rounded-[18px] p-3.5">
                  <SectionLabel>Llamadas, Discord y Música</SectionLabel>
                  <ToggleRow
                    label="Menú de llamadas (otras apps)"
                    description="WhatsApp, Teams, Zoom, Slack y navegador"
                    checked={settings.showCallHud}
                    onChange={(v) => onUpdate('showCallHud', v)}
                  />
                  <ToggleRow
                    label="Menú de Discord / Vesktop"
                    description="Canales de voz, avatares y controles de Discord"
                    checked={settings.showDiscordCallHud}
                    onChange={(v) => onUpdate('showDiscordCallHud', v)}
                  />
                  <ToggleRow
                    label="Menú y HUD de música"
                    description="Píldora de música, letras y pestaña Música"
                    checked={settings.showMusicHud}
                    onChange={(v) => onUpdate('showMusicHud', v)}
                  />

                  {(settings.showCallHud || settings.showDiscordCallHud) && (
                    <div className="pt-0.5">
                      <button
                        type="button"
                        onClick={onTestIncomingCall}
                        className="cursor-pointer rounded-lg border border-white/12 bg-white/[0.06] px-2.5 py-1 text-[10.5px] font-medium text-white/75 transition hover:bg-white/14 hover:text-white"
                      >
                        Probar llamada entrante
                      </button>
                    </div>
                  )}

                  {(settings.showCallHud || settings.showDiscordCallHud) && settings.showMusicHud && (
                    <div className="space-y-1.5 border-t border-white/10 pt-2.5">
                      <div>
                        <div className="text-xs font-medium text-white/90">
                          Prioridad si hay conflicto
                        </div>
                        <div className="text-[10.5px] text-white/45">
                          Qué se muestra y qué menú rápido se abre si hay llamada y música a la vez
                        </div>
                      </div>
                      <div className="grid grid-cols-2 gap-1.5 rounded-xl border border-white/10 bg-black/30 p-1">
                        {PRIORITY_OPTIONS.map((opt) => {
                          const active = settings.hudConflictPriority === opt.id
                          return (
                            <button
                              key={opt.id}
                              type="button"
                              onClick={() => onUpdate('hudConflictPriority', opt.id)}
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
                  )}

                  {settings.showDiscordCallHud && (
                    <div className="space-y-2.5 border-t border-white/10 pt-2.5">
                      <ToggleRow
                        label="Discord RPC (avatares y mute nativo)"
                        description="Se reconecta solo al iniciar tras la primera autorización"
                        checked={settings.discordRpcEnabled}
                        onChange={(v) => onUpdate('discordRpcEnabled', v)}
                      />

                      {settings.discordRpcEnabled && (
                        <div className="space-y-2 pt-1">
                          <input
                            type="text"
                            value={settings.discordClientId}
                            onChange={(e) => onUpdate('discordClientId', e.target.value)}
                            placeholder="Discord Client ID"
                            className="w-full rounded-xl border border-white/12 bg-black/35 px-2.5 py-1.5 font-mono-chip text-[11px] text-white placeholder-white/30 focus:border-white/35 focus:outline-none select-text"
                          />
                          <input
                            type="password"
                            value={discordSecretInput}
                            onChange={(e) => onDiscordSecretInputChange(e.target.value)}
                            placeholder={
                              discordHasSavedSecret
                                ? 'Client Secret guardado cifrado (DPAPI) — escribe para cambiar'
                                : 'Discord Client Secret'
                            }
                            className="w-full rounded-xl border border-white/12 bg-black/35 px-2.5 py-1.5 font-mono-chip text-[11px] text-white placeholder-white/30 focus:border-white/35 focus:outline-none select-text"
                          />

                          <div className="flex items-center justify-between gap-2 pt-0.5">
                            <div className="flex items-center gap-1.5 text-[11px]">
                              <span
                                className={`h-2 w-2 rounded-full ${
                                  discordRpcConnected
                                    ? 'bg-[#34D399] shadow-[0_0_8px_rgba(52,211,153,0.8)]'
                                    : 'bg-white/25'
                                }`}
                              />
                              <span className="text-white/75">
                                {discordRpcConnected
                                  ? `Conectado (${discordRpcUser ?? 'Discord'})`
                                  : 'Desconectado'}
                              </span>
                            </div>

                            <div className="flex items-center gap-1.5">
                              {discordHasSavedSecret && !discordRpcConnected && (
                                <button
                                  type="button"
                                  disabled={discordRpcConnecting}
                                  onClick={onClearDiscordSecret}
                                  className="cursor-pointer rounded-xl border border-white/15 bg-white/[0.06] px-2.5 py-1 text-[10.5px] font-medium text-white/70 transition hover:bg-white/[0.12] hover:text-white disabled:opacity-35"
                                >
                                  Borrar secreto
                                </button>
                              )}

                              {discordRpcConnected ? (
                                <button
                                  type="button"
                                  onClick={onDisconnectDiscordRpc}
                                  className="cursor-pointer rounded-xl border border-red-400/30 bg-red-500/15 px-3 py-1 text-[11px] font-medium text-red-200 transition hover:bg-red-500/25"
                                >
                                  Desconectar
                                </button>
                              ) : (
                                <button
                                  type="button"
                                  disabled={
                                    discordRpcConnecting ||
                                    !settings.discordClientId.trim() ||
                                    (!discordSecretInput.trim() && !discordHasSavedSecret)
                                  }
                                  onClick={onConnectDiscordRpc}
                                  className="cursor-pointer rounded-xl bg-white px-3 py-1 text-[11px] font-semibold text-[#0B0C10] transition hover:bg-white/90 disabled:opacity-35"
                                >
                                  {discordRpcConnecting ? 'Autorizando...' : 'Conectar'}
                                </button>
                              )}
                            </div>
                          </div>

                          {discordRpcError && (
                            <div className="rounded-lg border border-red-400/25 bg-red-500/10 px-2.5 py-1.5 text-[10.5px] leading-snug text-red-200">
                              {discordRpcError}
                            </div>
                          )}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              </>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </motion.div>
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
  disabled = false,
  onChange,
}: {
  label: string
  description?: string
  checked: boolean
  disabled?: boolean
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
        disabled={disabled}
        onClick={() => {
          if (!disabled) onChange(!checked)
        }}
        className={`relative h-5 w-9 shrink-0 rounded-full border transition-colors ${
          disabled ? 'cursor-not-allowed opacity-45' : 'cursor-pointer'
        } ${checked ? 'border-white/30 bg-white' : 'border-white/15 bg-white/10'}`}
      >
        <motion.span
          animate={{ x: checked ? 17 : 2 }}
          transition={{ type: 'spring', stiffness: 500, damping: 28 }}
          className={`block h-3.5 w-3.5 rounded-full ${
            checked ? 'bg-[#0B0C10]' : 'bg-white/75'
          }`}
        />
      </button>
    </div>
  )
}
