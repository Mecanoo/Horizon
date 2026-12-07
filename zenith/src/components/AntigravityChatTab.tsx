import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { motion } from 'framer-motion'
import { Check, Copy, Monitor, RotateCcw, Sparkles, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import ReactMarkdown from 'react-markdown'
import remarkGfm from 'remark-gfm'

interface ChatMessage {
  id: string
  role: 'user' | 'assistant' | 'error'
  text: string
  preview?: string
}

interface ScreenCaptureResult {
  path: string
  preview: string
}

interface AgyEventPayload {
  kind: 'init' | 'delta' | 'done' | 'error'
  conversation_id?: string | null
  text?: string | null
  error?: string | null
}

interface Props {
  model: string
  onStreamingChange?: (streaming: boolean) => void
  onCaptureGuard?: (capturing: boolean) => void
}

const CHAT_STORAGE_KEY = 'freenusa_agy_chat_v1'

function loadSavedChat(): { messages: ChatMessage[]; conversationId: string | null } {
  try {
    const raw = localStorage.getItem(CHAT_STORAGE_KEY)
    if (!raw) return { messages: [], conversationId: null }
    const parsed = JSON.parse(raw) as {
      messages?: ChatMessage[]
      conversationId?: string | null
    }
    return {
      messages: Array.isArray(parsed.messages) ? parsed.messages.slice(-60) : [],
      conversationId: typeof parsed.conversationId === 'string' ? parsed.conversationId : null,
    }
  } catch {
    return { messages: [], conversationId: null }
  }
}

function CodeBlock({ className, children }: { className?: string; children: React.ReactNode }) {
  const [copied, setCopied] = useState(false)
  const lang = className?.replace(/^language-/, '') ?? ''
  const rawCode = String(children).replace(/\n$/, '')

  const handleCopy = () => {
    void navigator.clipboard.writeText(rawCode).then(() => {
      setCopied(true)
      window.setTimeout(() => setCopied(false), 1500)
    })
  }

  return (
    <div className="my-2 overflow-hidden rounded-xl border border-white/10 bg-black/45">
      <div className="flex items-center justify-between border-b border-white/[0.07] bg-white/[0.03] px-2.5 py-1">
        <span className="font-mono-chip text-[10px] text-white/40">{lang || 'code'}</span>
        <button
          type="button"
          onClick={handleCopy}
          className="flex cursor-pointer items-center gap-1 rounded px-1.5 py-0.5 text-[10px] text-white/55 transition hover:bg-white/10 hover:text-white"
        >
          {copied ? <Check className="h-2.5 w-2.5 text-[#34D399]" /> : <Copy className="h-2.5 w-2.5" />}
          {copied ? 'Copiado' : 'Copiar'}
        </button>
      </div>
      <pre className="nusa-scroll overflow-x-auto p-2.5 font-mono-chip text-[11px] leading-relaxed text-white/90">
        <code>{rawCode}</code>
      </pre>
    </div>
  )
}

function MarkdownMessage({ content }: { content: string }) {
  return (
    <div className="space-y-1.5 text-[12.5px] leading-relaxed text-white/90">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          p: ({ children }) => <p className="leading-relaxed">{children}</p>,
          strong: ({ children }) => <strong className="font-semibold text-white">{children}</strong>,
          em: ({ children }) => <em className="italic text-white/85">{children}</em>,
          h1: ({ children }) => (
            <h1 className="font-display mt-2 text-sm font-semibold text-white">{children}</h1>
          ),
          h2: ({ children }) => (
            <h2 className="font-display mt-2 text-[13px] font-semibold text-white">{children}</h2>
          ),
          h3: ({ children }) => (
            <h3 className="font-display mt-1.5 text-xs font-semibold text-white">{children}</h3>
          ),
          ul: ({ children }) => (
            <ul className="list-disc space-y-1 pl-4 marker:text-white/40">{children}</ul>
          ),
          ol: ({ children }) => (
            <ol className="list-decimal space-y-1 pl-4 marker:text-white/45">{children}</ol>
          ),
          li: ({ children }) => <li className="pl-0.5 leading-relaxed">{children}</li>,
          blockquote: ({ children }) => (
            <blockquote className="my-1.5 border-l-2 border-white/25 pl-2.5 text-white/75">
              {children}
            </blockquote>
          ),
          a: ({ href, children }) => (
            <a
              href={href}
              target="_blank"
              rel="noreferrer"
              className="underline decoration-white/40 underline-offset-2 transition hover:text-white hover:decoration-white"
            >
              {children}
            </a>
          ),
          pre: ({ children }) => <>{children}</>,
          code: ({ className, children }) => {
            const isBlock = Boolean(className) || String(children).includes('\n')
            if (isBlock) {
              return <CodeBlock className={className}>{children}</CodeBlock>
            }
            return (
              <code className="font-mono-chip rounded-md border border-white/10 bg-white/[0.09] px-1.5 py-0.5 text-[11px] text-white">
                {children}
              </code>
            )
          },
          table: ({ children }) => (
            <div className="nusa-scroll my-2 overflow-x-auto rounded-lg border border-white/10">
              <table className="w-full border-collapse text-left text-[11px]">{children}</table>
            </div>
          ),
          th: ({ children }) => (
            <th className="border-b border-white/10 bg-white/[0.05] px-2 py-1 font-semibold text-white">
              {children}
            </th>
          ),
          td: ({ children }) => (
            <td className="border-b border-white/[0.06] px-2 py-1 text-white/80">{children}</td>
          ),
          hr: () => <hr className="my-2 border-white/10" />,
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  )
}

export function AntigravityChatTab({ model, onStreamingChange, onCaptureGuard }: Props) {
  const [initial] = useState(loadSavedChat)
  const [messages, setMessages] = useState<ChatMessage[]>(initial.messages)
  const [input, setInput] = useState('')
  const [attachment, setAttachment] = useState<ScreenCaptureResult | null>(null)
  const [capturing, setCapturing] = useState(false)
  const [conversationId, setConversationId] = useState<string | null>(initial.conversationId)
  const [isStreaming, setIsStreaming] = useState(false)
  const scrollRef = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    onStreamingChange?.(isStreaming)
  }, [isStreaming, onStreamingChange])

  useEffect(() => {
    try {
      // Strip base64 previews when persisting to localStorage to stay lightweight
      const compact = messages.slice(-60).map(({ preview: _p, ...rest }) => rest)
      localStorage.setItem(
        CHAT_STORAGE_KEY,
        JSON.stringify({ messages: compact, conversationId }),
      )
    } catch {
      // Ignore storage quota errors
    }
  }, [messages, conversationId])

  useEffect(() => {
    const unlistenPromise = listen<AgyEventPayload>('agy-event', (event) => {
      const payload = event.payload
      if (payload.conversation_id) {
        setConversationId(payload.conversation_id)
      }

      if (payload.kind === 'delta' && payload.text) {
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant') {
            return [...prev.slice(0, -1), { ...last, text: last.text + payload.text }]
          }
          return [...prev, { id: `a-${Date.now()}`, role: 'assistant', text: payload.text ?? '' }]
        })
      } else if (payload.kind === 'done') {
        if (payload.text) {
          setMessages((prev) => {
            const last = prev[prev.length - 1]
            if (last && last.role === 'assistant' && !last.text.trim()) {
              return [...prev.slice(0, -1), { ...last, text: payload.text!.trim() }]
            }
            return prev
          })
        }
        setIsStreaming(false)
      } else if (payload.kind === 'error') {
        setMessages((prev) => [
          ...prev,
          {
            id: `e-${Date.now()}`,
            role: 'error',
            text: payload.error || 'Error al comunicarse con Antigravity',
          },
        ])
        setIsStreaming(false)
      }
    })

    return () => {
      void unlistenPromise.then((unlisten) => unlisten())
    }
  }, [])

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight
    }
  }, [messages, isStreaming])

  const captureScreen = async () => {
    if (capturing || isStreaming) return
    setCapturing(true)
    onCaptureGuard?.(true)
    try {
      const res = await invoke<ScreenCaptureResult>('capture_screen_for_agy')
      setAttachment(res)
    } catch (err) {
      setMessages((prev) => [
        ...prev,
        { id: `e-${Date.now()}`, role: 'error', text: `Error capturando pantalla: ${String(err)}` },
      ])
    } finally {
      setCapturing(false)
      window.setTimeout(() => onCaptureGuard?.(false), 260)
    }
  }

  const sendMessage = async () => {
    const prompt = input.trim()
    if ((!prompt && !attachment) || isStreaming) return

    const currentAttachment = attachment
    setInput('')
    setAttachment(null)
    setIsStreaming(true)
    setMessages((prev) => [
      ...prev,
      {
        id: `u-${Date.now()}`,
        role: 'user',
        text: prompt || '¿Qué ves en mi pantalla?',
        preview: currentAttachment?.preview,
      },
      { id: `a-${Date.now() + 1}`, role: 'assistant', text: '' },
    ])

    try {
      await invoke('send_agy_message', {
        prompt,
        conversationId,
        model: model.trim() ? model.trim() : null,
        attachmentPath: currentAttachment?.path ?? null,
      })
    } catch (err) {
      setMessages((prev) => [
        ...prev.slice(0, -1),
        { id: `e-${Date.now()}`, role: 'error', text: String(err) },
      ])
      setIsStreaming(false)
    }
  }

  const resetChat = () => {
    if (isStreaming) return
    setMessages([])
    setConversationId(null)
  }

  return (
    <div className="flex h-full flex-col gap-2.5">
      {/* Minimal Header */}
      <div className="flex items-center justify-between px-1">
        <div className="flex items-center gap-2">
          <span
            className={`h-2 w-2 rounded-full ${
              conversationId
                ? 'bg-[#34D399] shadow-[0_0_8px_rgba(52,211,153,0.75)]'
                : 'bg-white/35'
            }`}
          />
          <span className="font-display text-xs font-semibold tracking-tight text-white">
            Antigravity
          </span>
          <span className="font-mono-chip max-w-[190px] truncate text-[10px] text-white/40">
            {isStreaming
              ? 'escribiendo...'
              : model.trim()
                ? model.trim()
                : conversationId
                  ? 'sesión activa'
                  : 'local cli'}
          </span>
        </div>

        <motion.button
          whileTap={{ scale: 0.9 }}
          onClick={resetChat}
          disabled={isStreaming}
          className="flex cursor-pointer items-center gap-1 rounded-lg border border-white/10 bg-white/[0.05] px-2 py-1 text-[11px] text-white/65 transition hover:bg-white/12 hover:text-white disabled:opacity-35"
          title="Nueva conversación"
        >
          <RotateCcw className="h-3 w-3" />
          Nueva
        </motion.button>
      </div>

      {/* Messages Stage */}
      <div
        ref={scrollRef}
        onPointerDown={(e) => e.stopPropagation()}
        className="optical-surface nusa-scroll min-h-0 flex-1 cursor-default space-y-2.5 overflow-y-auto rounded-[20px] p-3.5"
      >
        {messages.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2.5 text-center">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl border border-white/12 bg-white/[0.05]">
              <Sparkles className="h-5 w-5 text-white/75" />
            </div>
            <div>
              <p className="font-display text-sm font-medium text-white">Antigravity rápido</p>
              <p className="mt-1 max-w-[270px] text-xs leading-relaxed text-[#A1A6B3]">
                Escribe cualquier consulta para ejecutarla con tu sesión local de{' '}
                <span className="kbd-chip">agy</span>.
              </p>
            </div>
          </div>
        ) : (
          messages.map((m) => (
            <motion.div
              key={m.id}
              initial={{ opacity: 0, y: 10, scale: 0.94 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              transition={{ type: 'spring', stiffness: 400, damping: 20 }}
              className={`flex ${m.role === 'user' ? 'justify-end' : 'justify-start'}`}
            >
              <div
                className={`max-w-[88%] rounded-[16px] px-3.5 py-2.5 text-[12.5px] leading-relaxed select-text ${
                  m.role === 'user'
                    ? 'whitespace-pre-wrap border border-white/20 bg-white/[0.14] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]'
                    : m.role === 'error'
                      ? 'whitespace-pre-wrap border border-red-400/25 bg-red-500/12 text-red-200'
                      : 'border border-white/10 bg-black/30 text-white/90'
                }`}
              >
                {m.role === 'assistant' ? (
                  m.text ? (
                    <MarkdownMessage content={m.text} />
                  ) : isStreaming ? (
                    <span className="flex items-center gap-1 py-1">
                      {[0, 1, 2].map((i) => (
                        <span
                          key={i}
                          className="h-1.5 w-1.5 animate-bounce rounded-full bg-white/70"
                          style={{ animationDelay: `${i * 140}ms` }}
                        />
                      ))}
                    </span>
                  ) : null
                ) : (
                  <div className="space-y-1.5">
                    {m.preview && (
                      <img
                        src={m.preview}
                        alt="Captura de pantalla"
                        className="max-h-24 rounded-lg border border-white/15 object-cover"
                      />
                    )}
                    <div>{m.text}</div>
                  </div>
                )}
              </div>
            </motion.div>
          ))
        )}
      </div>

      {/* Attached Screen Capture Preview */}
      {attachment && (
        <div
          onPointerDown={(e) => e.stopPropagation()}
          className="optical-surface flex items-center justify-between gap-2 rounded-xl px-2.5 py-1.5"
        >
          <div className="flex min-w-0 items-center gap-2">
            <img
              src={attachment.preview}
              alt="Vista previa"
              className="h-8 w-14 shrink-0 rounded-md border border-white/15 object-cover"
            />
            <div className="min-w-0">
              <div className="truncate text-[11px] font-medium text-white/90">
                Captura de pantalla adjunta
              </div>
              <div className="text-[10px] text-white/45">
                Se enviará junto a tu mensaje
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => setAttachment(null)}
            className="flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-full text-white/45 transition hover:bg-white/12 hover:text-white"
            title="Quitar captura"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Command-Palette Style Composer */}
      <div
        onPointerDown={(e) => e.stopPropagation()}
        className="optical-surface flex cursor-default items-center gap-2 rounded-[16px] px-2.5 py-1.5"
      >
        <motion.button
          whileTap={{ scale: 0.88 }}
          type="button"
          onClick={() => void captureScreen()}
          disabled={capturing || isStreaming}
          className={`flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-[10px] border transition ${
            attachment
              ? 'border-[#34D399]/40 bg-[#34D399]/15 text-[#34D399]'
              : 'border-white/10 bg-white/[0.05] text-white/65 hover:bg-white/12 hover:text-white'
          } disabled:opacity-35`}
          title="Preguntar sobre mi pantalla"
          aria-label="Capturar pantalla"
        >
          <Monitor className={`h-3.5 w-3.5 ${capturing ? 'animate-pulse' : ''}`} />
        </motion.button>
        <textarea
          rows={1}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault()
              void sendMessage()
            }
          }}
          placeholder={
            attachment ? 'Pregunta sobre esta captura...' : 'Pregunta a Antigravity...'
          }
          className="nusa-scroll max-h-20 flex-1 resize-none bg-transparent py-1.5 text-xs text-white placeholder-white/40 focus:outline-none select-text"
        />
        <motion.button
          whileHover={{ scale: 1.05 }}
          whileTap={{ scale: 0.9 }}
          onClick={() => void sendMessage()}
          disabled={(!input.trim() && !attachment) || isStreaming}
          className="flex h-7 cursor-pointer items-center gap-1.5 rounded-[10px] bg-white px-2.5 text-[11px] font-semibold text-[#0B0C10] shadow-[0_2px_10px_rgba(255,255,255,0.2)] transition hover:bg-white/90 disabled:opacity-35"
          aria-label="Enviar"
        >
          <span>Enviar</span>
          <span className="font-mono-chip text-[10px] opacity-60">↵</span>
        </motion.button>
      </div>
    </div>
  )
}
