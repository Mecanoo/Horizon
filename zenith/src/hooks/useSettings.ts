import { invoke } from '@tauri-apps/api/core'
import { useCallback, useEffect, useState } from 'react'

import { readPersistentItem, writePersistentItem } from '../utils/persistentStore'
import type { NotificationSoundPreset } from '../utils/sound'

export type JellyPreset = 'suave' | 'gelatina' | 'extremo'
export type CalendarProvider = 'google' | 'samsung' | 'ical'
export type HudConflictPriority = 'calls' | 'music'
export type PillSizeMode = 'auto' | 'manual'
export type WidgetId =
  | 'clock'
  | 'shelf'
  | 'timers'
  | 'music'
  | 'chat'
  | 'system'
  | 'notifications'

export interface LinkedCalendar {
  id: string
  name: string
  provider: CalendarProvider
  url: string
  color: string
}

export interface AppSettings {
  closeOnOutsideClick: boolean
  autoHideFullscreen: boolean
  hoverAutoExpand: boolean
  showNotifications: boolean
  notificationSound: boolean
  notificationSoundPreset: NotificationSoundPreset
  notificationSoundVolume: number // 10..100
  showCallHud: boolean
  showDiscordCallHud: boolean
  showMusicHud: boolean
  hudConflictPriority: HudConflictPriority
  showBluetoothHud: boolean
  showUpcomingEvents: boolean
  showWeatherHud: boolean
  weatherCity: string
  hudLyrics: boolean
  autoOpenMusic: boolean
  glassOpacity: number // 45..95
  albumTint: number // 0..35
  jellyPreset: JellyPreset
  pillSizeMode: PillSizeMode
  pillManualWidth: number // 260..620
  use24Hour: boolean
  showSeconds: boolean
  agyModel: string
  calendars: LinkedCalendar[]
  enabledWidgets: Record<WidgetId, boolean>
  discordRpcEnabled: boolean
  discordClientId: string
}

export const DEFAULT_SETTINGS: AppSettings = {
  closeOnOutsideClick: true,
  autoHideFullscreen: true,
  hoverAutoExpand: false,
  showNotifications: true,
  notificationSound: true,
  notificationSoundPreset: 'cristal',
  notificationSoundVolume: 55,
  showCallHud: true,
  showDiscordCallHud: true,
  showMusicHud: true,
  hudConflictPriority: 'calls',
  showBluetoothHud: true,
  showUpcomingEvents: true,
  showWeatherHud: true,
  weatherCity: '',
  hudLyrics: true,
  autoOpenMusic: true,
  glassOpacity: 78,
  albumTint: 14,
  jellyPreset: 'gelatina',
  pillSizeMode: 'auto',
  pillManualWidth: 440,
  use24Hour: true,
  showSeconds: true,
  agyModel: '',
  calendars: [],
  enabledWidgets: {
    clock: true,
    shelf: true,
    timers: true,
    music: true,
    chat: true,
    system: true,
    notifications: true,
  },
  discordRpcEnabled: false,
  discordClientId: '',
}

const STORAGE_KEY = 'freenusa_settings_v1'

type LegacyDiscordSecrets = {
  discordClientSecret?: unknown
  discordAccessToken?: unknown
  discordRefreshToken?: unknown
}

function stripLegacyDiscordSecrets(parsed: Partial<AppSettings> & LegacyDiscordSecrets): {
  clean: Partial<AppSettings>
  legacy: { clientSecret?: string; accessToken?: string; refreshToken?: string } | null
} {
  const {
    discordClientSecret,
    discordAccessToken,
    discordRefreshToken,
    ...clean
  } = parsed

  const hasAnyKey =
    'discordClientSecret' in parsed ||
    'discordAccessToken' in parsed ||
    'discordRefreshToken' in parsed

  if (!hasAnyKey) {
    return { clean, legacy: null }
  }

  const cs = typeof discordClientSecret === 'string' ? discordClientSecret.trim() : ''
  const at = typeof discordAccessToken === 'string' ? discordAccessToken.trim() : ''
  const rt = typeof discordRefreshToken === 'string' ? discordRefreshToken.trim() : ''

  return {
    clean,
    legacy:
      cs || at || rt
        ? {
            clientSecret: cs || undefined,
            accessToken: at || undefined,
            refreshToken: rt || undefined,
          }
        : {},
  }
}

export function useSettings() {
  const [settings, setSettings] = useState<AppSettings>(() => {
    const parsed = readPersistentItem<Partial<AppSettings> & LegacyDiscordSecrets>(STORAGE_KEY)
    if (!parsed || typeof parsed !== 'object') return DEFAULT_SETTINGS
    const { clean, legacy } = stripLegacyDiscordSecrets(parsed)
    const mergedWidgets: Record<WidgetId, boolean> = {
      ...DEFAULT_SETTINGS.enabledWidgets,
      ...(clean.enabledWidgets && typeof clean.enabledWidgets === 'object'
        ? clean.enabledWidgets
        : {}),
    }
    if (!Object.values(mergedWidgets).some(Boolean)) {
      mergedWidgets.clock = true
    }
    const sanitized: AppSettings = { ...DEFAULT_SETTINGS, ...clean, enabledWidgets: mergedWidgets }
    if (legacy) {
      if (legacy.clientSecret || legacy.accessToken || legacy.refreshToken) {
        void invoke('migrate_legacy_discord_secrets', {
          clientSecret: legacy.clientSecret ?? null,
          accessToken: legacy.accessToken ?? null,
          refreshToken: legacy.refreshToken ?? null,
        }).catch(() => {})
      }
      writePersistentItem(STORAGE_KEY, sanitized)
    }
    return sanitized
  })

  useEffect(() => {
    let active = true
    const syncAccent = () => {
      void invoke<{
        accent: string
        accentLight: string
        accentDark: string
        accentRgb: string
        accentLightRgb: string
      }>('get_windows_accent')
        .then((res) => {
          if (!active || !res) return
          const root = document.documentElement.style
          root.setProperty('--win-accent', res.accent)
          root.setProperty('--win-accent-light', res.accentLight)
          root.setProperty('--win-accent-dark', res.accentDark)
          root.setProperty('--win-accent-rgb', res.accentRgb)
          root.setProperty('--win-accent-light-rgb', res.accentLightRgb)
        })
        .catch(() => {})
    }
    syncAccent()
    const id = window.setInterval(syncAccent, 30_000)
    return () => {
      active = false
      window.clearInterval(id)
    }
  }, [])

  useEffect(() => {
    writePersistentItem(STORAGE_KEY, settings)
    void invoke('set_auto_hide_fullscreen', { enabled: settings.autoHideFullscreen }).catch(
      () => {},
    )
    void invoke('set_notifications_enabled', { enabled: settings.showNotifications }).catch(
      () => {},
    )
    // Apply Fluent 2 Mica/Acrylic opacity CSS custom properties live
    const alpha = Math.max(0.65, Math.min(0.96, (settings.glassOpacity + 12) / 100))
    const deepAlpha = Math.min(0.98, alpha + 0.04)
    document.documentElement.style.setProperty('--glass-bg', `rgba(26, 29, 36, ${alpha})`)
    document.documentElement.style.setProperty(
      '--glass-bg-deep',
      `rgba(22, 25, 31, ${deepAlpha})`,
    )
  }, [settings])

  const updateSetting = useCallback(
    <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
      setSettings((prev) => ({ ...prev, [key]: value }))
    },
    [],
  )

  const resetSettings = useCallback(() => setSettings(DEFAULT_SETTINGS), [])

  return { settings, updateSetting, resetSettings }
}
