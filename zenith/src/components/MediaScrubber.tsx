import { useCallback, useRef, useState } from 'react'

interface Props {
  positionSecs: number
  durationSecs: number
  onSeek: (targetSecs: number) => void
  compact?: boolean
}

function formatTime(secs: number): string {
  if (!Number.isFinite(secs) || secs < 0) return '0:00'
  const m = Math.floor(secs / 60)
  const s = Math.floor(secs % 60)
  return `${m}:${String(s).padStart(2, '0')}`
}

export function MediaScrubber({
  positionSecs,
  durationSecs,
  onSeek,
  compact = false,
}: Props) {
  const trackRef = useRef<HTMLDivElement | null>(null)
  const [dragging, setDragging] = useState(false)
  const [dragSecs, setDragSecs] = useState<number>(positionSecs)

  const canSeek = Number.isFinite(durationSecs) && durationSecs > 0
  const displayPos = dragging ? dragSecs : positionSecs
  const progressPct = canSeek
    ? Math.max(0, Math.min(100, (displayPos / durationSecs) * 100))
    : 0

  const computeSecondsFromClientX = useCallback(
    (clientX: number): number => {
      const el = trackRef.current
      if (!el || !canSeek) return 0
      const rect = el.getBoundingClientRect()
      if (rect.width <= 0) return 0
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width))
      return ratio * durationSecs
    },
    [canSeek, durationSecs],
  )

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.stopPropagation()
    if (!canSeek) return
    e.preventDefault()
    try {
      e.currentTarget.setPointerCapture(e.pointerId)
    } catch {
      // Ignore capture error if pointer lifted
    }
    const nextSecs = computeSecondsFromClientX(e.clientX)
    setDragging(true)
    setDragSecs(nextSecs)
  }

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return
    e.stopPropagation()
    setDragSecs(computeSecondsFromClientX(e.clientX))
  }

  const finishDrag = (e: React.PointerEvent<HTMLDivElement>, commit: boolean) => {
    if (!dragging) return
    e.stopPropagation()
    try {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId)
      }
    } catch {
      // Ignore
    }
    const finalSecs = computeSecondsFromClientX(e.clientX)
    setDragging(false)
    if (commit) {
      onSeek(finalSecs)
    }
  }

  return (
    <div
      onMouseDown={(e) => e.stopPropagation()}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      className="flex items-center gap-2"
    >
      <span
        className={`font-mono-chip shrink-0 tabular-nums transition-colors ${
          dragging ? 'text-white/95' : 'text-white/50'
        } ${compact ? 'w-7 text-[10px]' : 'w-8 text-[10px]'}`}
      >
        {formatTime(displayPos)}
      </span>

      <div
        ref={trackRef}
        role="slider"
        aria-label="Progreso de reproducción"
        aria-valuemin={0}
        aria-valuemax={Math.round(durationSecs)}
        aria-valuenow={Math.round(displayPos)}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={(e) => finishDrag(e, true)}
        onPointerCancel={(e) => finishDrag(e, false)}
        className={`group/scrub relative flex h-5 flex-1 touch-none select-none items-center ${
          canSeek ? 'cursor-pointer' : 'cursor-default opacity-60'
        }`}
      >
        {dragging && (
          <div
            style={{ left: `${progressPct}%` }}
            className="pointer-events-none absolute -top-5 -translate-x-1/2 rounded-md border border-white/15 bg-black/85 px-1.5 py-[1px] font-mono-chip text-[9.5px] font-medium tabular-nums text-white shadow-md backdrop-blur-md"
          >
            {formatTime(dragSecs)}
          </div>
        )}

        <div
          className={`relative w-full overflow-visible rounded-full bg-white/15 transition-all duration-150 ${
            dragging ? 'h-[6px]' : 'h-[4px] group-hover/scrub:h-[6px]'
          }`}
        >
          <div
            className="h-full rounded-full bg-gradient-to-r from-white/80 to-white shadow-[0_0_10px_rgba(255,255,255,0.65)]"
            style={{ width: `${progressPct}%` }}
          />

          {canSeek && (
            <div
              style={{ left: `${progressPct}%` }}
              className={`pointer-events-none absolute top-1/2 h-3 w-3 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_0_10px_rgba(255,255,255,0.95)] transition-all duration-150 ${
                dragging
                  ? 'scale-100 opacity-100'
                  : 'scale-50 opacity-0 group-hover/scrub:scale-100 group-hover/scrub:opacity-100'
              }`}
            />
          )}
        </div>
      </div>

      <span
        className={`font-mono-chip shrink-0 text-right tabular-nums text-white/50 ${
          compact ? 'w-7 text-[10px]' : 'w-8 text-[10px]'
        }`}
      >
        {formatTime(durationSecs)}
      </span>
    </div>
  )
}
