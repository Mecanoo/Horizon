import { AnimatePresence, motion } from 'framer-motion'
import { Bell, BellOff, RefreshCw, Trash2, X } from 'lucide-react'
import { useMemo, useState } from 'react'

export interface NotificationItem {
  id: number
  app: string
  app_id?: string
  title: string
  body: string
  icon?: string | null
  timestamp_ms: number
  unread?: boolean
}

interface Props {
  notifications: NotificationItem[]
  now: Date
  loading: boolean
  enabled: boolean
  onRefresh: () => void
  onOpenApp: (item: NotificationItem) => void
  onDismiss: (id: number) => void
  onClearAll: () => void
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

function AppGlyph({ app, className }: { app: string; className?: string }) {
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

function formatRelativeTime(timestampMs: number, nowMs: number): string {
  const diffSec = Math.max(0, Math.floor((nowMs - timestampMs) / 1000))
  if (diffSec < 45) return 'ahora'
  const diffMin = Math.floor(diffSec / 60)
  if (diffMin < 60) return `hace ${diffMin}m`
  const diffHr = Math.floor(diffMin / 60)
  if (diffHr < 24) return `hace ${diffHr}h`
  const d = new Date(timestampMs)
  const sameYear = d.getFullYear() === new Date(nowMs).getFullYear()
  return d.toLocaleDateString('es-ES', {
    day: 'numeric',
    month: 'short',
    ...(sameYear ? {} : { year: '2-digit' }),
  })
}

export function NotificationsTab({
  notifications,
  now,
  loading,
  enabled,
  onRefresh,
  onOpenApp,
  onDismiss,
  onClearAll,
}: Props) {
  const [selectedApp, setSelectedApp] = useState<string>('ALL')

  const apps = useMemo(() => {
    const counts = new Map<string, number>()
    for (const n of notifications) {
      counts.set(n.app, (counts.get(n.app) ?? 0) + 1)
    }
    return Array.from(counts.entries())
      .sort((a, b) => b[1] - a[1])
      .slice(0, 6)
  }, [notifications])

  const activeFilter =
    selectedApp !== 'ALL' && !apps.some(([name]) => name === selectedApp) ? 'ALL' : selectedApp

  const filtered = useMemo(() => {
    if (activeFilter === 'ALL') return notifications
    return notifications.filter((n) => n.app === activeFilter)
  }, [notifications, activeFilter])

  const nowMs = now.getTime()

  return (
    <div className="flex h-full flex-col gap-2.5">
      {/* Header */}
      <div className="optical-surface flex items-center justify-between rounded-[20px] px-4 py-3">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/12 bg-white/[0.06] text-white/85">
            {enabled ? <Bell className="h-4 w-4" /> : <BellOff className="h-4 w-4 text-white/45" />}
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h2 className="font-display text-sm font-semibold tracking-tight text-white">
                Notificaciones
              </h2>
              {notifications.length > 0 && (
                <span className="font-mono-chip rounded-full border border-white/12 bg-white/[0.07] px-1.5 py-[1px] text-[10px] tabular-nums text-white/70">
                  {notifications.length}
                </span>
              )}
            </div>
            <p className="text-[10.5px] text-white/45">
              {enabled ? 'Historial reciente de Windows' : 'Notificaciones desactivadas en ajustes'}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1">
          <motion.button
            whileTap={{ scale: 0.88 }}
            type="button"
            onClick={onRefresh}
            title="Actualizar historial"
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-white/60 transition hover:bg-white/12 hover:text-white"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? 'animate-spin' : ''}`} />
          </motion.button>
          {notifications.length > 0 && (
            <motion.button
              whileTap={{ scale: 0.9 }}
              type="button"
              onClick={onClearAll}
              title="Limpiar historial"
              className="flex h-7 cursor-pointer items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-2 text-[10.5px] font-medium text-white/60 transition hover:border-red-400/30 hover:bg-red-500/15 hover:text-red-200"
            >
              <Trash2 className="h-3 w-3" />
              <span>Limpiar</span>
            </motion.button>
          )}
        </div>
      </div>

      {/* App filter chips */}
      {apps.length > 1 && (
        <div
          onPointerDown={(e) => e.stopPropagation()}
          className="nusa-scroll flex shrink-0 items-center gap-1 overflow-x-auto pb-0.5"
        >
          <button
            type="button"
            onClick={() => setSelectedApp('ALL')}
            className={`shrink-0 cursor-pointer rounded-full border px-2.5 py-0.5 text-[10.5px] font-medium transition ${
              activeFilter === 'ALL'
                ? 'border-white/30 bg-white text-[#0B0C10]'
                : 'border-white/10 bg-white/[0.04] text-white/60 hover:bg-white/10 hover:text-white'
            }`}
          >
            Todas
          </button>
          {apps.map(([appName, count]) => {
            const active = activeFilter === appName
            return (
              <button
                key={appName}
                type="button"
                onClick={() => setSelectedApp(appName)}
                className={`flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[10.5px] font-medium transition ${
                  active
                    ? 'border-white/30 bg-white text-[#0B0C10]'
                    : 'border-white/10 bg-white/[0.04] text-white/65 hover:bg-white/10 hover:text-white'
                }`}
              >
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{
                    backgroundColor: active ? '#0B0C10' : getAppAccent(appName),
                  }}
                />
                <span>{appName}</span>
                <span
                  className={`font-mono-chip text-[9.5px] tabular-nums ${
                    active ? 'text-[#0B0C10]/65' : 'text-white/40'
                  }`}
                >
                  {count}
                </span>
              </button>
            )
          })}
        </div>
      )}

      {/* Notification list */}
      <div className="nusa-scroll min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-0.5">
        {filtered.length === 0 ? (
          <div className="optical-surface flex h-full flex-col items-center justify-center gap-2 rounded-[20px] px-6 text-center">
            <div className="flex h-10 w-10 items-center justify-center rounded-2xl border border-white/10 bg-white/[0.04] text-white/35">
              <Bell className="h-4.5 w-4.5" />
            </div>
            <div className="font-display text-xs font-medium text-white/75">
              Sin notificaciones recientes
            </div>
            <p className="max-w-[260px] text-[11px] leading-relaxed text-white/40">
              Las notificaciones de Discord, WhatsApp y Windows aparecerán guardadas aquí al
              instante.
            </p>
          </div>
        ) : (
          <AnimatePresence initial={false}>
            {filtered.map((item) => {
              const accent = getAppAccent(item.app)
              return (
                <motion.div
                  key={item.id}
                  initial={{ opacity: 0, y: 4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, height: 0, marginBottom: 0, paddingTop: 0, paddingBottom: 0 }}
                  transition={{ duration: 0.16, ease: 'easeOut' }}
                  onClick={() => onOpenApp(item)}
                  className="group optical-surface relative flex cursor-pointer items-start gap-2.5 overflow-hidden rounded-2xl px-3 py-2.5 transition hover:border-white/20 hover:bg-white/[0.08]"
                >
                  {/* Avatar / App Icon */}
                  <div className="relative mt-0.5 h-8 w-8 shrink-0">
                    {item.icon ? (
                      <img
                        src={item.icon}
                        alt={item.app}
                        className="h-8 w-8 rounded-full object-cover ring-1 ring-white/20"
                      />
                    ) : (
                      <div
                        className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/12"
                        style={{
                          backgroundColor: `${accent}20`,
                          color: accent,
                        }}
                      >
                        <AppGlyph app={item.app} className="h-4 w-4" />
                      </div>
                    )}
                    {item.icon && (
                      <div
                        className="absolute -right-0.5 -bottom-0.5 flex h-3.5 w-3.5 items-center justify-center rounded-full border border-[#0B0C10] text-white"
                        style={{ backgroundColor: accent }}
                      >
                        <AppGlyph app={item.app} className="h-2 w-2" />
                      </div>
                    )}
                  </div>

                  {/* Content */}
                  <div className="min-w-0 flex-1 pr-5">
                    <div className="flex items-center gap-1.5">
                      <span
                        className="font-mono-chip truncate text-[9.5px] uppercase tracking-[0.1em]"
                        style={{ color: accent }}
                      >
                        {item.app}
                      </span>
                      <span className="text-[9.5px] text-white/30">·</span>
                      <span className="font-mono-chip shrink-0 text-[9.5px] tabular-nums text-white/40">
                        {formatRelativeTime(item.timestamp_ms, nowMs)}
                      </span>
                      {item.unread && (
                        <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-[#34D399] shadow-[0_0_6px_rgba(52,211,153,0.9)]" />
                      )}
                    </div>
                    <div className="font-display truncate text-[12px] font-semibold text-white/95">
                      {item.title}
                    </div>
                    {item.body && (
                      <div className="line-clamp-2 text-[11px] leading-snug text-[#A1A6B3]">
                        {item.body}
                      </div>
                    )}
                  </div>

                  {/* Hover Dismiss */}
                  <button
                    type="button"
                    title="Quitar del historial"
                    onClick={(e) => {
                      e.stopPropagation()
                      onDismiss(item.id)
                    }}
                    className="absolute top-2 right-2 flex h-5 w-5 cursor-pointer items-center justify-center rounded-full text-white/35 opacity-0 transition hover:bg-white/14 hover:text-white group-hover:opacity-100"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </motion.div>
              )
            })}
          </AnimatePresence>
        )}
      </div>
    </div>
  )
}
