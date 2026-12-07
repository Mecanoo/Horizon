import { invoke } from '@tauri-apps/api/core'
import { useCallback, useEffect, useState } from 'react'
import type { LinkedCalendar } from './useSettings'

export interface CalendarEvent {
  id: string
  calendar_id: string
  calendar_name: string
  color: string
  title: string
  date: string // YYYY-MM-DD
  start_time: string | null
  end_time: string | null
  all_day: boolean
  location: string | null
}

export function useCalendarEvents(calendars: LinkedCalendar[]) {
  const [events, setEvents] = useState<CalendarEvent[]>([])
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const sync = useCallback(async () => {
    if (calendars.length === 0) {
      setEvents([])
      setError(null)
      return
    }
    setLoading(true)
    setError(null)
    try {
      const res = await invoke<CalendarEvent[]>('fetch_calendar_events', {
        sources: calendars,
      })
      setEvents(res)
    } catch (err) {
      setError(String(err))
    } finally {
      setLoading(false)
    }
  }, [calendars])

  useEffect(() => {
    void sync()
    if (calendars.length === 0) return
    const id = setInterval(() => void sync(), 10 * 60 * 1000)
    return () => clearInterval(id)
  }, [sync, calendars.length])

  return { events, loading, error, sync }
}
