import { invoke } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'

import type { NotificationSoundPreset } from '../utils/sound'

export type JellyPreset = 'suave' | 'gelatina' | 'extremo'
export type CalendarProvider = 'google' | 'samsung' | 'ical'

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
  showNotifications: boolean
  notificationSound: boolean
  notificationSoundPreset: NotificationSoundPreset
  notificationSoundVolume: number // 10..100
  showCallHud: boolean
  showBluetoothHud: boolean
  showUpcomingEvents: boolean
  showWeatherHud: boolean
  weatherCity: string
  hudLyrics: boolean
  autoOpenMusic: boolean
  glassOpacity: number // 45..95
  albumTint: number // 0..35
  jellyPreset: JellyPreset
  use24Hour: boolean
  showSeconds: boolean
  agyModel: string
  calendars: LinkedCalendar[]
  discordRpcEnabled: boolean
  discordClientId: string
  discordClientSecret: string
  discordAccessToken: string
}

export const DEFAULT_SETTINGS: AppSettings = {
  closeOnOutsideClick: true,
  autoHideFullscreen: true,
  showNotifications: true,
  notificationSound: true,
  notificationSoundPreset: 'cristal',
  notificationSoundVolume: 55,
  showCallHud: true,
  showBluetoothHud: true,
  showUpcomingEvents: true,
  showWeatherHud: true,
  weatherCity: '',
  hudLyrics: true,
  autoOpenMusic: true,
  glassOpacity: 78,
  albumTint: 14,
  jellyPreset: 'gelatina',
  use24Hour: true,
  showSeconds: true,
  agyModel: '',
  calendars: [],
  discordRpcEnabled: false,
  discordClientId: '',
  discordClientSecret: '',
  discordAccessToken: '',
}

const STORAGE_KEY = 'freenusa_settings_v1'

export function useSettings() {
  const [settings, setSettings] = useState<AppSettings>(() => {
    try {
      const raw = localStorage.getItem(STORAGE_KEY)
      if (!raw) return DEFAULT_SETTINGS
      return { ...DEFAULT_SETTINGS, ...(JSON.parse(raw) as Partial<AppSettings>) }
    } catch {
      return DEFAULT_SETTINGS
    }
  })

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(settings))
    } catch {
      // Ignore storage quota errors
    }
    void invoke('set_auto_hide_fullscreen', { enabled: settings.autoHideFullscreen }).catch(
      () => {},
    )
    void invoke('set_notifications_enabled', { enabled: settings.showNotifications }).catch(
      () => {},
    )
    // Apply glass opacity CSS custom properties live
    const alpha = Math.max(0.4, Math.min(0.96, settings.glassOpacity / 100))
    const deepAlpha = Math.min(0.98, alpha + 0.08)
    document.documentElement.style.setProperty('--glass-bg', `rgba(11, 12, 16, ${alpha})`)
    document.documentElement.style.setProperty(
      '--glass-bg-deep',
      `rgba(8, 9, 13, ${deepAlpha})`,
    )
  }, [settings])

  const updateSetting = <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
    setSettings((prev) => ({ ...prev, [key]: value }))
  }

  const resetSettings = () => setSettings(DEFAULT_SETTINGS)

  return { settings, updateSetting, resetSettings }
}
