import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Activity,
  AlertTriangle,
  AppWindow,
  ArrowLeft,
  ArrowUp,
  Brain,
  Check,
  Clipboard,
  Copy,
  Cpu,
  Eye,
  FileText,
  FolderSearch,
  Globe,
  Languages,
  Mic,
  MicOff,
  Monitor,
  Moon,
  Music,
  Power,
  RotateCw,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Square,
  SquarePen,
  Terminal,
  Timer,
  Volume2,
  VolumeX,
  X,
  Zap,
} from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import {
  type ActionIconKind,
  type AgyEventPayload,
  type AgyLiveState,
  type AgyMode,
  type ChatActionRecord,
  type HorizonActionResult,
  type PcContextPreview,
  QUICK_SUGGESTIONS,
  type ScreenCaptureResult,
  type SharedAgyChat,
  type SharedAgyMessage,
  type SuggestionIconKey,
  type ToolIconKind,
  getActionIconKind,
  getToolIconKind,
  normalizeLoadedMessages,
  parseHorizonActions,
  useVoiceDictation,
} from '../utils/agyAssistant'
import { readPersistentItem } from '../utils/persistentStore'

interface Props {
  initialPrompt?: string | null
  onBack: () => void
  onClose: () => void
  onCaptureGuard?: (capturing: boolean) => void
}

const LEGACY_CHAT_KEY = 'freedock_agy_chat_v1'
const PREFS_STORAGE_KEY = 'horizon_harbor_agy_prefs_v1'

function loadPrefs(): {
  mode: AgyMode
  includeContext: boolean
  includeClipboard: boolean
  autoApprove: boolean
} {
  const saved = readPersistentItem<{
    mode?: AgyMode
    includeContext?: boolean
    includeClipboard?: boolean
    autoApprove?: boolean
  }>(PREFS_STORAGE_KEY)
  return {
    mode: saved?.mode === 'deep' ? 'deep' : 'fast',
    includeContext: saved?.includeContext ?? true,
    includeClipboard: saved?.includeClipboard ?? false,
    autoApprove: saved?.autoApprove ?? true,
  }
}

function savePrefs(prefs: {
  mode: AgyMode
  includeContext: boolean
  includeClipboard: boolean
  autoApprove: boolean
}) {
  try {
    localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(prefs))
  } catch {
    // Ignore
  }
}

function ToolStatusIcon({ kind }: { kind: ToolIconKind }) {
  switch (kind) {
    case 'terminal':
      return <Terminal className="h-3 w-3" />
    case 'web':
      return <Globe className="h-3 w-3" />
    case 'vision':
      return <Eye className="h-3 w-3" />
    case 'files':
      return <FolderSearch className="h-3 w-3" />
    default:
      return <Sparkles className="h-3 w-3" />
  }
}

function ActionIcon({ kind }: { kind: ActionIconKind }) {
  switch (kind) {
    case 'volume':
      return <Volume2 className="h-3 w-3" />
    case 'mute':
      return <VolumeX className="h-3 w-3" />
    case 'dnd':
      return <Moon className="h-3 w-3" />
    case 'media':
      return <Music className="h-3 w-3" />
    case 'timer':
      return <Timer className="h-3 w-3" />
    case 'app':
      return <AppWindow className="h-3 w-3" />
    case 'close':
      return <X className="h-3 w-3" />
    case 'copy':
      return <Clipboard className="h-3 w-3" />
    case 'power':
      return <Power className="h-3 w-3" />
    default:
      return <Settings className="h-3 w-3" />
  }
}

function SuggestionIcon({ kind }: { kind: SuggestionIconKey }) {
  switch (kind) {
    case 'window':
      return <AppWindow className="h-3.5 w-3.5" />
    case 'languages':
      return <Languages className="h-3.5 w-3.5" />
    case 'fileText':
      return <FileText className="h-3.5 w-3.5" />
    case 'activity':
      return <Activity className="h-3.5 w-3.5" />
  }
}

function CodeBlock({ lang, code }: { lang: string; code: string }) {
  const [copied, setCopied] = useState(false)
  return (
    <div className="my-1.5 overflow-hidden rounded-xl border border-white/10 bg-black/45">
      <div className="flex items-center justify-between border-b border-white/[0.07] bg-white/[0.03] px-2.5 py-1">
        <span className="font-mono-chip text-[9.5px] text-white/40">{lang || 'code'}</span>
        <button
          type="button"
          onClick={() => {
            void navigator.clipboard?.writeText(code).then(() => {
              setCopied(true)
              window.setTimeout(() => setCopied(false), 1400)
            })
          }}
          className="flex cursor-pointer items-center gap-1 rounded px-1.5 py-0.5 text-[9.5px] text-white/55 transition hover:bg-white/10 hover:text-white"
        >
          {copied ? <Check className="h-2.5 w-2.5 text-[#34D399]" /> : <Copy className="h-2.5 w-2.5" />}
          {copied ? 'Copiado' : 'Copiar'}
        </button>
      </div>
      <pre className="nusa-scroll overflow-x-auto p-2.5 font-mono-chip text-[10.5px] leading-relaxed text-white/90 select-text">
        <code>{code}</code>
      </pre>
    </div>
  )
}

function renderInline(line: string, keyPrefix: string): React.ReactNode[] {
  const parts: React.ReactNode[] = []
  const tokenRe = /(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`|\[[^\]]+\]\(https?:\/\/[^\s)]+\))/g
  let last = 0
  let match: RegExpExecArray | null
  let idx = 0

  while ((match = tokenRe.exec(line)) !== null) {
    if (match.index > last) {
      parts.push(line.slice(last, match.index))
    }
    const tok = match[0]
    if (tok.startsWith('**') && tok.endsWith('**')) {
      parts.push(
        <strong key={`${keyPrefix}-b-${idx++}`} className="font-semibold text-white">
          {tok.slice(2, -2)}
        </strong>,
      )
    } else if (tok.startsWith('*') && tok.endsWith('*') && tok.length > 2) {
      parts.push(
        <em key={`${keyPrefix}-i-${idx++}`} className="italic text-white/85">
          {tok.slice(1, -1)}
        </em>,
      )
    } else if (tok.startsWith('`') && tok.endsWith('`')) {
      parts.push(
        <code
          key={`${keyPrefix}-c-${idx++}`}
          className="font-mono-chip rounded-md border border-white/10 bg-white/[0.09] px-1.5 py-[1px] text-[10.5px] text-white"
        >
          {tok.slice(1, -1)}
        </code>,
      )
    } else if (tok.startsWith('[')) {
      const mLink = /^\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)$/.exec(tok)
      if (mLink) {
        parts.push(
          <a
            key={`${keyPrefix}-a-${idx++}`}
            href={mLink[2]}
            target="_blank"
            rel="noreferrer"
            className="underline decoration-white/40 underline-offset-2 transition hover:text-white hover:decoration-white"
          >
            {mLink[1]}
          </a>,
        )
      } else {
        parts.push(tok)
      }
    }
    last = match.index + tok.length
  }

  if (last < line.length) {
    parts.push(line.slice(last))
  }
  return parts
}

function splitTableRow(rowLine: string): string[] {
  return rowLine
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split('|')
    .map((c) => c.trim())
}

function isTableSeparator(rowLine: string): boolean {
  const trimmed = rowLine.trim()
  if (!trimmed.includes('|')) return false
  const cells = splitTableRow(trimmed)
  return cells.length > 0 && cells.every((c) => /^:?-{2,}:?$/.test(c))
}

function SimpleMarkdown({ content }: { content: string }) {
  const segments: ({ type: 'text'; text: string } | { type: 'code'; lang: string; code: string })[] =
    []
  const fenceRe = /```([a-zA-Z0-9_-]*)\n([\s\S]*?)```/g
  let last = 0
  let m: RegExpExecArray | null

  while ((m = fenceRe.exec(content)) !== null) {
    if (m.index > last) {
      segments.push({ type: 'text', text: content.slice(last, m.index) })
    }
    segments.push({ type: 'code', lang: m[1] ?? '', code: m[2].replace(/\n$/, '') })
    last = m.index + m[0].length
  }
  if (last < content.length) {
    segments.push({ type: 'text', text: content.slice(last) })
  }

  return (
    <div className="space-y-1.5 text-[12px] leading-relaxed text-white/92 select-text">
      {segments.map((seg, sIdx) => {
        if (seg.type === 'code') {
          return <CodeBlock key={`cb-${sIdx}`} lang={seg.lang} code={seg.code} />
        }
        const lines = seg.text.split('\n')
        const nodes: React.ReactNode[] = []

        for (let i = 0; i < lines.length; i++) {
          const line = lines[i]
          const trimmed = line.trim()
          if (!trimmed) continue

          // Horizontal rule
          if (/^(?:---|\*\*\*|___)$/.test(trimmed)) {
            nodes.push(<hr key={`hr-${sIdx}-${i}`} className="my-1.5 border-white/10" />)
            continue
          }

          // Markdown table
          if (trimmed.includes('|') && i + 1 < lines.length && isTableSeparator(lines[i + 1])) {
            const headers = splitTableRow(trimmed)
            const bodyRows: string[][] = []
            i += 2
            while (i < lines.length && lines[i].trim().includes('|')) {
              bodyRows.push(splitTableRow(lines[i]))
              i++
            }
            i--
            nodes.push(
              <div
                key={`tbl-${sIdx}-${i}`}
                className="nusa-scroll my-1.5 overflow-x-auto rounded-lg border border-white/10"
              >
                <table className="w-full border-collapse text-left text-[10.5px]">
                  <thead>
                    <tr>
                      {headers.map((h, hIdx) => (
                        <th
                          key={hIdx}
                          className="border-b border-white/10 bg-white/[0.05] px-2 py-1 font-semibold text-white"
                        >
                          {renderInline(h, `th-${sIdx}-${i}-${hIdx}`)}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {bodyRows.map((row, rIdx) => (
                      <tr key={rIdx}>
                        {headers.map((_, cIdx) => (
                          <td
                            key={cIdx}
                            className="border-b border-white/[0.06] px-2 py-1 text-white/80"
                          >
                            {renderInline(row[cIdx] ?? '', `td-${sIdx}-${i}-${rIdx}-${cIdx}`)}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>,
            )
            continue
          }

          // Headings
          if (/^#{1,3}\s+/.test(trimmed)) {
            nodes.push(
              <div
                key={`h-${sIdx}-${i}`}
                className="font-display pt-1 text-[12.5px] font-semibold text-white"
              >
                {renderInline(trimmed.replace(/^#{1,3}\s+/, ''), `h-${sIdx}-${i}`)}
              </div>,
            )
            continue
          }

          // Blockquote
          if (/^>\s?/.test(trimmed)) {
            nodes.push(
              <blockquote
                key={`bq-${sIdx}-${i}`}
                className="my-1 border-l-2 border-white/25 pl-2.5 text-white/75"
              >
                {renderInline(trimmed.replace(/^>\s?/, ''), `bq-${sIdx}-${i}`)}
              </blockquote>,
            )
            continue
          }

          // Unordered list
          if (/^[-*•]\s+/.test(trimmed)) {
            nodes.push(
              <div key={`ul-${sIdx}-${i}`} className="flex items-start gap-1.5 pl-1">
                <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-white/45" />
                <span className="min-w-0 flex-1">
                  {renderInline(trimmed.replace(/^[-*•]\s+/, ''), `ul-${sIdx}-${i}`)}
                </span>
              </div>,
            )
            continue
          }

          // Ordered list
          const ordMatch = /^(\d+)\.\s+(.+)$/.exec(trimmed)
          if (ordMatch) {
            nodes.push(
              <div key={`ol-${sIdx}-${i}`} className="flex items-start gap-1.5 pl-1">
                <span className="font-mono-chip shrink-0 text-[10.5px] text-white/45 tabular-nums">
                  {ordMatch[1]}.
                </span>
                <span className="min-w-0 flex-1">
                  {renderInline(ordMatch[2], `ol-${sIdx}-${i}`)}
                </span>
              </div>,
            )
            continue
          }

          nodes.push(
            <p key={`p-${sIdx}-${i}`} className="leading-relaxed">
              {renderInline(line, `p-${sIdx}-${i}`)}
            </p>,
          )
        }

        return (
          <div key={`tx-${sIdx}`} className="space-y-1">
            {nodes}
          </div>
        )
      })}
    </div>
  )
}

function ActionChips({
  msgId,
  actions,
  onConfirm,
  onCancel,
}: {
  msgId: string
  actions: ChatActionRecord[]
  onConfirm: (msgId: string, act: ChatActionRecord) => void
  onCancel: (msgId: string, actionId: string) => void
}) {
  if (actions.length === 0) return null

  return (
    <div className="flex flex-wrap gap-1.5 pt-1">
      {actions.map((act) => {
        const iconKind = getActionIconKind(act.payload)

        if (act.status === 'done') {
          return (
            <motion.span
              key={act.id}
              initial={{ opacity: 0, scale: 0.92 }}
              animate={{ opacity: 1, scale: 1 }}
              transition={{ type: 'spring', stiffness: 420, damping: 24 }}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[#34D399]/30 bg-[#34D399]/10 px-2.5 py-0.5 text-[10px] font-medium text-[#34D399] shadow-[inset_0_1px_0_rgba(255,255,255,0.12)]"
            >
              <ActionIcon kind={iconKind} />
              <span>{act.summary ?? act.label}</span>
              <Check className="h-2.5 w-2.5 opacity-90" />
            </motion.span>
          )
        }

        if (act.status === 'cancelled') {
          return (
            <span
              key={act.id}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.03] px-2.5 py-0.5 text-[10px] text-white/40 line-through"
            >
              <ActionIcon kind={iconKind} />
              {act.label}
            </span>
          )
        }

        if (act.status === 'error') {
          return (
            <span
              key={act.id}
              className="inline-flex items-center gap-1.5 rounded-xl border border-red-400/25 bg-red-500/12 px-2.5 py-0.5 text-[10px] text-red-200"
            >
              <AlertTriangle className="h-3 w-3 shrink-0" />
              {act.summary ?? 'Error'}
            </span>
          )
        }

        if (act.status === 'confirm') {
          return (
            <motion.div
              key={act.id}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              className="flex items-center gap-2 rounded-xl border border-amber-400/30 bg-amber-500/[0.09] px-2.5 py-1 text-[10.5px] shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]"
            >
              <span className="flex items-center gap-1.5 font-medium text-amber-100">
                <span className="text-amber-300">
                  <ActionIcon kind={iconKind} />
                </span>
                {act.label}
              </span>
              <div className="flex items-center gap-1 pl-1">
                <button
                  type="button"
                  onClick={() => onConfirm(msgId, act)}
                  className="cursor-pointer rounded-lg bg-amber-400/90 px-2 py-0.5 text-[9.5px] font-semibold text-[#0B0C10] transition hover:bg-amber-300"
                >
                  Ejecutar
                </button>
                <button
                  type="button"
                  onClick={() => onCancel(msgId, act.id)}
                  className="cursor-pointer rounded-lg border border-white/12 bg-white/[0.06] px-2 py-0.5 text-[9.5px] text-white/70 transition hover:bg-white/12 hover:text-white"
                >
                  Cancelar
                </button>
              </div>
            </motion.div>
          )
        }

        return (
          <span
            key={act.id}
            className="inline-flex items-center gap-1.5 rounded-xl border border-white/12 bg-white/[0.06] px-2.5 py-0.5 text-[10px] text-white/70"
          >
            <ActionIcon kind={iconKind} />
            {act.label}…
          </span>
        )
      })}
    </div>
  )
}

export function AgyQuickChat({ initialPrompt, onBack, onClose, onCaptureGuard }: Props) {
  const [initialPrefs] = useState(loadPrefs)
  const [messages, setMessages] = useState<SharedAgyMessage[]>([])
  const [conversationId, setConversationId] = useState<string | null>(null)
  const [mode, setMode] = useState<AgyMode>(initialPrefs.mode)
  const [includeContext, setIncludeContext] = useState(initialPrefs.includeContext)
  const [includeClipboard, setIncludeClipboard] = useState(initialPrefs.includeClipboard)
  const [autoApprove, setAutoApprove] = useState(initialPrefs.autoApprove)
  const [input, setInput] = useState('')
  const [attachment, setAttachment] = useState<ScreenCaptureResult | null>(null)
  const [capturing, setCapturing] = useState(false)
  const [isStreaming, setIsStreaming] = useState(false)
  const [liveStatus, setLiveStatus] = useState<string | null>(null)
  const [liveTool, setLiveTool] = useState<string | null>(null)
  const [elapsedSec, setElapsedSec] = useState(0)
  const [copiedMsgId, setCopiedMsgId] = useState<string | null>(null)
  const [pcPreview, setPcPreview] = useState<PcContextPreview | null>(null)
  const [optionsOpen, setOptionsOpen] = useState(false)

  const scrollRef = useRef<HTMLDivElement | null>(null)
  const textareaRef = useRef<HTMLTextAreaElement | null>(null)
  const optionsMenuRef = useRef<HTMLDivElement | null>(null)
  const convIdRef = useRef<string | null>(null)
  const modeRef = useRef<AgyMode>(initialPrefs.mode)
  const rawBufferRef = useRef<string>('')
  const chatVersionRef = useRef<number>(0)
  const hydratedRef = useRef<boolean>(false)
  const sentInitialRef = useRef(false)
  const isStreamingRef = useRef(false)
  const streamStartRef = useRef<number | null>(null)
  const executedActionsRef = useRef<Set<string>>(new Set())

  convIdRef.current = conversationId
  modeRef.current = mode
  isStreamingRef.current = isStreaming

  const voice = useVoiceDictation((transcript) => {
    setInput(transcript)
  })

  useEffect(() => {
    savePrefs({ mode, includeContext, includeClipboard, autoApprove })
  }, [mode, includeContext, includeClipboard, autoApprove])

  useEffect(() => {
    if (!optionsOpen) return
    const handlePointerDown = (e: PointerEvent) => {
      if (optionsMenuRef.current && !optionsMenuRef.current.contains(e.target as Node)) {
        setOptionsOpen(false)
      }
    }
    window.addEventListener('pointerdown', handlePointerDown)
    return () => window.removeEventListener('pointerdown', handlePointerDown)
  }, [optionsOpen])

  useEffect(() => {
    if (!isStreaming) {
      streamStartRef.current = null
      setElapsedSec(0)
      setLiveTool(null)
      return
    }
    const startedAt = streamStartRef.current ?? Date.now()
    streamStartRef.current = startedAt
    setElapsedSec(Math.max(0, (Date.now() - startedAt) / 1000))
    const timer = window.setInterval(() => {
      setElapsedSec(Math.max(0, (Date.now() - startedAt) / 1000))
    }, 200)
    return () => window.clearInterval(timer)
  }, [isStreaming])

  useEffect(() => {
    const el = textareaRef.current
    if (!el) return
    el.style.height = 'auto'
    el.style.height = `${Math.min(el.scrollHeight, 72)}px`
  }, [input])

  const persistSharedChat = useCallback(
    (nextMessages: SharedAgyMessage[], nextConvId: string | null, nextMode: AgyMode) => {
      if (!hydratedRef.current) return
      const nextVersion = Math.max(Date.now(), chatVersionRef.current + 1)
      chatVersionRef.current = nextVersion
      const compact = nextMessages.slice(-60).map(({ preview: _p, ...rest }) => rest)
      void invoke<number>('save_shared_agy_chat', {
        chat: {
          version: nextVersion,
          conversation_id: nextConvId,
          mode: nextMode,
          messages: compact,
        },
      }).catch(() => {})
    },
    [],
  )

  const updateActionRecord = useCallback(
    (msgId: string, actionId: string, patch: Partial<ChatActionRecord>) => {
      setMessages((prev) => {
        const next = prev.map((m) => {
          if (m.id !== msgId || !m.actions) return m
          return {
            ...m,
            actions: m.actions.map((a) => (a.id === actionId ? { ...a, ...patch } : a)),
          }
        })
        persistSharedChat(next, convIdRef.current, modeRef.current)
        return next
      })
    },
    [persistSharedChat],
  )

  const executeSingleAction = useCallback(
    async (msgId: string, act: ChatActionRecord) => {
      const kind = String(act.payload.type ?? '')
      if (kind === 'copy_text' && typeof act.payload.text === 'string') {
        void navigator.clipboard?.writeText(act.payload.text).catch(() => {})
      }
      try {
        const res = await invoke<HorizonActionResult>('execute_horizon_action', {
          action: act.payload,
        })
        updateActionRecord(msgId, act.id, {
          status: 'done',
          summary: res.summary || act.label,
        })
      } catch (err) {
        updateActionRecord(msgId, act.id, {
          status: 'error',
          summary: String(err),
        })
      }
    },
    [updateActionRecord],
  )

  const executeSingleActionRef = useRef(executeSingleAction)
  executeSingleActionRef.current = executeSingleAction

  const sendPrompt = useCallback(
    async (
      text: string,
      opts?: { capture?: ScreenCaptureResult | null; forceClipboard?: boolean },
    ) => {
      const trimmed = text.trim()
      const currentAtt = opts?.capture !== undefined ? opts.capture : attachment
      if ((!trimmed && !currentAtt) || isStreamingRef.current) return

      if (voice.listening) voice.stop()
      setOptionsOpen(false)
      rawBufferRef.current = ''
      if (opts?.capture === undefined) {
        setAttachment(null)
      }
      setLiveTool(null)
      setLiveStatus('Conectando…')
      streamStartRef.current = Date.now()
      setIsStreaming(true)

      const userMsg: SharedAgyMessage = {
        id: `u-${Date.now()}`,
        role: 'user',
        text: trimmed || '¿Qué ves en mi pantalla?',
        preview: currentAtt?.preview,
      }
      const placeholder: SharedAgyMessage = {
        id: `a-${Date.now() + 1}`,
        role: 'assistant',
        text: '',
      }

      setMessages((prev) => {
        const next = [...prev, userMsg, placeholder]
        persistSharedChat(next, convIdRef.current, modeRef.current)
        return next
      })

      try {
        await invoke('send_agy_message', {
          prompt: trimmed,
          conversationId: convIdRef.current,
          model: null,
          mode: modeRef.current,
          attachmentPath: currentAtt?.path ?? null,
          includeContext,
          includeClipboard: opts?.forceClipboard ?? includeClipboard,
          autoApprove,
          extraContext: null,
        })
      } catch (err) {
        setLiveStatus(null)
        setLiveTool(null)
        setIsStreaming(false)
        setMessages((prev) => {
          const next: SharedAgyMessage[] = [
            ...prev.filter((m) => !(m.role === 'assistant' && m.text === '')),
            { id: `e-${Date.now()}`, role: 'error', text: String(err) },
          ]
          persistSharedChat(next, convIdRef.current, modeRef.current)
          return next
        })
      }
    },
    [attachment, includeContext, includeClipboard, autoApprove, persistSharedChat, voice],
  )

  // Hydrate shared chat, pre-warm worker, and handle initial prompt AFTER disk hydration
  useEffect(() => {
    let active = true
    textareaRef.current?.focus()

    void invoke<PcContextPreview>('get_pc_context_preview')
      .then((p) => {
        if (active) setPcPreview(p)
      })
      .catch(() => {})

    void Promise.all([
      invoke<SharedAgyChat>('load_shared_agy_chat'),
      invoke<AgyLiveState>('get_agy_live_state').catch(() => null),
    ])
      .then(([shared, live]) => {
        if (!active) return
        if (shared && shared.version > chatVersionRef.current) {
          chatVersionRef.current = shared.version
          setMessages(
            Array.isArray(shared.messages) ? normalizeLoadedMessages(shared.messages.slice(-60)) : [],
          )
          const nextCid = shared.conversation_id ?? null
          setConversationId(nextCid)
          convIdRef.current = nextCid
          if (shared.mode === 'fast' || shared.mode === 'deep') {
            setMode(shared.mode)
            modeRef.current = shared.mode
          }
          hydratedRef.current = true
        } else {
          const legacy = readPersistentItem<{
            messages?: SharedAgyMessage[]
            conversationId?: string | null
          }>(LEGACY_CHAT_KEY)
          hydratedRef.current = true
          if (legacy?.messages?.length) {
            const legacyCid = legacy.conversationId ?? null
            setMessages(legacy.messages.slice(-60))
            setConversationId(legacyCid)
            convIdRef.current = legacyCid
            persistSharedChat(legacy.messages.slice(-60), legacyCid, modeRef.current)
          }
        }

        if (live?.streaming) {
          if (live.conversation_id) {
            setConversationId(live.conversation_id)
            convIdRef.current = live.conversation_id
          }
          streamStartRef.current = live.started_at_ms ?? Date.now()
          rawBufferRef.current = live.partial_text ?? ''
          setLiveStatus(live.status ?? 'Pensando…')
          setLiveTool(live.tool ?? null)
          setIsStreaming(true)
          const parsed = live.partial_text ? parseHorizonActions(live.partial_text) : null
          setMessages((prev) => {
            const last = prev[prev.length - 1]
            if (last && last.role === 'assistant') {
              return parsed ? [...prev.slice(0, -1), { ...last, text: parsed.cleanText }] : prev
            }
            return [
              ...prev,
              { id: `a-${Date.now()}`, role: 'assistant', text: parsed ? parsed.cleanText : '' },
            ]
          })
          return
        }

        if (initialPrompt && !sentInitialRef.current) {
          sentInitialRef.current = true
          void sendPrompt(initialPrompt)
        } else {
          void invoke('warm_agy_worker', {
            conversationId: convIdRef.current,
            model: null,
            mode: modeRef.current,
            autoApprove,
          }).catch(() => {})
        }
      })
      .catch(() => {
        hydratedRef.current = true
        if (initialPrompt && !sentInitialRef.current) {
          sentInitialRef.current = true
          void sendPrompt(initialPrompt)
        }
      })

    return () => {
      active = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPrompt])

  useEffect(() => {
    if (!hydratedRef.current || isStreamingRef.current) return
    const timer = window.setTimeout(() => {
      if (!isStreamingRef.current) {
        void invoke('warm_agy_worker', {
          conversationId: convIdRef.current,
          model: null,
          mode,
          autoApprove,
        }).catch(() => {})
      }
    }, 120)
    return () => window.clearTimeout(timer)
  }, [mode, autoApprove])

  useEffect(() => {
    const poll = window.setInterval(() => {
      if (!hydratedRef.current || isStreamingRef.current) return
      void invoke<SharedAgyChat>('load_shared_agy_chat')
        .then((shared) => {
          if (isStreamingRef.current) return
          if (shared && shared.version > chatVersionRef.current) {
            chatVersionRef.current = shared.version
            setMessages(
              Array.isArray(shared.messages) ? normalizeLoadedMessages(shared.messages.slice(-60)) : [],
            )
            const nextCid = shared.conversation_id ?? null
            setConversationId(nextCid)
            convIdRef.current = nextCid
            if (shared.mode === 'fast' || shared.mode === 'deep') {
              setMode(shared.mode)
              modeRef.current = shared.mode
            }
          }
        })
        .catch(() => {})
    }, 2500)
    return () => window.clearInterval(poll)
  }, [])

  useEffect(() => {
    const el = scrollRef.current
    if (el) {
      el.scrollTop = el.scrollHeight
    }
  }, [messages, isStreaming, liveStatus])

  useEffect(() => {
    const unlistenPromise = listen<AgyEventPayload>('agy-event', (event) => {
      const p = event.payload
      if (p.conversation_id) {
        setConversationId(p.conversation_id)
        convIdRef.current = p.conversation_id
      }
      if (p.kind === 'status' && p.text) {
        setLiveStatus(p.text)
        setLiveTool(p.tool ?? null)
      } else if (p.kind === 'delta' && p.text) {
        setLiveStatus(null)
        setLiveTool(null)
        rawBufferRef.current += p.text
        const parsed = parseHorizonActions(rawBufferRef.current)
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant') {
            return [...prev.slice(0, -1), { ...last, text: parsed.cleanText }]
          }
          return [
            ...prev,
            { id: `a-${Date.now()}`, role: 'assistant', text: parsed.cleanText },
          ]
        })
      } else if (p.kind === 'done') {
        const finalRaw = p.text && p.text.trim().length > 0 ? p.text : rawBufferRef.current
        rawBufferRef.current = ''
        setLiveStatus(null)
        setLiveTool(null)
        setIsStreaming(false)

        let finalizedId = `a-${Date.now()}`
        let autoActions: ChatActionRecord[] = []
        let snapshot: SharedAgyMessage[] = []
        const nextCid = p.conversation_id ?? convIdRef.current

        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant') {
            finalizedId = last.id
          }
          const parsed = parseHorizonActions(finalRaw, finalizedId)
          autoActions = parsed.actions.filter((a) => !a.requiresConfirm)

          if (last && last.role === 'assistant') {
            snapshot = [
              ...prev.slice(0, -1),
              {
                ...last,
                text: parsed.cleanText || last.text,
                actions: parsed.actions,
              },
            ]
          } else {
            snapshot = [
              ...prev,
              {
                id: finalizedId,
                role: 'assistant',
                text: parsed.cleanText,
                actions: parsed.actions,
              },
            ]
          }
          return snapshot
        })

        window.setTimeout(() => {
          persistSharedChat(snapshot, nextCid ?? null, modeRef.current)
          for (const act of autoActions) {
            if (executedActionsRef.current.has(act.id)) continue
            executedActionsRef.current.add(act.id)
            void executeSingleActionRef.current(finalizedId, act)
          }
        }, 0)
      } else if (p.kind === 'stopped') {
        rawBufferRef.current = ''
        setLiveStatus(null)
        setLiveTool(null)
        setIsStreaming(false)
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          const next =
            last && last.role === 'assistant' && !last.text.trim()
              ? [...prev.slice(0, -1), { ...last, text: '_Detenido._' }]
              : prev
          persistSharedChat(next, p.conversation_id ?? convIdRef.current, modeRef.current)
          return next
        })
      } else if (p.kind === 'error') {
        rawBufferRef.current = ''
        setLiveStatus(null)
        setLiveTool(null)
        setIsStreaming(false)
        setMessages((prev) => {
          const trimmedPrev =
            prev.length > 0 &&
            prev[prev.length - 1].role === 'assistant' &&
            !prev[prev.length - 1].text.trim()
              ? prev.slice(0, -1)
              : prev
          const next: SharedAgyMessage[] = [
            ...trimmedPrev,
            {
              id: `e-${Date.now()}`,
              role: 'error',
              text: p.error || 'Error comunicando con Antigravity',
            },
          ]
          persistSharedChat(next, p.conversation_id ?? convIdRef.current, modeRef.current)
          return next
        })
      }
    })
    return () => {
      void unlistenPromise.then((u) => u())
    }
  }, [persistSharedChat])

  const captureForAgy = async (kind: 'screen' | 'window', autoPrompt?: string) => {
    if (capturing || isStreaming) return
    setCapturing(true)
    onCaptureGuard?.(true)
    try {
      const cmd = kind === 'window' ? 'capture_window_for_agy' : 'capture_screen_for_agy'
      const res = await invoke<ScreenCaptureResult>(cmd)
      if (autoPrompt) {
        await sendPrompt(autoPrompt, { capture: res })
        return
      }
      setAttachment(res)
    } catch (err) {
      setMessages((prev) => [
        ...prev,
        { id: `e-${Date.now()}`, role: 'error', text: `Error capturando: ${String(err)}` },
      ])
    } finally {
      setCapturing(false)
      window.setTimeout(() => {
        onCaptureGuard?.(false)
        textareaRef.current?.focus()
      }, 280)
    }
  }

  const handleSubmit = () => {
    if (isStreaming || (!input.trim() && !attachment)) return
    const next = input
    setInput('')
    void sendPrompt(next)
  }

  const handleStop = () => {
    if (!isStreaming) return
    setLiveStatus('Deteniendo…')
    void invoke('stop_agy_message').catch(() => {})
  }

  const handleNewChat = () => {
    if (isStreaming) return
    rawBufferRef.current = ''
    executedActionsRef.current.clear()
    setMessages([])
    setConversationId(null)
    convIdRef.current = null
    setLiveStatus(null)
    setLiveTool(null)
    persistSharedChat([], null, modeRef.current)
    void invoke('reset_agy_worker', {
      model: null,
      mode: modeRef.current,
      autoApprove,
    }).catch(() => {})
    textareaRef.current?.focus()
  }

  const handleQuickChip = (chip: (typeof QUICK_SUGGESTIONS)[number]) => {
    if (isStreaming || capturing) return
    if (chip.action === 'capture_window') {
      void captureForAgy('window', chip.prompt)
      return
    }
    void sendPrompt(chip.prompt, {
      forceClipboard: chip.includeClipboard ?? includeClipboard,
    })
  }

  const handleCopyMessage = (msgId: string, text: string) => {
    void navigator.clipboard?.writeText(text).then(() => {
      setCopiedMsgId(msgId)
      window.setTimeout(() => setCopiedMsgId((curr) => (curr === msgId ? null : curr)), 1500)
    })
  }

  const handleRetryMessage = (idx: number) => {
    if (isStreaming) return
    for (let i = idx - 1; i >= 0; i--) {
      if (messages[i]?.role === 'user' && messages[i].text.trim()) {
        void sendPrompt(messages[i].text)
        return
      }
    }
  }

  const activeAppName = pcPreview?.active_window?.split(' — ')[0]?.trim() || null
  const hasActiveContext = includeContext || includeClipboard

  return (
    <div
      onKeyDown={(e) => {
        if (e.key === 'Escape' || e.key === 'F23' || e.code === 'F23' || e.keyCode === 134) {
          e.preventDefault()
          e.stopPropagation()
          if (e.key === 'Escape' && optionsOpen) {
            setOptionsOpen(false)
            return
          }
          onClose()
        }
      }}
      onClick={(e) => e.stopPropagation()}
      className="relative flex h-[376px] w-[480px] flex-col px-3.5 py-3 text-white"
    >
      {/* Minimal Header */}
      <div className="relative z-10 flex items-center justify-between gap-2 border-b border-white/[0.07] pb-2">
        <div className="flex min-w-0 items-center gap-2">
          <button
            type="button"
            onClick={onBack}
            title="Volver al buscador"
            aria-label="Volver al buscador"
            className="flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-lg text-white/60 transition hover:bg-white/[0.08] hover:text-white"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
          </button>
          <div className="flex min-w-0 items-center gap-2">
            <span
              className={`h-2 w-2 shrink-0 rounded-full ${
                isStreaming ? 'animate-pulse bg-amber-400' : ''
              }`}
              style={
                !isStreaming
                  ? {
                      backgroundColor: conversationId
                        ? 'var(--win-accent-light)'
                        : 'rgba(255,255,255,0.35)',
                    }
                  : undefined
              }
            />
            <span className="font-display text-[13px] font-semibold tracking-tight text-white">
              Antigravity
            </span>
            {isStreaming && (
              <span className="font-mono-chip truncate text-[10px] text-white/50">
                {liveStatus ?? 'Pensando…'}
              </span>
            )}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={() => setMode((m) => (m === 'fast' ? 'deep' : 'fast'))}
            disabled={isStreaming}
            title="Cambiar entre modo Rápido y Profundo"
            style={
              mode === 'fast'
                ? {
                    borderColor: 'rgba(var(--win-accent-light-rgb), 0.3)',
                    backgroundColor: 'rgba(var(--win-accent-rgb), 0.16)',
                    color: 'var(--win-accent-light)',
                  }
                : undefined
            }
            className={`flex h-6 cursor-pointer items-center gap-1 rounded-md border px-2 text-[10.5px] font-medium transition disabled:opacity-45 ${
              mode === 'fast'
                ? 'hover:brightness-110'
                : 'border-white/[0.12] bg-white/[0.07] text-white hover:bg-white/[0.12]'
            }`}
          >
            {mode === 'fast' ? (
              <>
                <Zap className="h-3 w-3" />
                <span>Rápido</span>
              </>
            ) : (
              <>
                <Brain className="h-3 w-3" />
                <span>Profundo</span>
              </>
            )}
          </button>

          {messages.length > 0 && (
            <button
              type="button"
              onClick={handleNewChat}
              disabled={isStreaming}
              title="Nueva conversación"
              aria-label="Nueva conversación"
              className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg text-white/55 transition hover:bg-white/[0.08] hover:text-white disabled:opacity-35"
            >
              <SquarePen className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Messages Stage */}
      <div
        ref={scrollRef}
        className="nusa-scroll relative z-10 min-h-0 flex-1 space-y-3 overflow-y-auto px-0.5 py-2.5"
      >
        {messages.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-3.5 px-2">
            <div
              className="relative flex h-9 w-9 items-center justify-center rounded-xl border"
              style={{
                borderColor: 'rgba(var(--win-accent-light-rgb), 0.32)',
                backgroundColor: 'rgba(var(--win-accent-rgb), 0.16)',
                color: 'var(--win-accent-light)',
              }}
            >
              <Sparkles className="h-4 w-4" />
            </div>

            <p className="font-display text-[14.5px] font-semibold tracking-tight text-white">
              ¿En qué te ayudo?
            </p>

            <div className="grid w-full max-w-[380px] grid-cols-2 gap-1.5">
              {QUICK_SUGGESTIONS.map((chip) => {
                let tooltip = chip.subtitle
                if (chip.id === 'win' && activeAppName) {
                  tooltip = `Ventana: ${activeAppName}`
                } else if (
                  (chip.id === 'translate' || chip.id === 'summarize') &&
                  pcPreview &&
                  pcPreview.clipboard_chars > 0
                ) {
                  tooltip = `${pcPreview.clipboard_chars} caracteres en portapapeles`
                }

                return (
                  <motion.button
                    key={chip.id}
                    type="button"
                    whileHover={{ scale: 1.015 }}
                    whileTap={{ scale: 0.97 }}
                    onClick={() => handleQuickChip(chip)}
                    title={tooltip}
                    className="optical-surface flex cursor-pointer items-center gap-2 rounded-lg px-3 py-2 text-left text-[11px] font-medium text-white/85 transition hover:border-white/[0.16] hover:bg-white/[0.08] hover:text-white"
                  >
                    <span style={{ color: 'var(--win-accent-light)' }}>
                      <SuggestionIcon kind={chip.iconKey} />
                    </span>
                    <span className="truncate">{chip.label}</span>
                  </motion.button>
                )
              })}
            </div>
          </div>
        ) : (
          messages.map((msg, idx) => {
            if (msg.role === 'user') {
              return (
                <div key={msg.id} className="flex justify-end">
                  <div className="max-w-[82%] space-y-1.5 rounded-[20px] rounded-br-[6px] border border-white/[0.15] bg-white/[0.11] px-3.5 py-2 text-[12px] leading-relaxed whitespace-pre-wrap text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.18)] select-text">
                    {msg.preview && (
                      <img
                        src={msg.preview}
                        alt="Captura"
                        className="max-h-20 rounded-lg border border-white/15 object-cover"
                      />
                    )}
                    <div>{msg.text}</div>
                  </div>
                </div>
              )
            }

            if (msg.role === 'error') {
              return (
                <div
                  key={msg.id}
                  className="flex items-start gap-2 rounded-2xl border border-red-400/25 bg-red-500/12 px-3 py-2 text-[11px] text-red-200 select-text"
                >
                  <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-red-300" />
                  <div className="min-w-0 flex-1">{msg.text}</div>
                </div>
              )
            }

            const isLastMsg = idx === messages.length - 1
            const showActivityPill =
              isStreaming && isLastMsg && (!msg.text || Boolean(liveTool))

            return (
              <div key={msg.id} className="group flex items-start gap-2.5 py-0.5 select-text">
                <div className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-[#34D399]/25 bg-[#34D399]/10">
                  <Sparkles
                    className={`h-3 w-3 ${
                      isStreaming && isLastMsg ? 'animate-pulse text-[#34D399]' : 'text-[#34D399]/90'
                    }`}
                  />
                </div>

                <div className="min-w-0 flex-1 space-y-1.5">
                  {msg.text ? <SimpleMarkdown content={msg.text} /> : null}

                  {showActivityPill && (
                    <div className="inline-flex items-center gap-2 rounded-full border border-white/12 bg-white/[0.06] px-2.5 py-0.5 shadow-[inset_0_1px_0_rgba(255,255,255,0.12)]">
                      <span className="text-[#34D399]">
                        <ToolStatusIcon kind={getToolIconKind(liveTool)} />
                      </span>
                      <span className="agy-shimmer-text text-[10.5px] font-medium">
                        {liveStatus ?? 'Pensando…'}
                      </span>
                      {elapsedSec >= 0.2 && (
                        <span className="font-mono-chip text-[9.5px] text-white/40 tabular-nums">
                          {elapsedSec.toFixed(1)}s
                        </span>
                      )}
                    </div>
                  )}

                  {msg.actions && msg.actions.length > 0 && (
                    <ActionChips
                      msgId={msg.id}
                      actions={msg.actions}
                      onConfirm={(mid, act) => void executeSingleAction(mid, act)}
                      onCancel={(mid, aid) => updateActionRecord(mid, aid, { status: 'cancelled' })}
                    />
                  )}

                  {!isStreaming &&
                    !msg.text.trim() &&
                    !(msg.actions && msg.actions.length > 0) && (
                      <div className="flex items-center gap-2 text-[10.5px] text-white/50">
                        <span>Sin respuesta</span>
                        <button
                          type="button"
                          onClick={() => handleRetryMessage(idx)}
                          className="inline-flex cursor-pointer items-center gap-1 rounded-lg border border-white/12 bg-white/[0.06] px-2 py-0.5 text-[9.5px] font-medium text-white/80 transition hover:bg-white/14 hover:text-white"
                        >
                          <RotateCw className="h-2.5 w-2.5" />
                          Reintentar
                        </button>
                      </div>
                    )}

                  {!isStreaming && msg.text.trim() && (
                    <div className="flex items-center gap-1 pt-0.5 opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                      <button
                        type="button"
                        onClick={() => handleCopyMessage(msg.id, msg.text)}
                        title={copiedMsgId === msg.id ? 'Copiado' : 'Copiar'}
                        aria-label="Copiar respuesta"
                        className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-md text-white/45 transition hover:bg-white/[0.08] hover:text-white/90"
                      >
                        {copiedMsgId === msg.id ? (
                          <Check className="h-3 w-3 text-[#34D399]" />
                        ) : (
                          <Copy className="h-3 w-3" />
                        )}
                      </button>
                      <button
                        type="button"
                        onClick={() => handleRetryMessage(idx)}
                        title="Reintentar"
                        aria-label="Reintentar respuesta"
                        className="flex h-6 w-6 cursor-pointer items-center justify-center rounded-md text-white/45 transition hover:bg-white/[0.08] hover:text-white/90"
                      >
                        <RotateCw className="h-3 w-3" />
                      </button>
                    </div>
                  )}
                </div>
              </div>
            )
          })
        )}
      </div>

      {/* Sleek Floating Chat Composer */}
      <div ref={optionsMenuRef} className="relative z-10 mt-1.5 shrink-0">
        <AnimatePresence>
          {optionsOpen && (
            <motion.div
              initial={{ opacity: 0, y: 6, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 4, scale: 0.96 }}
              transition={{ duration: 0.14 }}
              className="absolute bottom-full left-0 z-30 mb-2 w-[228px] rounded-2xl border border-white/15 bg-[#12141B]/95 p-1.5 shadow-[0_14px_32px_rgba(0,0,0,0.55)] backdrop-blur-xl"
            >
              <button
                type="button"
                onClick={() => setIncludeContext((v) => !v)}
                className="flex w-full cursor-pointer items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left transition hover:bg-white/[0.07]"
              >
                <div className="flex min-w-0 items-center gap-2">
                  <Cpu
                    className={`h-3.5 w-3.5 shrink-0 ${
                      includeContext ? 'text-[#34D399]' : 'text-white/45'
                    }`}
                  />
                  <div className="min-w-0">
                    <div className="text-[11px] font-medium text-white/90">Contexto del PC</div>
                    {(activeAppName || pcPreview?.ram_summary) && (
                      <div className="truncate text-[9.5px] text-white/40">
                        {activeAppName ?? pcPreview?.ram_summary}
                      </div>
                    )}
                  </div>
                </div>
                <span
                  className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition ${
                    includeContext
                      ? 'border-[#34D399]/50 bg-[#34D399]/20 text-[#34D399]'
                      : 'border-white/15 bg-white/[0.03] text-transparent'
                  }`}
                >
                  <Check className="h-2.5 w-2.5" />
                </span>
              </button>

              <button
                type="button"
                onClick={() => setIncludeClipboard((v) => !v)}
                className="flex w-full cursor-pointer items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left transition hover:bg-white/[0.07]"
              >
                <div className="flex min-w-0 items-center gap-2">
                  <Clipboard
                    className={`h-3.5 w-3.5 shrink-0 ${
                      includeClipboard ? 'text-[#34D399]' : 'text-white/45'
                    }`}
                  />
                  <div className="flex min-w-0 items-center gap-1.5">
                    <span className="text-[11px] font-medium text-white/90">Portapapeles</span>
                    {pcPreview && pcPreview.clipboard_chars > 0 && (
                      <span className="font-mono-chip rounded-md bg-white/[0.08] px-1.5 py-0.5 text-[9px] text-white/55">
                        {pcPreview.clipboard_chars} chars
                      </span>
                    )}
                  </div>
                </div>
                <span
                  className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition ${
                    includeClipboard
                      ? 'border-[#34D399]/50 bg-[#34D399]/20 text-[#34D399]'
                      : 'border-white/15 bg-white/[0.03] text-transparent'
                  }`}
                >
                  <Check className="h-2.5 w-2.5" />
                </span>
              </button>

              <button
                type="button"
                onClick={() => setAutoApprove((v) => !v)}
                className="flex w-full cursor-pointer items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left transition hover:bg-white/[0.07]"
              >
                <div className="flex min-w-0 items-center gap-2">
                  <ShieldCheck
                    className={`h-3.5 w-3.5 shrink-0 ${
                      autoApprove ? 'text-[#34D399]' : 'text-white/45'
                    }`}
                  />
                  <span className="text-[11px] font-medium text-white/90">Auto-aprobar</span>
                </div>
                <span
                  className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition ${
                    autoApprove
                      ? 'border-[#34D399]/50 bg-[#34D399]/20 text-[#34D399]'
                      : 'border-white/15 bg-white/[0.03] text-transparent'
                  }`}
                >
                  <Check className="h-2.5 w-2.5" />
                </span>
              </button>
            </motion.div>
          )}
        </AnimatePresence>

        <div className="overflow-hidden rounded-[20px] border border-white/[0.12] bg-white/[0.045] shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_8px_24px_rgba(0,0,0,0.22)] transition focus-within:border-white/[0.24] focus-within:bg-white/[0.065]">
          {attachment && (
            <div className="flex items-center justify-between gap-2 border-b border-white/[0.07] bg-white/[0.03] px-3 py-1">
              <div className="flex min-w-0 items-center gap-2">
                <img
                  src={attachment.preview}
                  alt="Captura"
                  className="h-6.5 w-11 shrink-0 rounded border border-white/15 object-cover"
                />
                <span className="truncate text-[10.5px] text-white/85">
                  {attachment.window_title
                    ? `Ventana: ${attachment.window_title}`
                    : 'Captura de pantalla'}
                </span>
              </div>
              <button
                type="button"
                onClick={() => setAttachment(null)}
                className="flex h-5 w-5 shrink-0 cursor-pointer items-center justify-center rounded-full text-white/50 hover:bg-white/10 hover:text-white"
                title="Quitar captura"
              >
                <X className="h-3 w-3" />
              </button>
            </div>
          )}

          <div className="flex items-end gap-2 px-3.5 pt-2 pb-1">
            <textarea
              ref={textareaRef}
              rows={1}
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault()
                  if (!isStreaming) {
                    handleSubmit()
                  }
                }
              }}
              placeholder={
                voice.listening
                  ? 'Escuchando…'
                  : attachment
                    ? 'Pregunta sobre la captura…'
                    : 'Escribe un mensaje…'
              }
              className="nusa-scroll max-h-[72px] min-h-[22px] flex-1 resize-none bg-transparent py-0.5 text-[12px] leading-snug text-white placeholder-white/38 focus:outline-none select-text"
            />

            {voice.listening && (
              <div
                className="mb-1 flex h-4 items-center gap-[2.5px] px-1"
                title="Escuchando dictado"
              >
                <span className="agy-voice-1 h-3 w-[2px] rounded-full bg-red-400" />
                <span className="agy-voice-2 h-3.5 w-[2px] rounded-full bg-red-300" />
                <span className="agy-voice-3 h-3 w-[2px] rounded-full bg-red-400" />
                <span className="agy-voice-4 h-2.5 w-[2px] rounded-full bg-red-300" />
              </div>
            )}
          </div>

          {/* Quiet Icon-Only Bottom Action Bar */}
          <div className="flex items-center justify-between px-2.5 pt-0.5 pb-1.5">
            <div className="flex items-center gap-0.5">
              <button
                type="button"
                onClick={() => void captureForAgy('window')}
                disabled={capturing || isStreaming}
                title="Capturar ventana activa"
                aria-label="Capturar ventana activa"
                className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-white/55 transition hover:bg-white/[0.08] hover:text-white disabled:opacity-35"
              >
                <AppWindow className="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                onClick={() => void captureForAgy('screen')}
                disabled={capturing || isStreaming}
                title="Capturar pantalla"
                aria-label="Capturar pantalla"
                className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-white/55 transition hover:bg-white/[0.08] hover:text-white disabled:opacity-35"
              >
                <Monitor className="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                onClick={() => setOptionsOpen((v) => !v)}
                title="Opciones de contexto"
                aria-label="Opciones de contexto"
                className={`relative flex h-7 w-7 cursor-pointer items-center justify-center rounded-full transition ${
                  optionsOpen
                    ? 'bg-white/[0.12] text-white'
                    : 'text-white/55 hover:bg-white/[0.08] hover:text-white'
                }`}
              >
                <SlidersHorizontal className="h-3.5 w-3.5" />
                {hasActiveContext && (
                  <span
                    className="absolute top-1.5 right-1.5 h-1.5 w-1.5 rounded-full"
                    style={{ backgroundColor: 'var(--win-accent-light)' }}
                  />
                )}
              </button>
            </div>

            <div className="flex shrink-0 items-center gap-1">
              {voice.supported && (
                <button
                  type="button"
                  onClick={voice.toggle}
                  disabled={isStreaming}
                  title={voice.listening ? 'Detener dictado' : 'Dictar por voz'}
                  aria-label={voice.listening ? 'Detener dictado' : 'Dictar por voz'}
                  className={`flex h-7 w-7 cursor-pointer items-center justify-center rounded-full transition ${
                    voice.listening
                      ? 'bg-red-500/20 text-red-300'
                      : 'text-white/55 hover:bg-white/[0.08] hover:text-white'
                  } disabled:opacity-35`}
                >
                  {voice.listening ? <MicOff className="h-3.5 w-3.5" /> : <Mic className="h-3.5 w-3.5" />}
                </button>
              )}

              {isStreaming ? (
                <button
                  type="button"
                  onClick={handleStop}
                  className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full border border-red-400/40 bg-red-500/20 text-red-200 transition hover:bg-red-500/30"
                  title="Detener"
                  aria-label="Detener respuesta"
                >
                  <Square className="h-3 w-3 fill-current" />
                </button>
              ) : (
                <button
                  type="button"
                  onClick={handleSubmit}
                  disabled={!input.trim() && !attachment}
                  className="fluent-accent-btn flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg transition disabled:cursor-not-allowed disabled:opacity-30"
                  title="Enviar (Enter)"
                  aria-label="Enviar"
                >
                  <ArrowUp className="h-3.5 w-3.5 stroke-[2.4]" />
                </button>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}
