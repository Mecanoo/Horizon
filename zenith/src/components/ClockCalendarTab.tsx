import { motion } from 'framer-motion'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useMemo, useState } from 'react'
import type { CalendarEvent } from '../hooks/useCalendarEvents'

interface Props {
  now: Date
  use24Hour: boolean
  showSeconds: boolean
  events: CalendarEvent[]
  hasLinkedCalendars: boolean
}

const WEEKDAYS = ['L', 'M', 'X', 'J', 'V', 'S', 'D']

function toDateKey(year: number, month: number, day: number): string {
  return `${year}-${String(month + 1).padStart(2, '0')}-${String(day).padStart(2, '0')}`
}

export function ClockCalendarTab({
  now,
  use24Hour,
  showSeconds,
  events,
  hasLinkedCalendars,
}: Props) {
  const [viewDate, setViewDate] = useState(() => new Date(now.getFullYear(), now.getMonth(), 1))
  const todayKey = toDateKey(now.getFullYear(), now.getMonth(), now.getDate())
  const [selectedKey, setSelectedKey] = useState<string>(todayKey)

  const hhmm = now.toLocaleTimeString('es-ES', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: !use24Hour,
  })
  const seconds = now.getSeconds()
  const secPercent = ((seconds + 1) / 60) * 100

  const weekday = now.toLocaleDateString('es-ES', { weekday: 'long' })
  const dayMonth = now.toLocaleDateString('es-ES', { day: 'numeric', month: 'long' })
  const yearStr = now.getFullYear()

  const monthLabel = viewDate.toLocaleDateString('es-ES', {
    month: 'long',
    year: 'numeric',
  })

  const eventsByDate = useMemo(() => {
    const map = new Map<string, CalendarEvent[]>()
    for (const ev of events) {
      const list = map.get(ev.date)
      if (list) list.push(ev)
      else map.set(ev.date, [ev])
    }
    return map
  }, [events])

  const days = useMemo(() => {
    const year = viewDate.getFullYear()
    const month = viewDate.getMonth()
    const startOffset = (new Date(year, month, 1).getDay() + 6) % 7
    const daysInMonth = new Date(year, month + 1, 0).getDate()
    const prevMonthDate = new Date(year, month, 0)
    const prevYear = prevMonthDate.getFullYear()
    const prevMonth = prevMonthDate.getMonth()
    const prevMonthDays = prevMonthDate.getDate()
    const nextMonthDate = new Date(year, month + 1, 1)
    const nextYear = nextMonthDate.getFullYear()
    const nextMonth = nextMonthDate.getMonth()

    const cells: { day: number; key: string; currentMonth: boolean; isToday: boolean }[] = []

    for (let i = startOffset - 1; i >= 0; i--) {
      const d = prevMonthDays - i
      cells.push({
        day: d,
        key: toDateKey(prevYear, prevMonth, d),
        currentMonth: false,
        isToday: false,
      })
    }
    for (let d = 1; d <= daysInMonth; d++) {
      const key = toDateKey(year, month, d)
      cells.push({
        day: d,
        key,
        currentMonth: true,
        isToday: key === todayKey,
      })
    }
    const remaining = 42 - cells.length
    for (let d = 1; d <= remaining; d++) {
      cells.push({
        day: d,
        key: toDateKey(nextYear, nextMonth, d),
        currentMonth: false,
        isToday: false,
      })
    }
    return cells
  }, [viewDate, todayKey])

  const changeMonth = (delta: number) =>
    setViewDate((prev) => new Date(prev.getFullYear(), prev.getMonth() + delta, 1))
  const goToday = () => {
    setViewDate(new Date(now.getFullYear(), now.getMonth(), 1))
    setSelectedKey(todayKey)
  }

  const selectedEvents = eventsByDate.get(selectedKey) ?? []

  return (
    <div className="flex h-full flex-col gap-2.5">
      {/* Editorial Hero Clock */}
      <div className="optical-surface relative overflow-hidden rounded-[20px] px-5 py-3.5">
        <div className="flex items-end justify-between gap-4">
          <div className="flex items-baseline gap-1.5">
            <span className="font-display text-[42px] font-semibold leading-none tracking-[-0.04em] text-white tabular-nums">
              {hhmm}
            </span>
            {showSeconds && (
              <span className="font-mono-chip text-sm font-medium tabular-nums text-white/45">
                :{seconds.toString().padStart(2, '0')}
              </span>
            )}
          </div>

          <div className="text-right">
            <div className="font-display text-base font-medium capitalize leading-tight tracking-tight text-white">
              {weekday}
            </div>
            <div className="mt-0.5 text-xs text-[#A1A6B3]">
              {dayMonth} · <span className="tabular-nums text-white/50">{yearStr}</span>
            </div>
          </div>
        </div>

        {/* Hairline seconds progress */}
        <div className="mt-3 h-[2px] w-full overflow-hidden rounded-full bg-white/[0.08]">
          <div
            className="h-full rounded-full bg-white/70 transition-all duration-300"
            style={{ width: `${secPercent}%` }}
          />
        </div>
      </div>

      {/* Airy Optical Calendar */}
      <div className="optical-surface flex min-h-0 flex-1 flex-col rounded-[20px] p-3.5">
        <div className="mb-2 flex items-center justify-between">
          <span className="font-display text-sm font-medium capitalize tracking-tight text-white">
            {monthLabel}
          </span>
          <div className="flex items-center gap-1">
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.92 }}
              transition={{ type: 'spring', stiffness: 450, damping: 18 }}
              onClick={goToday}
              className="mr-1 cursor-pointer rounded-lg border border-white/12 bg-white/[0.06] px-2.5 py-0.5 text-[11px] font-medium text-white/80 transition hover:bg-white/14 hover:text-white"
            >
              Hoy
            </motion.button>
            <motion.button
              whileTap={{ scale: 0.85 }}
              onClick={() => changeMonth(-1)}
              className="cursor-pointer rounded-lg p-1 text-white/50 transition hover:bg-white/10 hover:text-white"
              aria-label="Mes anterior"
            >
              <ChevronLeft className="h-4 w-4" />
            </motion.button>
            <motion.button
              whileTap={{ scale: 0.85 }}
              onClick={() => changeMonth(1)}
              className="cursor-pointer rounded-lg p-1 text-white/50 transition hover:bg-white/10 hover:text-white"
              aria-label="Mes siguiente"
            >
              <ChevronRight className="h-4 w-4" />
            </motion.button>
          </div>
        </div>

        <div className="mb-1 grid grid-cols-7 gap-1 text-center">
          {WEEKDAYS.map((w) => (
            <div key={w} className="font-mono-chip text-[10px] font-medium text-[#666B78]">
              {w}
            </div>
          ))}
        </div>

        <div className="grid flex-1 grid-cols-7 gap-1 text-center">
          {days.map((cell) => {
            const dayEvents = eventsByDate.get(cell.key)
            const isSelected = cell.key === selectedKey && !cell.isToday
            return (
              <motion.button
                key={cell.key}
                type="button"
                onClick={() => setSelectedKey(cell.key)}
                whileHover={cell.currentMonth ? { scale: 1.12 } : undefined}
                transition={{ type: 'spring', stiffness: 480, damping: 16 }}
                className={`relative flex cursor-pointer flex-col items-center justify-center rounded-[10px] text-xs tabular-nums transition-colors ${
                  cell.isToday
                    ? 'bg-white font-semibold text-[#0B0C10] shadow-[0_2px_12px_rgba(255,255,255,0.28)]'
                    : isSelected
                      ? 'border border-white/30 bg-white/15 font-medium text-white'
                      : cell.currentMonth
                        ? 'text-white/85 hover:bg-white/[0.09]'
                        : 'text-white/20'
                }`}
              >
                <span>{cell.day}</span>
                {dayEvents && dayEvents.length > 0 && (
                  <span className="mt-0.5 flex items-center gap-0.5">
                    {dayEvents.slice(0, 3).map((ev) => (
                      <span
                        key={ev.id}
                        className={`h-1.5 w-1.5 rounded-full ${
                          cell.isToday ? 'ring-1 ring-[#0B0C10]/60' : ''
                        }`}
                        style={{
                          backgroundColor: ev.color,
                        }}
                      />
                    ))}
                  </span>
                )}
              </motion.button>
            )
          })}
        </div>

        {/* Linked Calendar Agenda Strip */}
        {hasLinkedCalendars && (
          <div
            onPointerDown={(e) => e.stopPropagation()}
            className="nusa-scroll mt-2 max-h-[62px] space-y-1 overflow-y-auto border-t border-white/10 pt-2 cursor-default"
          >
            {selectedEvents.length > 0 ? (
              selectedEvents.map((ev) => (
                <div
                  key={ev.id}
                  className="flex items-center justify-between gap-2 rounded-lg bg-white/[0.04] px-2 py-1 text-[11px]"
                >
                  <div className="flex min-w-0 items-center gap-1.5">
                    <span
                      className="h-1.5 w-1.5 shrink-0 rounded-full"
                      style={{ backgroundColor: ev.color }}
                    />
                    <span className="truncate font-medium text-white/90">{ev.title}</span>
                  </div>
                  <span className="font-mono-chip shrink-0 text-[10px] text-white/45">
                    {ev.all_day ? 'Todo el día' : ev.start_time}
                  </span>
                </div>
              ))
            ) : (
              <div className="text-center text-[10.5px] text-white/35">
                Sin eventos para este día
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  )
}
