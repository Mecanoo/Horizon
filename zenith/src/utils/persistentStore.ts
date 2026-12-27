import { invoke } from '@tauri-apps/api/core'

const memCache = new Map<string, unknown>()
let pendingEntries: Record<string, unknown> = {}
let flushTimer: number | null = null
let listenersAttached = false

export function flushPersistentStore(): void {
  if (flushTimer !== null) {
    window.clearTimeout(flushTimer)
    flushTimer = null
  }
  const keys = Object.keys(pendingEntries)
  if (keys.length === 0) return
  const batch = pendingEntries
  pendingEntries = {}
  void invoke('save_persisted_entries', { entries: batch }).catch(() => {})
}

function attachLifecycleFlush(): void {
  if (listenersAttached) return
  listenersAttached = true
  window.addEventListener('pagehide', flushPersistentStore)
  window.addEventListener('beforeunload', flushPersistentStore)
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      flushPersistentStore()
    }
  })
}

/**
 * Hydrates `localStorage` and memory cache from `%APPDATA%\Horizon\zenith-store.json`
 * before React mounts, migrating any existing `localStorage` entries to disk.
 */
export async function hydratePersistentStore(keys: readonly string[]): Promise<void> {
  attachLifecycleFlush()
  try {
    const disk = await Promise.race([
      invoke<Record<string, unknown>>('load_persisted_store'),
      new Promise<Record<string, unknown>>((resolve) =>
        window.setTimeout(() => resolve({}), 600),
      ),
    ])

    const toMigrate: Record<string, unknown> = {}

    for (const key of keys) {
      if (disk && Object.prototype.hasOwnProperty.call(disk, key) && disk[key] !== undefined) {
        memCache.set(key, disk[key])
        try {
          localStorage.setItem(key, JSON.stringify(disk[key]))
        } catch {
          // Ignore quota errors; memCache + disk remain intact
        }
      } else {
        try {
          const raw = localStorage.getItem(key)
          if (raw !== null) {
            const parsed = JSON.parse(raw) as unknown
            memCache.set(key, parsed)
            toMigrate[key] = parsed
          }
        } catch {
          // Ignore corrupt localStorage entry
        }
      }
    }

    if (Object.keys(toMigrate).length > 0) {
      void invoke('save_persisted_entries', { entries: toMigrate }).catch(() => {})
    }
  } catch {
    // Fallback gracefully to localStorage when running outside Tauri
  }
}

export function readPersistentItem<T>(key: string): T | null {
  if (memCache.has(key)) {
    return memCache.get(key) as T
  }
  try {
    const raw = localStorage.getItem(key)
    if (raw === null) return null
    const parsed = JSON.parse(raw) as T
    memCache.set(key, parsed)
    return parsed
  } catch {
    return null
  }
}

export function writePersistentItem(key: string, value: unknown): void {
  memCache.set(key, value)
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Ignore storage quota errors
  }
  pendingEntries[key] = value
  if (flushTimer === null) {
    flushTimer = window.setTimeout(flushPersistentStore, 80)
  }
}
