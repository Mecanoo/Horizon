import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useCallback, useEffect, useState } from 'react'
import {
  DEFAULT_DOCK_SETTINGS,
  type DockSettings,
  type PinnedApp,
} from '../types'

const SETTINGS_KEY = 'freedock.settings.v1'
const PINNED_KEY = 'freedock.pinned.v1'

function loadSettings(): DockSettings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY)
    if (!raw) return DEFAULT_DOCK_SETTINGS
    const parsed = JSON.parse(raw) as Partial<DockSettings>
    return { ...DEFAULT_DOCK_SETTINGS, ...parsed }
  } catch {
    return DEFAULT_DOCK_SETTINGS
  }
}

function loadPinned(): PinnedApp[] | null {
  try {
    const raw = localStorage.getItem(PINNED_KEY)
    if (!raw) return null
    const parsed = JSON.parse(raw)
    return Array.isArray(parsed) ? (parsed as PinnedApp[]) : null
  } catch {
    return null
  }
}

export function useDockSettings() {
  const [settings, setSettings] = useState<DockSettings>(loadSettings)
  const [pinned, setPinned] = useState<PinnedApp[]>(() => loadPinned() ?? [])

  // First-run auto-import of Windows Taskbar pinned apps, OR refresh clean icons (no shortcut arrows)
  useEffect(() => {
    const existing = loadPinned()
    let active = true

    if (existing === null) {
      void invoke<PinnedApp[]>('get_windows_pinned_apps')
        .then((list) => {
          if (!active) return
          setPinned(list)
          try {
            localStorage.setItem(PINNED_KEY, JSON.stringify(list))
          } catch {
            // Ignore storage quota errors
          }
        })
        .catch(() => {})
    } else if (existing.length > 0) {
      // Only fetch missing icons immediately; skip re-extracting already-cached icons at startup
      // so the dock renders instantaneously without saturating IPC/GDI on boot.
      const needsFetch = existing.some((item) => !item.icon)
      if (!needsFetch) {
        return () => {
          active = false
        }
      }
      const timer = window.setTimeout(() => {
        void Promise.all(
          existing.map(async (item) => {
            if (item.icon) return item
            const fresh =
              (item.launch_path
                ? await invoke<string | null>('get_app_icon', { path: item.launch_path }).catch(
                    () => null,
                  )
                : null) ??
              (item.exe_path
                ? await invoke<string | null>('get_app_icon', { path: item.exe_path }).catch(
                    () => null,
                  )
                : null)
            return fresh ? { ...item, icon: fresh } : item
          }),
        ).then((updated) => {
          if (!active) return
          setPinned(updated)
          try {
            localStorage.setItem(PINNED_KEY, JSON.stringify(updated))
          } catch {
            // Ignore
          }
        })
      }, 400)
      return () => {
        active = false
        window.clearTimeout(timer)
      }
    }

    return () => {
      active = false
    }
  }, [])

  // Persist settings and sync with CSS + Rust backend
  useEffect(() => {
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings))
    } catch {
      // Ignore
    }

    const alpha = Math.max(0.42, Math.min(0.95, settings.glassOpacity / 100))
    const deepAlpha = Math.min(0.97, alpha + 0.08)
    document.documentElement.style.setProperty('--glass-bg', `rgba(11, 12, 16, ${alpha})`)
    document.documentElement.style.setProperty('--glass-bg-deep', `rgba(8, 9, 13, ${deepAlpha})`)

    void invoke('set_smart_auto_hide', { enabled: settings.smartAutoHide }).catch(() => {})
    void invoke('set_auto_hide_fullscreen', { enabled: settings.autoHideFullscreen }).catch(() => {})
    void invoke('set_hide_native_taskbar', { hidden: settings.hideNativeTaskbar }).catch(() => {})
    void invoke('set_launcher_hotkey', { preset: settings.launcherHotkey }).catch(() => {})
  }, [settings])

  // Stay in sync if user restores/hides Windows taskbar from the system tray
  useEffect(() => {
    const unlistenPromise = listen<boolean>('native-taskbar-changed', (ev) => {
      setSettings((prev) =>
        prev.hideNativeTaskbar === ev.payload
          ? prev
          : { ...prev, hideNativeTaskbar: ev.payload },
      )
    })
    return () => {
      void unlistenPromise.then((u) => u())
    }
  }, [])

  const updateSetting = useCallback(
    <K extends keyof DockSettings>(key: K, value: DockSettings[K]) => {
      setSettings((prev) => ({ ...prev, [key]: value }))
    },
    [],
  )

  const resetSettings = useCallback(() => {
    setSettings(DEFAULT_DOCK_SETTINGS)
  }, [])

  const savePinned = useCallback((updater: (prev: PinnedApp[]) => PinnedApp[]) => {
    setPinned((prev) => {
      const next = updater(prev)
      try {
        localStorage.setItem(PINNED_KEY, JSON.stringify(next))
      } catch {
        // Ignore
      }
      return next
    })
  }, [])

  const pinApp = useCallback(
    (app: PinnedApp) => {
      savePinned((prev) => {
        if (prev.some((p) => p.id === app.id)) return prev
        return [...prev, app]
      })
    },
    [savePinned],
  )

  const unpinApp = useCallback(
    (id: string) => {
      savePinned((prev) => prev.filter((p) => p.id !== id))
    },
    [savePinned],
  )

  const pinAppAt = useCallback(
    (app: PinnedApp, targetIndex: number) => {
      savePinned((prev) => {
        const existingIdx = prev.findIndex((p) => p.id === app.id)
        const copy = existingIdx >= 0 ? prev.filter((p) => p.id !== app.id) : [...prev]
        const clamped = Math.max(0, Math.min(copy.length, targetIndex))
        copy.splice(clamped, 0, app)
        return copy
      })
    },
    [savePinned],
  )

  const movePinnedToIndex = useCallback(
    (id: string, targetIndex: number) => {
      savePinned((prev) => {
        const idx = prev.findIndex((p) => p.id === id)
        if (idx < 0) return prev
        const clamped = Math.max(0, Math.min(prev.length - 1, targetIndex))
        if (clamped === idx) return prev
        const copy = [...prev]
        const [item] = copy.splice(idx, 1)
        copy.splice(clamped, 0, item)
        return copy
      })
    },
    [savePinned],
  )

  const movePinned = useCallback(
    (id: string, dir: -1 | 1) => {
      savePinned((prev) => {
        const idx = prev.findIndex((p) => p.id === id)
        if (idx < 0) return prev
        const target = idx + dir
        if (target < 0 || target >= prev.length) return prev
        const copy = [...prev]
        const [item] = copy.splice(idx, 1)
        copy.splice(target, 0, item)
        return copy
      })
    },
    [savePinned],
  )

  const reimportWindowsPinned = useCallback(async () => {
    try {
      const list = await invoke<PinnedApp[]>('get_windows_pinned_apps')
      savePinned(() => list)
    } catch {
      // Ignore
    }
  }, [savePinned])

  return {
    settings,
    updateSetting,
    resetSettings,
    pinned,
    pinApp,
    pinAppAt,
    unpinApp,
    movePinned,
    movePinnedToIndex,
    reimportWindowsPinned,
  }
}
