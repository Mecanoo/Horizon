import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import {
  animate,
  AnimatePresence,
  motion,
  type MotionValue,
  type PanInfo,
  useMotionValue,
  useTransform,
} from 'framer-motion'
import {
  Bell,
  Bluetooth,
  CalendarClock,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Gamepad2,
  HeadphoneOff,
  Headphones,
  Keyboard,
  Mic,
  MicOff,
  Mouse,
  Music2,
  Phone,
  Settings,
  Sparkles,
  Speaker,
  Video,
  VideoOff,
  X,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { AntigravityChatTab } from './components/AntigravityChatTab'
import { ClockCalendarTab } from './components/ClockCalendarTab'
import { type MediaState, MusicLyricsTab } from './components/MusicLyricsTab'
import { type NotificationItem, NotificationsTab } from './components/NotificationsTab'
import { type AgyModel, SettingsOverlay } from './components/SettingsOverlay'
import {
  SystemWeatherTab,
  type WeatherData,
  WeatherIcon,
} from './components/SystemWeatherTab'
import { useCalendarEvents } from './hooks/useCalendarEvents'
import { useLyrics } from './hooks/useLyrics'
import { type JellyPreset, useSettings } from './hooks/useSettings'
import { playNotificationSound } from './utils/sound'

type PageId = 'clock' | 'music' | 'chat' | 'system' | 'notifications'

const PAGES: { id: PageId; label: string }[] = [
  { id: 'clock', label: 'Hora' },
  { id: 'music', label: 'Música' },
  { id: 'chat', label: 'Antigravity' },
  { id: 'system', label: 'Sistema & Clima' },
  { id: 'notifications', label: 'Notificaciones' },
]

const NOTIF_DISMISSED_KEY = 'zenith.notifDismissed.v1'

function loadDismissedNotifIds(): Set<number> {
  try {
    const raw = localStorage.getItem(NOTIF_DISMISSED_KEY)
    if (!raw) return new Set()
    const arr = JSON.parse(raw)
    return Array.isArray(arr) ? new Set(arr.filter((x) => typeof x === 'number')) : new Set()
  } catch {
    return new Set()
  }
}

function saveDismissedNotifIds(ids: Set<number>) {
  try {
    const trimmed = Array.from(ids).slice(-200)
    localStorage.setItem(NOTIF_DISMISSED_KEY, JSON.stringify(trimmed))
  } catch {
    // Ignore storage errors
  }
}

const PILL_W_IDLE = 272
const PILL_W_CALL_AVATARS = 336
const PILL_W_LYRICS = 438
const PILL_W_NOTIF = 406
const PILL_W_CALL_PANEL = 398
const PILL_H = 38
const NOTIF_H = 76
const CALL_PANEL_H = 124
const CALL_PANEL_AVATARS_H = 164
const CARD_W = 516
const CARD_H = 456

interface DiscordParticipant {
  id: string
  username: string
  avatar_url: string
  muted: boolean
  deafened: boolean
}

interface DiscordVoiceState {
  connected: boolean
  channel_name: string | null
  participants: DiscordParticipant[]
  self_mute: boolean
  self_deaf: boolean
}

const EMPTY_DISCORD_VOICE: DiscordVoiceState = {
  connected: false,
  channel_name: null,
  participants: [],
  self_mute: false,
  self_deaf: false,
}

interface WindowsNotification {
  id: number
  app: string
  app_id?: string
  title: string
  body: string
  icon?: string | null
  timestamp_ms?: number
}

interface BluetoothDevice {
  name: string
  battery: number | null
  kind: 'earbuds' | 'headphones' | 'mouse' | 'keyboard' | 'gamepad' | 'speaker' | 'generic'
}

function getBatteryColor(level: number): string {
  if (level <= 15) return '#F87171'
  if (level <= 30) return '#FBBF24'
  return '#34D399'
}

function BluetoothKindIcon({
  kind,
  className,
}: {
  kind: BluetoothDevice['kind']
  className?: string
}) {
  if (kind === 'earbuds' || kind === 'headphones') return <Headphones className={className} />
  if (kind === 'mouse') return <Mouse className={className} />
  if (kind === 'keyboard') return <Keyboard className={className} />
  if (kind === 'gamepad') return <Gamepad2 className={className} />
  if (kind === 'speaker') return <Speaker className={className} />
  return <Bluetooth className={className} />
}

interface CallState {
  active: boolean
  app: string
  started_at_ms: number
  camera_active: boolean
  mic_muted: boolean
  speaker_muted: boolean
}

const EMPTY_CALL: CallState = {
  active: false,
  app: '',
  started_at_ms: 0,
  camera_active: false,
  mic_muted: false,
  speaker_muted: false,
}

function formatCallDuration(startedAtMs: number, nowMs: number): string {
  if (!startedAtMs || nowMs <= startedAtMs) return '00:00'
  const totalSecs = Math.floor((nowMs - startedAtMs) / 1000)
  const h = Math.floor(totalSecs / 3600)
  const m = Math.floor((totalSecs % 3600) / 60)
  const s = totalSecs % 60
  if (h > 0) {
    return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

function getAppAccent(app: string): string {
  const lower = app.toLowerCase()
  if (lower.includes('whatsapp')) return '#25D366'
  if (lower.includes('discord') || lower.includes('vesktop')) return '#5865F2'
  if (lower.includes('telegram')) return '#2AABEE'
  if (lower.includes('spotify')) return '#1DB954'
  if (lower.includes('slack')) return '#E01E5A'
  if (lower.includes('teams')) return '#6264A7'
  if (lower.includes('steam')) return '#66C0F4'
  return '#34D399'
}

function AppBrandGlyph({ app, className }: { app: string; className?: string }) {
  const lower = app.toLowerCase()
  if (lower.includes('discord') || lower.includes('vesktop')) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className}>
        <path d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
      </svg>
    )
  }
  if (lower.includes('whatsapp')) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className}>
        <path d="M12.031 2C6.504 2 2.01 6.494 2.01 12.02c0 1.766.462 3.49 1.338 5.01L2 22l5.095-1.336a9.97 9.97 0 0 0 4.936 1.298h.004c5.526 0 10.02-4.494 10.02-10.02C22.055 6.416 17.558 2 12.031 2zm5.815 14.17c-.246.693-1.44 1.324-1.992 1.404-.508.074-1.168.105-1.884-.122-.434-.138-.99-.322-1.703-.63-2.996-1.293-4.953-4.307-5.102-4.506-.15-.198-1.218-1.62-1.218-3.09 0-1.472.771-2.195 1.044-2.494.274-.299.597-.374.796-.374.199 0 .398.002.573.01.184.009.43-.07.673.514.249.598.847 2.069.921 2.219.075.15.125.324.025.523-.1.199-.15.324-.299.498-.15.175-.315.39-.449.524-.15.149-.306.311-.131.61.174.299.776 1.28 1.667 2.075 1.145 1.021 2.11 1.338 2.409 1.487.299.15.473.125.648-.075.174-.199.747-.872.946-1.171.199-.299.398-.249.672-.149.274.1 1.744.822 2.043.972.299.15.498.224.573.349.075.125.075.723-.172 1.416z" />
      </svg>
    )
  }
  return <Bell className={className} />
}
const STAGE_W = CARD_W - 32
const PAGE_GAP = 18
const STRIDE = STAGE_W + PAGE_GAP

const EMPTY_MEDIA: MediaState = {
  has_session: false,
  title: '',
  artist: '',
  album: '',
  is_playing: false,
  position_secs: 0,
  duration_secs: 0,
  thumbnail: null,
}

function getJellyTransition(preset: JellyPreset) {
  if (preset === 'suave') {
    return {
      width: { type: 'spring' as const, stiffness: 360, damping: 28, mass: 0.9 },
      height: { type: 'spring' as const, stiffness: 320, damping: 26, mass: 0.9 },
      y: { type: 'spring' as const, stiffness: 340, damping: 28, mass: 0.85 },
      opacity: { duration: 0.16 },
      borderBottomLeftRadius: { type: 'spring' as const, stiffness: 300, damping: 26 },
      borderBottomRightRadius: { type: 'spring' as const, stiffness: 300, damping: 26 },
    }
  }
  if (preset === 'extremo') {
    return {
      width: { type: 'spring' as const, stiffness: 340, damping: 9.5, mass: 0.95 },
      height: { type: 'spring' as const, stiffness: 220, damping: 8.5, mass: 1 },
      y: { type: 'spring' as const, stiffness: 300, damping: 18, mass: 0.9 },
      opacity: { duration: 0.15 },
      borderBottomLeftRadius: { type: 'spring' as const, stiffness: 240, damping: 12 },
      borderBottomRightRadius: { type: 'spring' as const, stiffness: 240, damping: 12 },
    }
  }
  return {
    width: { type: 'spring' as const, stiffness: 320, damping: 14, mass: 0.9 },
    height: { type: 'spring' as const, stiffness: 235, damping: 12, mass: 0.95 },
    y: { type: 'spring' as const, stiffness: 320, damping: 22, mass: 0.88 },
    opacity: { duration: 0.16 },
    borderBottomLeftRadius: { type: 'spring' as const, stiffness: 260, damping: 16 },
    borderBottomRightRadius: { type: 'spring' as const, stiffness: 260, damping: 16 },
  }
}

const PAGE_SPRING = {
  type: 'spring' as const,
  stiffness: 290,
  damping: 23,
  mass: 0.85,
}

function PageSlide({
  index,
  trackX,
  children,
}: {
  index: number
  trackX: MotionValue<number>
  children: React.ReactNode
}) {
  const center = -index * STRIDE
  const inputRange = [center - STRIDE, center, center + STRIDE]

  const scale = useTransform(trackX, inputRange, [0.89, 1, 0.89])
  const opacity = useTransform(trackX, inputRange, [0.35, 1, 0.35])
  const rotateY = useTransform(trackX, inputRange, [12, 0, -12])

  return (
    <motion.div
      style={{
        width: STAGE_W,
        scale,
        opacity,
        rotateY,
        transformPerspective: 900,
      }}
      className="h-full shrink-0"
    >
      {children}
    </motion.div>
  )
}

export function App() {
  const { settings, updateSetting, resetSettings } = useSettings()
  const [expanded, setExpanded] = useState(false)
  const [carouselVisible, setCarouselVisible] = useState(false)
  const [hudVisible, setHudVisible] = useState(true)
  const [callPanelOpen, setCallPanelOpen] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [pageIndex, setPageIndex] = useState(0)
  const [agyStreaming, setAgyStreaming] = useState(false)
  const [activeNotif, setActiveNotif] = useState<WindowsNotification | null>(null)
  const [notifHistory, setNotifHistory] = useState<NotificationItem[]>([])
  const [notifHistoryLoading, setNotifHistoryLoading] = useState(false)
  const dismissedNotifIdsRef = useRef<Set<number>>(loadDismissedNotifIds())
  const viewingNotifTabRef = useRef(false)
  const [callState, setCallState] = useState<CallState>(EMPTY_CALL)
  const [btDevices, setBtDevices] = useState<BluetoothDevice[]>([])
  const [weather, setWeather] = useState<WeatherData | null>(null)
  const [weatherLoading, setWeatherLoading] = useState(false)
  const [weatherError, setWeatherError] = useState<string | null>(null)
  const [discordVoice, setDiscordVoice] = useState<DiscordVoiceState>(EMPTY_DISCORD_VOICE)
  const [discordRpcUser, setDiscordRpcUser] = useState<string | null>(null)
  const [discordRpcConnecting, setDiscordRpcConnecting] = useState(false)
  const [discordRpcError, setDiscordRpcError] = useState<string | null>(null)
  const [agyModels, setAgyModels] = useState<AgyModel[]>([])
  const [agyModelsLoading, setAgyModelsLoading] = useState(false)
  const [hoveredDot, setHoveredDot] = useState<number | null>(null)
  const [now, setNow] = useState(() => new Date())
  const [media, setMedia] = useState<MediaState>(EMPTY_MEDIA)
  const [smoothPos, setSmoothPos] = useState(0)
  const lastSyncRef = useRef<{ pos: number; at: number; trackKey: string; playing: boolean }>({
    pos: 0,
    at: Date.now(),
    trackKey: '',
    playing: false,
  })
  const hitTimerRef = useRef<number | null>(null)
  const notifTimerRef = useRef<number | null>(null)
  const wheelLockRef = useRef<number>(0)
  const expandedAtRef = useRef<number>(0)
  const captureGuardRef = useRef<boolean>(false)
  const cardRef = useRef<HTMLDivElement | null>(null)
  const trackX = useMotionValue(0)

  const jellyTransition = useMemo(
    () => getJellyTransition(settings.jellyPreset),
    [settings.jellyPreset],
  )

  const lyricsState = useLyrics(media.has_session, media.artist, media.title, smoothPos)
  const calendarState = useCalendarEvents(settings.calendars)
  // Detect upcoming calendar event within the next 15 minutes (or started <= 5 min ago)
  const upcomingEvent = useMemo(() => {
    if (!settings.showUpcomingEvents || calendarState.events.length === 0) return null
    const todayKey = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(
      now.getDate(),
    ).padStart(2, '0')}`
    const nowMins = now.getHours() * 60 + now.getMinutes()

    let best: { title: string; minsUntil: number; color: string } | null = null
    for (const ev of calendarState.events) {
      if (ev.date !== todayKey || ev.all_day || !ev.start_time) continue
      const [hh, mm] = ev.start_time.split(':').map(Number)
      if (Number.isNaN(hh) || Number.isNaN(mm)) continue
      const diff = hh * 60 + mm - nowMins
      if (diff >= -5 && diff <= 15) {
        if (!best || diff < best.minsUntil) {
          best = { title: ev.title, minsUntil: diff, color: ev.color }
        }
      }
    }
    return best
  }, [settings.showUpcomingEvents, calendarState.events, now])

  const hasDiscordAvatars =
    discordVoice.connected && discordVoice.participants.length > 0
  const isCallActive = settings.showCallHud && (callState.active || hasDiscordAvatars)
  const showCallPanel = !expanded && callPanelOpen && isCallActive
  const showNotifBanner = !expanded && !showCallPanel && Boolean(activeNotif)
  const showHudLyrics =
    settings.hudLyrics &&
    !isCallActive &&
    media.has_session &&
    media.is_playing &&
    Boolean(lyricsState.currentLine)
  const visibleBtDevices = settings.showBluetoothHud ? btDevices.slice(0, 2) : []
  const showHudWeather = settings.showWeatherHud && Boolean(weather)
  const unreadNotifCount = useMemo(
    () => notifHistory.reduce((acc, n) => acc + (n.unread ? 1 : 0), 0),
    [notifHistory],
  )
  const btExtraW =
    (visibleBtDevices.length > 0 ? visibleBtDevices.length * 56 + 10 : 0) +
    (showHudWeather ? 46 : 0) +
    (unreadNotifCount > 0 ? 44 : 0)

  const baseCollapsedW = showCallPanel
    ? PILL_W_CALL_PANEL
    : showNotifBanner
      ? PILL_W_NOTIF
      : hasDiscordAvatars && isCallActive
        ? PILL_W_CALL_AVATARS
        : upcomingEvent && !isCallActive && !agyStreaming
          ? 360
          : showHudLyrics
            ? PILL_W_LYRICS
            : PILL_W_IDLE
  const collapsedW =
    showCallPanel || showNotifBanner ? baseCollapsedW : Math.min(480, baseCollapsedW + btExtraW)
  const collapsedH = showCallPanel
    ? hasDiscordAvatars
      ? CALL_PANEL_AVATARS_H
      : CALL_PANEL_H
    : showNotifBanner
      ? NOTIF_H
      : PILL_H

  const loadWeather = useCallback(async () => {
    setWeatherLoading(true)
    setWeatherError(null)
    try {
      const data = await invoke<WeatherData>('get_weather', {
        city: settings.weatherCity.trim() ? settings.weatherCity.trim() : null,
      })
      setWeather(data)
    } catch (err) {
      setWeatherError(String(err))
    } finally {
      setWeatherLoading(false)
    }
  }, [settings.weatherCity])

  useEffect(() => {
    const startTimer = window.setTimeout(() => void loadWeather(), 1800)
    const id = setInterval(() => void loadWeather(), 15 * 60 * 1000)
    return () => {
      window.clearTimeout(startTimer)
      clearInterval(id)
    }
  }, [loadWeather])

  // Poll connected Bluetooth devices with battery level every 5s (deferred after initial paint)
  useEffect(() => {
    if (!settings.showBluetoothHud) {
      setBtDevices([])
      return
    }
    let active = true
    const pollBt = async () => {
      try {
        const list = await invoke<BluetoothDevice[]>('get_bluetooth_devices')
        if (active) setBtDevices(list)
      } catch {
        // Ignore
      }
    }
    const startTimer = window.setTimeout(() => void pollBt(), 1500)
    const id = setInterval(() => void pollBt(), 5000)
    return () => {
      active = false
      window.clearTimeout(startTimer)
      clearInterval(id)
    }
  }, [settings.showBluetoothHud])

  const handleConnectDiscordRpc = useCallback(async () => {
    setDiscordRpcConnecting(true)
    setDiscordRpcError(null)
    try {
      const res = await invoke<{ username: string; access_token: string }>(
        'connect_discord_rpc',
        {
          clientId: settings.discordClientId,
          clientSecret: settings.discordClientSecret,
        },
      )
      setDiscordRpcUser(res.username)
      updateSetting('discordAccessToken', res.access_token)
      setDiscordVoice((prev) => ({ ...prev, connected: true }))
    } catch (err) {
      setDiscordRpcError(String(err))
    } finally {
      setDiscordRpcConnecting(false)
    }
  }, [settings.discordClientId, settings.discordClientSecret, updateSetting])

  const handleDisconnectDiscordRpc = useCallback(async () => {
    await invoke('disconnect_discord_rpc').catch(() => {})
    setDiscordRpcUser(null)
    updateSetting('discordAccessToken', '')
    setDiscordVoice(EMPTY_DISCORD_VOICE)
    setDiscordRpcError(null)
  }, [updateSetting])

  // Auto-reconnect silently on startup if we have a saved Discord token
  useEffect(() => {
    if (
      !settings.discordRpcEnabled ||
      !settings.discordClientId.trim() ||
      !settings.discordAccessToken.trim() ||
      discordVoice.connected
    ) {
      return
    }
    let cancelled = false
    const tryReconnect = async () => {
      try {
        const user = await invoke<string>('reconnect_discord_rpc', {
          clientId: settings.discordClientId,
          accessToken: settings.discordAccessToken,
        })
        if (cancelled) return
        setDiscordRpcUser(user)
        setDiscordVoice((prev) => ({ ...prev, connected: true }))
      } catch {
        // Discord Desktop may not be open yet; keep silent
      }
    }
    const startTimer = window.setTimeout(() => void tryReconnect(), 2500)
    return () => {
      cancelled = true
      window.clearTimeout(startTimer)
    }
  }, [
    settings.discordRpcEnabled,
    settings.discordClientId,
    settings.discordAccessToken,
    discordVoice.connected,
  ])

  // Poll Discord RPC voice participants when connected
  useEffect(() => {
    if (!discordVoice.connected) return
    let active = true
    const pollVoice = async () => {
      try {
        const vs = await invoke<DiscordVoiceState>('get_discord_voice_state')
        if (!active) return
        setDiscordVoice(vs)
        if (!vs.connected) {
          setDiscordRpcUser(null)
        }
      } catch {
        // Ignore
      }
    }
    void pollVoice()
    const id = setInterval(() => void pollVoice(), 2000)
    return () => {
      active = false
      clearInterval(id)
    }
  }, [discordVoice.connected])

  // Poll active microphone/camera call state
  useEffect(() => {
    if (!settings.showCallHud) {
      setCallState(EMPTY_CALL)
      setCallPanelOpen(false)
      void invoke('set_call_panel_visible', { visible: false }).catch(() => {})
      return
    }
    let active = true
    const pollCall = async () => {
      try {
        const st = await invoke<CallState>('get_call_state')
        if (!active) return
        setCallState(st)
        if (!st.active) {
          setCallPanelOpen(false)
          void invoke('set_call_panel_visible', { visible: false }).catch(() => {})
        }
      } catch {
        // Ignore transient errors
      }
    }
    const startTimer = window.setTimeout(() => void pollCall(), 1000)
    const id = setInterval(() => void pollCall(), 1500)
    return () => {
      active = false
      window.clearTimeout(startTimer)
      clearInterval(id)
    }
  }, [settings.showCallHud])

  const setCallPanel = useCallback((open: boolean) => {
    if (open) {
      expandedAtRef.current = Date.now()
    }
    setCallPanelOpen(open)
    void invoke('set_call_panel_visible', { visible: open }).catch(() => {})
  }, [])

  const effectiveMicMuted = hasDiscordAvatars
    ? discordVoice.self_mute || discordVoice.self_deaf
    : callState.mic_muted
  const effectiveDeafened = hasDiscordAvatars ? discordVoice.self_deaf : callState.speaker_muted

  const handleToggleMic = async (e: React.MouseEvent) => {
    e.stopPropagation()
    try {
      if (hasDiscordAvatars) {
        const [newMute, newDeaf] = await invoke<[boolean, boolean]>('discord_toggle_mute')
        setDiscordVoice((prev) => ({ ...prev, self_mute: newMute, self_deaf: newDeaf }))
      } else {
        const muted = await invoke<boolean>('toggle_mic_mute')
        setCallState((prev) => ({ ...prev, mic_muted: muted }))
      }
    } catch {
      // Ignore
    }
  }

  const handleToggleDeafen = async (e: React.MouseEvent) => {
    e.stopPropagation()
    try {
      if (hasDiscordAvatars) {
        const [newMute, newDeaf] = await invoke<[boolean, boolean]>('discord_toggle_deafen')
        setDiscordVoice((prev) => ({ ...prev, self_mute: newMute, self_deaf: newDeaf }))
      } else {
        const [spkMuted, micMuted] = await invoke<[boolean, boolean]>('toggle_deafen')
        setCallState((prev) => ({ ...prev, speaker_muted: spkMuted, mic_muted: micMuted }))
      }
    } catch {
      // Ignore
    }
  }

  const handleFocusCall = async (e: React.MouseEvent) => {
    e.stopPropagation()
    if (!callState.app) return
    try {
      await invoke('focus_call_window', { appName: callState.app })
      setCallPanel(false)
    } catch {
      // Ignore
    }
  }

  const dismissNotification = useCallback(() => {
    if (notifTimerRef.current) {
      window.clearTimeout(notifTimerRef.current)
      notifTimerRef.current = null
    }
    setActiveNotif(null)
    void invoke('set_notification_banner_visible', { visible: false }).catch(() => {})
  }, [])

  const loadNotificationHistory = useCallback(async () => {
    setNotifHistoryLoading(true)
    try {
      const items = await invoke<WindowsNotification[]>('get_notification_history', { limit: 45 })
      const dismissed = dismissedNotifIdsRef.current
      setNotifHistory((prev) => {
        const unreadById = new Map(prev.map((n) => [n.id, Boolean(n.unread)]))
        const byId = new Map<number, NotificationItem>()
        for (const n of prev) {
          if (!dismissed.has(n.id)) {
            byId.set(n.id, n)
          }
        }
        for (const raw of items) {
          if (dismissed.has(raw.id)) continue
          byId.set(raw.id, {
            id: raw.id,
            app: raw.app,
            app_id: raw.app_id,
            title: raw.title,
            body: raw.body,
            icon: raw.icon,
            timestamp_ms: raw.timestamp_ms ?? Date.now(),
            unread: unreadById.get(raw.id) ?? false,
          })
        }
        return Array.from(byId.values())
          .sort((a, b) => b.timestamp_ms - a.timestamp_ms || b.id - a.id)
          .slice(0, 60)
      })
    } catch {
      // Ignore
    } finally {
      setNotifHistoryLoading(false)
    }
  }, [])

  useEffect(() => {
    const startTimer = window.setTimeout(() => void loadNotificationHistory(), 1200)
    return () => window.clearTimeout(startTimer)
  }, [loadNotificationHistory])

  useEffect(() => {
    const unlistenPromise = listen<boolean>('overlay-visible', (ev) => {
      setHudVisible(ev.payload)
    })
    return () => {
      void unlistenPromise.then((u) => u())
    }
  }, [])

  useEffect(() => {
    const viewing = expanded && pageIndex === 4
    viewingNotifTabRef.current = viewing
    if (viewing) {
      setNotifHistory((prev) =>
        prev.some((n) => n.unread) ? prev.map((n) => (n.unread ? { ...n, unread: false } : n)) : prev,
      )
    }
  }, [expanded, pageIndex])

  const handleDismissHistoryItem = useCallback((id: number) => {
    dismissedNotifIdsRef.current.add(id)
    saveDismissedNotifIds(dismissedNotifIdsRef.current)
    setNotifHistory((prev) => prev.filter((n) => n.id !== id))
  }, [])

  const handleClearHistory = useCallback(() => {
    setNotifHistory((prev) => {
      for (const n of prev) {
        dismissedNotifIdsRef.current.add(n.id)
      }
      saveDismissedNotifIds(dismissedNotifIdsRef.current)
      return []
    })
  }, [])

  // Listen to Windows toast notifications
  useEffect(() => {
    if (!settings.showNotifications) {
      dismissNotification()
      return
    }

    const unlistenPromise = listen<WindowsNotification>('windows-notification', (event) => {
      const incoming = event.payload
      const entry: NotificationItem = {
        id: incoming.id,
        app: incoming.app,
        app_id: incoming.app_id,
        title: incoming.title,
        body: incoming.body,
        icon: incoming.icon,
        timestamp_ms: incoming.timestamp_ms ?? Date.now(),
        unread: !viewingNotifTabRef.current,
      }
      setNotifHistory((prev) => {
        const next = [entry, ...prev.filter((n) => n.id !== entry.id)]
        return next.slice(0, 60)
      })

      if (notifTimerRef.current) {
        window.clearTimeout(notifTimerRef.current)
      }
      if (settings.notificationSound) {
        playNotificationSound(settings.notificationSoundPreset, settings.notificationSoundVolume)
      }
      setActiveNotif(incoming)
      void invoke('set_notification_banner_visible', { visible: true }).catch(() => {})
      notifTimerRef.current = window.setTimeout(() => {
        setActiveNotif(null)
        void invoke('set_notification_banner_visible', { visible: false }).catch(() => {})
      }, 5500)
    })

    return () => {
      void unlistenPromise.then((u) => u())
    }
  }, [
    settings.showNotifications,
    settings.notificationSound,
    settings.notificationSoundPreset,
    settings.notificationSoundVolume,
    dismissNotification,
  ])

  const loadAgyModels = useCallback(async () => {
    setAgyModelsLoading(true)
    try {
      const list = await invoke<AgyModel[]>('list_agy_models')
      setAgyModels(list)
    } catch {
      // Keep existing list on error
    } finally {
      setAgyModelsLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadAgyModels()
  }, [loadAgyModels])

  useEffect(() => {
    if (expanded) {
      setCarouselVisible(true)
      return
    }
    const id = window.setTimeout(() => setCarouselVisible(false), 240)
    return () => window.clearTimeout(id)
  }, [expanded])

  // Tick every 1s only when seconds / live timers are actually visible; otherwise tick once per minute.
  const needsPerSecondTick =
    isCallActive || (expanded && (pageIndex === 0 || pageIndex === 4))

  useEffect(() => {
    if (needsPerSecondTick) {
      setNow(new Date())
      const id = window.setInterval(() => setNow(new Date()), 1000)
      return () => window.clearInterval(id)
    }

    let intervalId: number | null = null
    const nowDate = new Date()
    const msToNextMin = (60 - nowDate.getSeconds()) * 1000 - nowDate.getMilliseconds() + 50
    const timeoutId = window.setTimeout(() => {
      setNow(new Date())
      intervalId = window.setInterval(() => setNow(new Date()), 60000)
    }, Math.max(200, msToNextMin))

    return () => {
      window.clearTimeout(timeoutId)
      if (intervalId !== null) window.clearInterval(intervalId)
    }
  }, [needsPerSecondTick])

  useEffect(() => {
    let active = true
    const poll = async () => {
      try {
        const state = await invoke<MediaState>('get_media_state')
        if (!active) return
        setMedia((prev) =>
          prev.has_session === state.has_session &&
          prev.title === state.title &&
          prev.artist === state.artist &&
          prev.album === state.album &&
          prev.is_playing === state.is_playing &&
          prev.duration_secs === state.duration_secs &&
          (prev.thumbnail?.length ?? 0) === (state.thumbnail?.length ?? 0)
            ? prev
            : state,
        )

        const nowMs = Date.now()
        const nextTrackKey = `${state.artist}::${state.title}`
        const prev = lastSyncRef.current
        const currentEst = prev.playing ? prev.pos + (nowMs - prev.at) / 1000 : prev.pos

        const trackChanged = nextTrackKey !== prev.trackKey
        const playStateChanged = state.is_playing !== prev.playing
        const drift = Math.abs(state.position_secs - currentEst)

        if (trackChanged || playStateChanged || !state.is_playing || drift > 1.0) {
          lastSyncRef.current = {
            pos: state.position_secs,
            at: nowMs,
            trackKey: nextTrackKey,
            playing: state.is_playing,
          }
          setSmoothPos(state.position_secs)
        }
      } catch {
        // Ignore transient errors
      }
    }
    void poll()
    const pollMs = expanded || showHudLyrics ? 1200 : 2500
    const id = setInterval(() => void poll(), pollMs)
    return () => {
      active = false
      clearInterval(id)
    }
  }, [expanded, showHudLyrics])

  const needsSmoothProgress =
    media.is_playing && ((expanded && pageIndex === 1) || (hudVisible && showHudLyrics))

  useEffect(() => {
    if (!needsSmoothProgress) return
    const id = setInterval(() => {
      const elapsed = (Date.now() - lastSyncRef.current.at) / 1000
      const next = lastSyncRef.current.pos + elapsed
      setSmoothPos(media.duration_secs > 0 ? Math.min(next, media.duration_secs) : next)
    }, 250)
    return () => clearInterval(id)
  }, [needsSmoothProgress, media.duration_secs])

  const goToPage = useCallback(
    (nextIndex: number, instant = false) => {
      const clamped = Math.max(0, Math.min(PAGES.length - 1, nextIndex))
      setPageIndex(clamped)
      const targetX = -clamped * STRIDE
      if (instant) {
        trackX.set(targetX)
      } else {
        animate(trackX, targetX, PAGE_SPRING)
      }
    },
    [trackX],
  )

  const toggleExpand = useCallback(
    (next: boolean, targetPage?: number) => {
      if (hitTimerRef.current) {
        window.clearTimeout(hitTimerRef.current)
        hitTimerRef.current = null
      }
      if (next) {
        expandedAtRef.current = Date.now()
        dismissNotification()
        setCallPanel(false)
        if (typeof targetPage === 'number') {
          goToPage(targetPage, true)
        }
        void invoke('set_overlay_expanded', { expanded: true }).catch(() => {})
        setExpanded(true)
      } else {
        setSettingsOpen(false)
        setExpanded(false)
        hitTimerRef.current = window.setTimeout(() => {
          void invoke('set_overlay_expanded', { expanded: false }).catch(() => {})
        }, 650)
      }
    },
    [goToPage],
  )

  // Collapse when clicking outside (window loses OS focus)
  useEffect(() => {
    if ((!expanded && !showCallPanel) || !settings.closeOnOutsideClick) return

    const handleBlur = () => {
      if (captureGuardRef.current) return
      if (Date.now() - expandedAtRef.current < 180) return
      if (expanded) toggleExpand(false)
      if (showCallPanel) setCallPanel(false)
    }

    window.addEventListener('blur', handleBlur)
    const unlistenPromise = listen('overlay-blur', handleBlur)

    return () => {
      window.removeEventListener('blur', handleBlur)
      void unlistenPromise.then((u) => u())
    }
  }, [expanded, showCallPanel, settings.closeOnOutsideClick, toggleExpand, setCallPanel])

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!expanded) return
      const tag = (e.target as HTMLElement | null)?.tagName
      const isTyping = tag === 'TEXTAREA' || tag === 'INPUT'
      if (e.key === 'Escape') {
        if (settingsOpen) {
          setSettingsOpen(false)
        } else {
          toggleExpand(false)
        }
      } else if (!isTyping && !settingsOpen && e.key === 'ArrowRight') {
        goToPage((pageIndex + 1) % PAGES.length)
      } else if (!isTyping && !settingsOpen && e.key === 'ArrowLeft') {
        goToPage((pageIndex - 1 + PAGES.length) % PAGES.length)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [expanded, settingsOpen, pageIndex, goToPage, toggleExpand])

  const handleDragEnd = (_: MouseEvent | TouchEvent | PointerEvent, info: PanInfo) => {
    const projected = trackX.get() + info.velocity.x * 0.16
    const targetIdx = Math.round(-projected / STRIDE)
    goToPage(targetIdx)
  }

  const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    if (settingsOpen) return

    // If the user is scrolling inside a scrollable area (lyrics, chat messages, agenda)
    // and that area actually has vertical scroll available in the wheel direction, let it scroll.
    const isHorizontal = Math.abs(e.deltaX) > Math.abs(e.deltaY)
    if (!isHorizontal && !e.shiftKey) {
      const target = e.target as HTMLElement | null
      const scrollable = target?.closest('.nusa-scroll') as HTMLElement | null
      if (scrollable && scrollable.scrollHeight > scrollable.clientHeight + 2) {
        const atTop = scrollable.scrollTop <= 1
        const atBottom =
          scrollable.scrollTop + scrollable.clientHeight >= scrollable.scrollHeight - 1
        if ((e.deltaY < 0 && !atTop) || (e.deltaY > 0 && !atBottom)) {
          return
        }
      }
    }

    const delta = isHorizontal ? e.deltaX : e.deltaY
    if (Math.abs(delta) < 12) return

    const nowMs = Date.now()
    if (nowMs - wheelLockRef.current < 260) return
    wheelLockRef.current = nowMs

    const dir = delta > 0 ? 1 : -1
    const nextIdx = pageIndex + dir

    if (nextIdx < 0 || nextIdx >= PAGES.length) {
      // Elastic rubber-band bump at edges so the wheel feels physically tactile
      const base = -pageIndex * STRIDE
      animate(trackX, base - dir * 28, {
        type: 'spring',
        stiffness: 500,
        damping: 22,
        onComplete: () => {
          animate(trackX, base, { type: 'spring', stiffness: 320, damping: 18 })
        },
      })
      return
    }

    setPageIndex(nextIdx)
    animate(trackX, -nextIdx * STRIDE, {
      type: 'spring',
      stiffness: 255,
      damping: 19,
      mass: 0.9,
      velocity: -dir * 460,
    })
  }

  const onMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const el = cardRef.current
    if (!el) return
    const rect = el.getBoundingClientRect()
    el.style.setProperty('--mx', `${e.clientX - rect.left}px`)
    el.style.setProperty('--my', `${e.clientY - rect.top}px`)
  }

  const shortTime = now.toLocaleTimeString('es-ES', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: !settings.use24Hour,
  })

  return (
    <div className="flex h-full w-full items-start justify-center pt-0">
      <motion.div
        ref={cardRef}
        initial={false}
        animate={{
          width: expanded ? CARD_W : collapsedW,
          height: expanded ? CARD_H : collapsedH,
          y: hudVisible || expanded || showNotifBanner || showCallPanel ? 0 : -64,
          opacity: hudVisible || expanded || showNotifBanner || showCallPanel ? 1 : 0,
          borderTopLeftRadius: 0,
          borderTopRightRadius: 0,
          borderBottomLeftRadius: expanded ? 32 : showCallPanel ? 28 : showNotifBanner ? 26 : 22,
          borderBottomRightRadius: expanded ? 32 : showCallPanel ? 28 : showNotifBanner ? 26 : 22,
        }}
        transition={jellyTransition}
        whileHover={
          hudVisible && !expanded && !showNotifBanner && !showCallPanel
            ? { height: PILL_H + 4, width: collapsedW + 8 }
            : undefined
        }
        whileTap={!expanded && !showCallPanel ? { scaleX: 1.025, scaleY: 0.92 } : undefined}
        onMouseMove={onMouseMove}
        onClick={
          !expanded && !showCallPanel
            ? () => {
                if (showNotifBanner && activeNotif) {
                  const notif = activeNotif
                  dismissNotification()
                  setNotifHistory((prev) =>
                    prev.map((n) => (n.id === notif.id ? { ...n, unread: false } : n)),
                  )
                  void invoke('open_notification_app', {
                    appName: notif.app,
                    appId: notif.app_id ?? null,
                  }).catch(() => {})
                  return
                }
                if (isCallActive) {
                  setCallPanel(true)
                  return
                }
                const target =
                  agyStreaming
                    ? 2
                    : upcomingEvent
                      ? 0
                      : pageIndex === 0 && settings.autoOpenMusic && media.has_session
                        ? 1
                        : undefined
                toggleExpand(true, target)
              }
            : undefined
        }
        className={`optical-glass group relative overflow-clip text-white ${
          !expanded && !showCallPanel ? 'pill-sheen cursor-pointer' : ''
        }`}
        style={{ transformOrigin: 'top center' }}
      >
        {/* Content-driven ambient album tint (only composited when visible & active) */}
        {(expanded || (hudVisible && media.is_playing)) &&
          media.has_session &&
          media.thumbnail &&
          settings.albumTint > 0 && (
            <img
              src={media.thumbnail}
              alt=""
              style={{ opacity: settings.albumTint / 100 }}
              className="pointer-events-none absolute inset-0 h-full w-full scale-125 object-cover blur-2xl saturate-150 transition-opacity duration-700"
            />
          )}
        <div className="glass-grain" />
        <div className="glass-glow" />

        {/* ---- Collapsed Optical Notch HUD / Notification Banner ---- */}
        <motion.div
          animate={{ opacity: expanded ? 0 : 1, y: expanded ? -6 : 0 }}
          transition={{ duration: 0.14 }}
          style={{
            height: collapsedH,
            pointerEvents: expanded ? 'none' : 'auto',
          }}
          className="relative z-10 flex w-full items-center justify-between gap-3 px-4"
        >
          {showCallPanel ? (
            <div className="flex h-full w-full flex-col justify-between py-3">
              {/* Top call info row */}
              <div className="flex items-center justify-between gap-2">
                <div className="flex min-w-0 items-center gap-2.5">
                  <div
                    className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border border-white/15"
                    style={{
                      backgroundColor: `${getAppAccent(callState.app)}24`,
                      color: getAppAccent(callState.app),
                    }}
                  >
                    <AppBrandGlyph app={callState.app} className="h-4 w-4" />
                  </div>
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="font-display truncate text-xs font-semibold text-white">
                        {discordVoice.channel_name || callState.app || 'Discord'}
                      </span>
                      <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-[#34D399]" />
                      <span className="font-mono-chip text-[11px] tabular-nums text-[#34D399]">
                        {formatCallDuration(callState.started_at_ms, now.getTime())}
                      </span>
                    </div>
                    <div className="flex items-center gap-2 text-[10px] text-white/45">
                      <span>{effectiveMicMuted ? 'Micro silenciado' : 'Micro activo'}</span>
                      <span>·</span>
                      <span className="flex items-center gap-1">
                        {callState.camera_active ? (
                          <>
                            <Video className="h-2.5 w-2.5 text-[#34D399]" />
                            Cámara activa
                          </>
                        ) : (
                          <>
                            <VideoOff className="h-2.5 w-2.5 text-white/35" />
                            Sin cámara
                          </>
                        )}
                      </span>
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation()
                      toggleExpand(true)
                    }}
                    className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-full text-white/45 transition hover:bg-white/12 hover:text-white"
                    title="Abrir panel completo"
                  >
                    <ChevronDown className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation()
                      setCallPanel(false)
                    }}
                    className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-full text-white/45 transition hover:bg-white/12 hover:text-white"
                    title="Contraer"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              {/* Discord Voice Participants Avatars */}
              {hasDiscordAvatars && (
                <div className="flex items-center gap-2 overflow-x-auto py-1">
                  {discordVoice.participants.map((p) => (
                    <div
                      key={p.id}
                      className="relative flex shrink-0 items-center gap-1.5 rounded-full border border-white/10 bg-white/[0.05] py-0.5 pr-2.5 pl-0.5"
                      title={p.username}
                    >
                      <img
                        src={p.avatar_url}
                        alt={p.username}
                        className="h-6 w-6 rounded-full object-cover ring-1 ring-white/20"
                      />
                      <span className="max-w-[70px] truncate text-[10.5px] font-medium text-white/85">
                        {p.username}
                      </span>
                      {p.deafened ? (
                        <HeadphoneOff className="h-2.5 w-2.5 text-red-400" />
                      ) : p.muted ? (
                        <MicOff className="h-2.5 w-2.5 text-red-400" />
                      ) : null}
                    </div>
                  ))}
                </div>
              )}

              {/* Action Controls Row */}
              <div className="grid grid-cols-3 gap-2">
                <motion.button
                  whileTap={{ scale: 0.94 }}
                  type="button"
                  onClick={(e) => void handleToggleMic(e)}
                  className={`flex h-9 cursor-pointer items-center justify-center gap-1.5 rounded-xl border text-[11px] font-medium transition ${
                    effectiveMicMuted
                      ? 'border-red-400/35 bg-red-500/20 text-red-200'
                      : 'border-white/12 bg-white/[0.07] text-white/90 hover:bg-white/14'
                  }`}
                >
                  {effectiveMicMuted ? (
                    <MicOff className="h-3.5 w-3.5" />
                  ) : (
                    <Mic className="h-3.5 w-3.5" />
                  )}
                  <span>{effectiveMicMuted ? 'Activar' : 'Silenciar'}</span>
                </motion.button>

                <motion.button
                  whileTap={{ scale: 0.94 }}
                  type="button"
                  onClick={(e) => void handleToggleDeafen(e)}
                  className={`flex h-9 cursor-pointer items-center justify-center gap-1.5 rounded-xl border text-[11px] font-medium transition ${
                    effectiveDeafened
                      ? 'border-red-400/35 bg-red-500/20 text-red-200'
                      : 'border-white/12 bg-white/[0.07] text-white/90 hover:bg-white/14'
                  }`}
                >
                  {effectiveDeafened ? (
                    <HeadphoneOff className="h-3.5 w-3.5" />
                  ) : (
                    <Headphones className="h-3.5 w-3.5" />
                  )}
                  <span>{effectiveDeafened ? 'Oír' : 'Ensordecer'}</span>
                </motion.button>

                <motion.button
                  whileTap={{ scale: 0.94 }}
                  type="button"
                  onClick={(e) => void handleFocusCall(e)}
                  className="flex h-9 cursor-pointer items-center justify-center gap-1.5 rounded-xl border border-white/12 bg-white/[0.07] text-[11px] font-medium text-white/90 transition hover:bg-white/14"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                  <span>Ir a {callState.app || 'Discord'}</span>
                </motion.button>
              </div>
            </div>
          ) : showNotifBanner && activeNotif ? (
            <div className="relative flex h-full w-full items-center gap-3 py-2">
              <div className="relative h-10 w-10 shrink-0">
                {activeNotif.icon ? (
                  <img
                    src={activeNotif.icon}
                    alt={activeNotif.app}
                    className="h-10 w-10 rounded-full object-cover ring-1 ring-white/25 shadow-[0_4px_12px_rgba(0,0,0,0.4)]"
                  />
                ) : (
                  <div
                    className="flex h-10 w-10 items-center justify-center rounded-2xl border border-white/15"
                    style={{
                      backgroundColor: `${getAppAccent(activeNotif.app)}24`,
                      color: getAppAccent(activeNotif.app),
                    }}
                  >
                    <AppBrandGlyph app={activeNotif.app} className="h-5 w-5" />
                  </div>
                )}
                {activeNotif.icon && (
                  <div
                    className="absolute -right-0.5 -bottom-0.5 flex h-4.5 w-4.5 items-center justify-center rounded-full border border-[#0B0C10] text-white shadow-sm"
                    style={{ backgroundColor: getAppAccent(activeNotif.app) }}
                  >
                    <AppBrandGlyph app={activeNotif.app} className="h-2.5 w-2.5" />
                  </div>
                )}
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5">
                  <span
                    className="font-mono-chip text-[9.5px] uppercase tracking-[0.12em]"
                    style={{ color: getAppAccent(activeNotif.app) }}
                  >
                    {activeNotif.app}
                  </span>
                  <span className="text-[10px] text-white/35">· ahora</span>
                </div>
                <div className="font-display truncate text-xs font-semibold text-white">
                  {activeNotif.title}
                </div>
                {activeNotif.body && (
                  <div className="truncate text-[11px] text-[#A1A6B3]">{activeNotif.body}</div>
                )}
              </div>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation()
                  dismissNotification()
                }}
                className="flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-full text-white/45 transition hover:bg-white/12 hover:text-white"
                title="Descartar"
              >
                <X className="h-3.5 w-3.5" />
              </button>
              {/* Hairline 5.5s auto-dismiss bar */}
              <motion.div
                key={activeNotif.id}
                initial={{ scaleX: 1 }}
                animate={{ scaleX: 0 }}
                transition={{ duration: 5.5, ease: 'linear' }}
                style={{ transformOrigin: 'left center' }}
                className="pointer-events-none absolute right-0 bottom-0 left-0 h-[2px] rounded-full bg-white/40"
              />
            </div>
          ) : (
            <>
              <div className="flex shrink-0 items-center gap-2">
                {media.has_session && media.thumbnail ? (
                  <img
                    src={media.thumbnail}
                    alt=""
                    className="h-5 w-5 shrink-0 rounded-[6px] object-cover ring-1 ring-white/25"
                  />
                ) : (
                  <span className="h-1.5 w-1.5 rounded-full bg-[#34D399] shadow-[0_0_8px_rgba(52,211,153,0.85)]" />
                )}
                <span className="font-display text-xs font-semibold tabular-nums tracking-tight text-white">
                  {shortTime}
                </span>

                {showHudWeather && weather && (
                  <span
                    title={`${weather.city} · ${Math.round(weather.temp_c)}°C`}
                    className="flex items-center gap-1 border-l border-white/12 pl-2 text-[11px] font-medium text-white/80"
                  >
                    <WeatherIcon
                      code={weather.weather_code}
                      isDay={weather.is_day}
                      className="h-3 w-3 text-white/75"
                    />
                    <span className="font-mono-chip tabular-nums">
                      {Math.round(weather.temp_c)}°
                    </span>
                  </span>
                )}

                {unreadNotifCount > 0 && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation()
                      toggleExpand(true, 4)
                    }}
                    title={`${unreadNotifCount} ${unreadNotifCount === 1 ? 'notificación sin leer' : 'notificaciones sin leer'}`}
                    className="flex cursor-pointer items-center gap-1 rounded-full border border-[#34D399]/30 bg-[#34D399]/14 px-1.5 py-0.5 text-[10px] font-medium text-[#34D399] transition hover:bg-[#34D399]/24"
                  >
                    <Bell className="h-2.5 w-2.5 shrink-0" />
                    <span className="font-mono-chip tabular-nums">{unreadNotifCount}</span>
                  </button>
                )}

                {visibleBtDevices.length > 0 && (
                  <div className="flex items-center gap-1 border-l border-white/12 pl-2">
                    {visibleBtDevices.map((dev) => {
                      const hasBatt = typeof dev.battery === 'number'
                      const color = hasBatt ? getBatteryColor(dev.battery!) : '#34D399'
                      return (
                        <span
                          key={dev.name}
                          title={hasBatt ? `${dev.name} · ${dev.battery}%` : `${dev.name} · Conectado`}
                          className="flex items-center gap-1 rounded-full border border-white/10 bg-white/[0.06] px-1.5 py-0.5 text-[10px] font-medium text-white/90"
                        >
                          <BluetoothKindIcon kind={dev.kind} className="h-3 w-3 shrink-0 text-white/80" />
                          {hasBatt ? (
                            <span className="font-mono-chip tabular-nums" style={{ color }}>
                              {dev.battery}%
                            </span>
                          ) : (
                            <span
                              className="h-1.5 w-1.5 rounded-full"
                              style={{ backgroundColor: color }}
                            />
                          )}
                        </span>
                      )
                    })}
                  </div>
                )}
              </div>

              {isCallActive ? (
                <div className="flex min-w-0 flex-1 items-center justify-end gap-2">
                  {hasDiscordAvatars ? (
                    <div className="flex items-center">
                      {discordVoice.participants.slice(0, 4).map((p, idx) => (
                        <img
                          key={p.id}
                          src={p.avatar_url}
                          alt={p.username}
                          title={p.username}
                          className={`h-5 w-5 rounded-full object-cover ring-2 ring-[#0B0C10] ${
                            idx > 0 ? '-ml-1.5' : ''
                          }`}
                        />
                      ))}
                      {discordVoice.participants.length > 4 && (
                        <span className="-ml-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-white/15 font-mono-chip text-[9px] font-semibold text-white ring-2 ring-[#0B0C10]">
                          +{discordVoice.participants.length - 4}
                        </span>
                      )}
                    </div>
                  ) : (
                    <span className="flex items-center gap-1.5 truncate text-[11px] font-medium text-white/90">
                      <Phone className="h-3 w-3 shrink-0 text-[#34D399]" />
                      <span className="truncate">{callState.app}</span>
                    </span>
                  )}
                  <span className="font-mono-chip shrink-0 text-[11px] font-medium tabular-nums text-[#34D399]">
                    {formatCallDuration(callState.started_at_ms, now.getTime())}
                  </span>
                  {effectiveMicMuted && <MicOff className="h-3 w-3 shrink-0 text-red-400" />}
                  {effectiveDeafened && (
                    <HeadphoneOff className="h-3 w-3 shrink-0 text-red-400" />
                  )}
                  {callState.camera_active && (
                    <Video className="h-3 w-3 shrink-0 text-white/80" />
                  )}
                </div>
              ) : agyStreaming ? (
                <div className="flex min-w-0 flex-1 items-center justify-end gap-2">
                  <Sparkles className="h-3 w-3 animate-pulse text-[#34D399]" />
                  <span className="truncate text-[11px] font-medium text-white/85">
                    Antigravity respondiendo...
                  </span>
                </div>
              ) : upcomingEvent ? (
                <div className="flex min-w-0 flex-1 items-center justify-end gap-2">
                  <CalendarClock
                    className="h-3.5 w-3.5 shrink-0"
                    style={{ color: upcomingEvent.color }}
                  />
                  <span className="truncate text-[11.5px] font-medium text-white/95">
                    {upcomingEvent.title}
                  </span>
                  <span className="font-mono-chip shrink-0 rounded-md bg-white/10 px-1.5 py-0.5 text-[10px] text-[#FBBF24]">
                    {upcomingEvent.minsUntil <= 0 ? 'ahora' : `en ${upcomingEvent.minsUntil}m`}
                  </span>
                </div>
              ) : showHudLyrics ? (
                <div className="flex min-w-0 flex-1 items-center justify-between gap-2.5 overflow-hidden">
                  <div className="relative flex h-6 min-w-0 flex-1 items-center overflow-hidden">
                    <AnimatePresence mode="wait" initial={false}>
                      <motion.span
                        key={`${lyricsState.activeIndex}-${lyricsState.currentLine}`}
                        initial={{ opacity: 0, y: 10, filter: 'blur(4px)' }}
                        animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
                        exit={{ opacity: 0, y: -10, filter: 'blur(4px)' }}
                        transition={{ type: 'spring', stiffness: 360, damping: 26 }}
                        className="block w-full truncate text-center text-[11.5px] font-medium text-white/95"
                      >
                        {lyricsState.currentLine}
                      </motion.span>
                    </AnimatePresence>
                  </div>
                  <div className="flex h-3 shrink-0 items-end gap-[2px]">
                    <span className="animate-eq-1 h-full w-[2px] origin-bottom rounded-full bg-white/85" />
                    <span className="animate-eq-2 h-full w-[2px] origin-bottom rounded-full bg-white/65" />
                    <span className="animate-eq-3 h-full w-[2px] origin-bottom rounded-full bg-white/85" />
                  </div>
                </div>
              ) : media.has_session ? (
                <div className="flex min-w-0 flex-1 items-center justify-end gap-2">
                  <span className="truncate text-[11.5px] font-medium text-white/85">
                    {media.title}
                  </span>
                  {media.is_playing ? (
                    <div className="flex h-3 shrink-0 items-end gap-[2px]">
                      <span className="animate-eq-1 h-full w-[2px] origin-bottom rounded-full bg-white/85" />
                      <span className="animate-eq-2 h-full w-[2px] origin-bottom rounded-full bg-white/65" />
                      <span className="animate-eq-3 h-full w-[2px] origin-bottom rounded-full bg-white/85" />
                    </div>
                  ) : (
                    <Music2 className="h-3.5 w-3.5 shrink-0 text-white/55" />
                  )}
                </div>
              ) : (
                <div className="flex items-center gap-1.5 text-[11px] font-medium text-white/60">
                  <Sparkles className="h-3 w-3 text-white/75" />
                  <span className="font-display tracking-tight">Zenith</span>
                </div>
              )}
            </>
          )}
        </motion.div>

        {/* ---- Expanded Continuous 1:1 Swipeable Carousel ---- */}
        <motion.div
          animate={{ opacity: expanded ? 1 : 0, scale: expanded ? 1 : 0.94 }}
          transition={{ duration: 0.16, delay: expanded ? 0.08 : 0 }}
          onWheel={handleWheel}
          style={{
            width: CARD_W,
            height: CARD_H,
            left: '50%',
            marginLeft: -CARD_W / 2,
            pointerEvents: expanded ? 'auto' : 'none',
            display: carouselVisible ? 'flex' : 'none',
          }}
          className="absolute top-0 z-10 flex-col px-4 pt-4 pb-2.5"
        >
          {/* Continuous Horizontal Track with Live 3D Depth Parallax */}
          <div className="relative min-h-0 flex-1 overflow-clip">
            <motion.div
              drag="x"
              dragConstraints={{ left: -(PAGES.length - 1) * STRIDE, right: 0 }}
              dragElastic={0.18}
              dragMomentum={false}
              dragDirectionLock
              onDragStart={() => trackX.stop()}
              onDragEnd={handleDragEnd}
              style={{ x: trackX, gap: PAGE_GAP }}
              className="flex h-full cursor-grab will-change-transform active:cursor-grabbing"
            >
              <PageSlide index={0} trackX={trackX}>
                <ClockCalendarTab
                  now={now}
                  use24Hour={settings.use24Hour}
                  showSeconds={settings.showSeconds}
                  events={calendarState.events}
                  hasLinkedCalendars={settings.calendars.length > 0}
                />
              </PageSlide>
              <PageSlide index={1} trackX={trackX}>
                <MusicLyricsTab
                  media={media}
                  smoothPos={smoothPos}
                  lyrics={lyricsState.lyrics}
                  syncedLines={lyricsState.syncedLines}
                  activeIndex={lyricsState.activeIndex}
                  loadingLyrics={lyricsState.loading}
                  offsetSecs={lyricsState.offsetSecs}
                  setOffsetSecs={lyricsState.setOffsetSecs}
                  onReloadLyrics={() => void lyricsState.reload()}
                  isActiveView={expanded && pageIndex === 1}
                />
              </PageSlide>
              <PageSlide index={2} trackX={trackX}>
                <AntigravityChatTab
                  model={settings.agyModel}
                  onStreamingChange={setAgyStreaming}
                  onCaptureGuard={(c) => {
                    captureGuardRef.current = c
                  }}
                />
              </PageSlide>
              <PageSlide index={3} trackX={trackX}>
                <SystemWeatherTab
                  weather={weather}
                  weatherLoading={weatherLoading}
                  weatherError={weatherError}
                  onRefreshWeather={() => void loadWeather()}
                  isActiveView={expanded && pageIndex === 3}
                />
              </PageSlide>
              <PageSlide index={4} trackX={trackX}>
                <NotificationsTab
                  notifications={notifHistory}
                  now={now}
                  loading={notifHistoryLoading}
                  enabled={settings.showNotifications}
                  onRefresh={() => void loadNotificationHistory()}
                  onOpenApp={(item) => {
                    toggleExpand(false)
                    void invoke('open_notification_app', {
                      appName: item.app,
                      appId: item.app_id ?? null,
                    }).catch(() => {})
                  }}
                  onDismiss={handleDismissHistoryItem}
                  onClearAll={handleClearHistory}
                />
              </PageSlide>
            </motion.div>
          </div>

          {/* Zero-Chrome Bottom Strip: Settings (left) · 3 Dots (center) · Collapse (right) */}
          <div className="relative mt-2.5 flex h-6 items-center justify-center">
            <motion.button
              whileHover={{ scale: 1.12, rotate: 45 }}
              whileTap={{ scale: 0.86 }}
              onClick={() => setSettingsOpen(true)}
              className="absolute left-0 flex h-6 w-6 cursor-pointer items-center justify-center rounded-full text-white/30 opacity-60 transition hover:bg-white/10 hover:text-white group-hover:opacity-100"
              title="Ajustes"
              aria-label="Ajustes"
            >
              <Settings className="h-3.5 w-3.5" />
            </motion.button>

            <AnimatePresence>
              {hoveredDot !== null && (
                <motion.div
                  initial={{ opacity: 0, y: 4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: 2 }}
                  transition={{ duration: 0.12 }}
                  className="pointer-events-none absolute -top-6 rounded-md border border-white/12 bg-black/70 px-2 py-0.5 font-mono-chip text-[10px] text-white/85 backdrop-blur-md"
                >
                  {PAGES[hoveredDot].label}
                </motion.div>
              )}
            </AnimatePresence>

            <div className="flex items-center gap-2">
              {PAGES.map((p, idx) => {
                const isActive = idx === pageIndex
                const isMusicLive = p.id === 'music' && media.is_playing && !isActive
                const hasUnreadNotifs =
                  p.id === 'notifications' && unreadNotifCount > 0 && !isActive
                return (
                  <motion.button
                    key={p.id}
                    onClick={() => goToPage(idx)}
                    onMouseEnter={() => setHoveredDot(idx)}
                    onMouseLeave={() => setHoveredDot(null)}
                    animate={{
                      width: isActive ? 26 : 6,
                      backgroundColor: isActive
                        ? 'rgba(255, 255, 255, 0.95)'
                        : isMusicLive || hasUnreadNotifs
                          ? 'rgba(52, 211, 153, 0.85)'
                          : 'rgba(255, 255, 255, 0.25)',
                    }}
                    whileHover={{ scale: 1.25 }}
                    whileTap={{ scale: 0.85 }}
                    transition={{ type: 'spring', stiffness: 420, damping: 20 }}
                    className="h-1.5 cursor-pointer rounded-full"
                    aria-label={p.label}
                  />
                )
              })}
            </div>

            <motion.button
              whileHover={{ scale: 1.15 }}
              whileTap={{ scale: 0.85 }}
              onClick={() => toggleExpand(false)}
              className="absolute right-0 flex h-6 w-6 cursor-pointer items-center justify-center rounded-full text-white/30 opacity-60 transition hover:bg-white/10 hover:text-white group-hover:opacity-100"
              title="Contraer (Esc)"
              aria-label="Contraer"
            >
              <ChevronUp className="h-3.5 w-3.5" />
            </motion.button>
          </div>

          {/* Settings Overlay */}
          <AnimatePresence>
            {settingsOpen && (
              <SettingsOverlay
                settings={settings}
                onUpdate={updateSetting}
                onReset={resetSettings}
                onClose={() => setSettingsOpen(false)}
                calendarCount={calendarState.events.length}
                calendarLoading={calendarState.loading}
                calendarError={calendarState.error}
                onSyncCalendars={() => void calendarState.sync()}
                agyModels={agyModels}
                agyModelsLoading={agyModelsLoading}
                onRefreshModels={() => void loadAgyModels()}
                onTestNotification={() => {
                  toggleExpand(false)
                  window.setTimeout(() => {
                    void invoke('trigger_test_notification').catch(() => {})
                  }, 380)
                }}
                discordRpcConnected={discordVoice.connected}
                discordRpcUser={discordRpcUser}
                discordRpcConnecting={discordRpcConnecting}
                discordRpcError={discordRpcError}
                onConnectDiscordRpc={() => void handleConnectDiscordRpc()}
                onDisconnectDiscordRpc={() => void handleDisconnectDiscordRpc()}
              />
            )}
          </AnimatePresence>
        </motion.div>
      </motion.div>
    </div>
  )
}

export default App
