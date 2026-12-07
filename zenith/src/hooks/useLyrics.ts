import { invoke } from '@tauri-apps/api/core'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'

export interface LyricsResult {
  synced_lyrics: string | null
  plain_lyrics: string | null
}

export interface LrcLine {
  time: number
  text: string
}

/**
 * Parses standard LRC format, including lines with multiple timestamps
 * like `[00:15.20][01:22.40]Chorus line`.
 */
export function parseLrc(lrc: string): LrcLine[] {
  const lines: LrcLine[] = []
  const timeTagRegex = /\[(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?\]/g

  for (const raw of lrc.split('\n')) {
    const matches = [...raw.matchAll(timeTagRegex)]
    if (matches.length === 0) continue

    const text = raw.replace(timeTagRegex, '').trim()
    if (!text) continue

    for (const m of matches) {
      const mins = parseInt(m[1], 10)
      const secs = parseInt(m[2], 10)
      const msStr = m[3] || '0'
      const ms = parseInt(msStr.padEnd(3, '0').slice(0, 3), 10)
      const time = mins * 60 + secs + ms / 1000
      lines.push({ time, text })
    }
  }

  return lines.sort((a, b) => a.time - b.time)
}

export function useLyrics(
  hasSession: boolean,
  artist: string,
  title: string,
  smoothPos: number,
) {
  const [lyrics, setLyrics] = useState<LyricsResult | null>(null)
  const [loading, setLoading] = useState(false)
  const [offsetSecs, setOffsetSecs] = useState(0)
  const lastTrackKey = useRef<string>('')

  const trackKey = `${artist}::${title}`

  const reload = useCallback(async () => {
    if (!title.trim()) {
      setLyrics(null)
      return
    }
    setLoading(true)
    try {
      const res = await invoke<LyricsResult>('fetch_lyrics', { artist, title })
      setLyrics(res)
    } catch {
      setLyrics(null)
    } finally {
      setLoading(false)
    }
  }, [artist, title])

  useEffect(() => {
    if (!hasSession) {
      lastTrackKey.current = ''
      setLyrics(null)
      setOffsetSecs(0)
      return
    }
    if (trackKey !== lastTrackKey.current) {
      lastTrackKey.current = trackKey
      setOffsetSecs(0)
      void reload()
    }
  }, [hasSession, trackKey, reload])

  const syncedLines = useMemo(
    () => (lyrics?.synced_lyrics ? parseLrc(lyrics.synced_lyrics) : []),
    [lyrics?.synced_lyrics],
  )

  const activeIndex = useMemo(() => {
    if (syncedLines.length === 0) return -1
    const adjustedPos = smoothPos + offsetSecs
    let idx = -1
    for (let i = 0; i < syncedLines.length; i++) {
      if (adjustedPos >= syncedLines[i].time - 0.15) {
        idx = i
      } else {
        break
      }
    }
    return idx
  }, [syncedLines, smoothPos, offsetSecs])

  const currentLine = activeIndex >= 0 ? syncedLines[activeIndex]?.text ?? null : null
  const nextLine =
    activeIndex >= 0 && activeIndex + 1 < syncedLines.length
      ? syncedLines[activeIndex + 1]?.text ?? null
      : null

  return {
    lyrics,
    syncedLines,
    activeIndex,
    currentLine,
    nextLine,
    loading,
    offsetSecs,
    setOffsetSecs,
    reload,
  }
}
