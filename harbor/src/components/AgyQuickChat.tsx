import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ArrowLeft, Check, Copy, RotateCcw, Send, Sparkles } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'

interface ChatMessage {
  id: string
  role: 'user' | 'assistant' | 'error'
  text: string
}

interface AgyEventPayload {
  kind: 'init' | 'delta' | 'done' | 'error'
  conversation_id?: string | null
  text?: string | null
  error?: string | null
}

interface Props {
  initialPrompt?: string | null
  onBack: () => void
  onClose: () => void
}

const CHAT_STORAGE_KEY = 'freedock_agy_chat_v1'

function loadSavedChat(): { messages: ChatMessage[]; conversationId: string | null } {
  try {
    const raw = localStorage.getItem(CHAT_STORAGE_KEY)
    if (!raw) return { messages: [], conversationId: null }
    const parsed = JSON.parse(raw) as {
      messages?: ChatMessage[]
      conversationId?: string | null
    }
    return {
      messages: Array.isArray(parsed.messages) ? parsed.messages.slice(-40) : [],
      conversationId: typeof parsed.conversationId === 'string' ? parsed.conversationId : null,
    }
  } catch {
    return { messages: [], conversationId: null }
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
  const tokenRe = /(\*\*[^*]+\*\*|`[^`]+`)/g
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
    } else if (tok.startsWith('`') && tok.endsWith('`')) {
      parts.push(
        <code
          key={`${keyPrefix}-c-${idx++}`}
          className="font-mono-chip rounded border border-white/10 bg-white/[0.09] px-1 py-[1px] text-[10.5px] text-white"
        >
          {tok.slice(1, -1)}
        </code>,
      )
    }
    last = match.index + tok.length
  }

  if (last < line.length) {
    parts.push(line.slice(last))
  }
  return parts
}

function SimpleMarkdown({ content }: { content: string }) {
  const segments: ({ type: 'text'; text: string } | { type: 'code'; lang: string; code: string })[] = []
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
    <div className="space-y-1 text-[12px] leading-relaxed text-white/90 select-text">
      {segments.map((seg, sIdx) => {
        if (seg.type === 'code') {
          return <CodeBlock key={`cb-${sIdx}`} lang={seg.lang} code={seg.code} />
        }
        const lines = seg.text.split('\n')
        return (
          <div key={`tx-${sIdx}`} className="space-y-1">
            {lines.map((line, lIdx) => {
              const trimmed = line.trim()
              if (!trimmed) return null
              if (/^#{1,3}\s+/.test(trimmed)) {
                return (
                  <div
                    key={`h-${lIdx}`}
                    className="font-display pt-1 text-[12.5px] font-semibold text-white"
                  >
                    {renderInline(trimmed.replace(/^#{1,3}\s+/, ''), `h-${sIdx}-${lIdx}`)}
                  </div>
                )
              }
              if (/^[-*•]\s+/.test(trimmed)) {
                return (
                  <div key={`li-${lIdx}`} className="flex items-start gap-1.5 pl-1">
                    <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-white/45" />
                    <span className="min-w-0 flex-1">
                      {renderInline(trimmed.replace(/^[-*•]\s+/, ''), `li-${sIdx}-${lIdx}`)}
                    </span>
                  </div>
                )
              }
              return (
                <p key={`p-${lIdx}`} className="leading-relaxed">
                  {renderInline(line, `p-${sIdx}-${lIdx}`)}
                </p>
              )
            })}
          </div>
        )
      })}
    </div>
  )
}

export function AgyQuickChat({ initialPrompt, onBack, onClose }: Props) {
  const [initial] = useState(loadSavedChat)
  const [messages, setMessages] = useState<ChatMessage[]>(initial.messages)
  const [conversationId, setConversationId] = useState<string | null>(initial.conversationId)
  const [input, setInput] = useState('')
  const [isStreaming, setIsStreaming] = useState(false)
  const scrollRef = useRef<HTMLDivElement | null>(null)
  const inputRef = useRef<HTMLInputElement | null>(null)
  const convIdRef = useRef<string | null>(initial.conversationId)
  const sentInitialRef = useRef(false)

  useEffect(() => {
    convIdRef.current = conversationId
  }, [conversationId])

  useEffect(() => {
    try {
      localStorage.setItem(
        CHAT_STORAGE_KEY,
        JSON.stringify({ messages: messages.slice(-40), conversationId }),
      )
    } catch {
      // Ignore storage errors
    }
  }, [messages, conversationId])

  useEffect(() => {
    const el = scrollRef.current
    if (el) {
      el.scrollTop = el.scrollHeight
    }
  }, [messages, isStreaming])

  useEffect(() => {
    const unlistenPromise = listen<AgyEventPayload>('agy-event', (event) => {
      const p = event.payload
      if (p.conversation_id) {
        setConversationId(p.conversation_id)
      }
      if (p.kind === 'delta' && p.text) {
        const delta = p.text
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant') {
            return [...prev.slice(0, -1), { ...last, text: last.text + delta }]
          }
          return [...prev, { id: `a-${Date.now()}`, role: 'assistant', text: delta }]
        })
      } else if (p.kind === 'done') {
        if (p.text) {
          const full = p.text
          setMessages((prev) => {
            const last = prev[prev.length - 1]
            if (last && last.role === 'assistant') {
              return [...prev.slice(0, -1), { ...last, text: full }]
            }
            return [...prev, { id: `a-${Date.now()}`, role: 'assistant', text: full }]
          })
        }
        setIsStreaming(false)
      } else if (p.kind === 'error') {
        setMessages((prev) => [
          ...prev,
          {
            id: `e-${Date.now()}`,
            role: 'error',
            text: p.error || 'Error comunicando con Antigravity',
          },
        ])
        setIsStreaming(false)
      }
    })
    return () => {
      void unlistenPromise.then((u) => u())
    }
  }, [])

  const sendPrompt = useCallback(async (text: string) => {
    const trimmed = text.trim()
    if (!trimmed) return
    setMessages((prev) => [
      ...prev,
      { id: `u-${Date.now()}`, role: 'user', text: trimmed },
      { id: `a-${Date.now() + 1}`, role: 'assistant', text: '' },
    ])
    setIsStreaming(true)
    try {
      await invoke('send_agy_message', {
        prompt: trimmed,
        conversationId: convIdRef.current,
        model: null,
      })
    } catch (err) {
      setMessages((prev) => [
        ...prev.filter((m) => !(m.role === 'assistant' && m.text === '')),
        { id: `e-${Date.now()}`, role: 'error', text: String(err) },
      ])
      setIsStreaming(false)
    }
  }, [])

  useEffect(() => {
    inputRef.current?.focus()
    if (initialPrompt && !sentInitialRef.current) {
      sentInitialRef.current = true
      void sendPrompt(initialPrompt)
    }
  }, [initialPrompt, sendPrompt])

  const handleSubmit = () => {
    if (isStreaming || !input.trim()) return
    const next = input
    setInput('')
    void sendPrompt(next)
  }

  const handleNewChat = () => {
    if (isStreaming) return
    setMessages([])
    setConversationId(null)
    convIdRef.current = null
    inputRef.current?.focus()
  }

  return (
    <div
      onKeyDown={(e) => {
        if (e.key === 'Escape' || e.key === 'F23' || e.code === 'F23' || e.keyCode === 134) {
          e.preventDefault()
          e.stopPropagation()
          onClose()
        }
      }}
      onClick={(e) => e.stopPropagation()}
      className="relative flex h-[376px] w-[480px] flex-col p-3.5 text-white"
    >
      {/* Header */}
      <div className="relative z-10 mb-2 flex items-center justify-between border-b border-white/10 pb-2">
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onBack}
            title="Volver al buscador"
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] text-white/70 transition hover:bg-white/14 hover:text-white"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
          </button>
          <div className="flex items-center gap-1.5">
            <Sparkles
              className={`h-3.5 w-3.5 text-[#34D399] ${isStreaming ? 'animate-pulse' : ''}`}
            />
            <span className="font-display text-xs font-semibold tracking-tight text-white">
              Antigravity
            </span>
            {isStreaming && (
              <span className="font-mono-chip text-[9.5px] text-[#34D399]">pensando...</span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          {messages.length > 0 && (
            <button
              type="button"
              onClick={handleNewChat}
              disabled={isStreaming}
              title="Nueva conversación"
              className="flex h-6 cursor-pointer items-center gap-1 rounded-lg border border-white/10 bg-white/[0.05] px-2 text-[10px] text-white/65 transition hover:bg-white/12 hover:text-white disabled:opacity-40"
            >
              <RotateCcw className="h-2.5 w-2.5" />
              Nuevo
            </button>
          )}
          <span className="kbd-chip">Esc</span>
        </div>
      </div>

      {/* Messages */}
      <div
        ref={scrollRef}
        className="nusa-scroll relative z-10 min-h-0 flex-1 space-y-2 overflow-y-auto pr-1"
      >
        {messages.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 text-center">
            <div className="flex h-9 w-9 items-center justify-center rounded-2xl border border-[#34D399]/25 bg-[#34D399]/12 text-[#34D399]">
              <Sparkles className="h-4 w-4" />
            </div>
            <div className="font-display text-xs font-medium text-white/80">
              Pregúntale lo que quieras a agy
            </div>
            <p className="max-w-[260px] text-[11px] text-white/40">
              Usa <span className="kbd-chip">?</span> o <span className="kbd-chip">agy</span> desde
              el buscador para saltar directo aquí.
            </p>
          </div>
        ) : (
          messages.map((msg) => {
            if (msg.role === 'user') {
              return (
                <div key={msg.id} className="flex justify-end">
                  <div className="max-w-[84%] rounded-2xl rounded-br-md border border-white/16 bg-white/12 px-3 py-1.5 text-[12px] text-white select-text">
                    {msg.text}
                  </div>
                </div>
              )
            }
            if (msg.role === 'error') {
              return (
                <div
                  key={msg.id}
                  className="rounded-xl border border-red-400/25 bg-red-500/15 px-3 py-2 text-[11px] text-red-200 select-text"
                >
                  {msg.text}
                </div>
              )
            }
            return (
              <div
                key={msg.id}
                className="optical-surface rounded-2xl rounded-bl-md px-3 py-2"
              >
                {msg.text ? (
                  <SimpleMarkdown content={msg.text} />
                ) : (
                  <div className="flex items-center gap-1.5 py-0.5 text-[11px] text-white/45">
                    <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-[#34D399]" />
                    <span>Generando respuesta...</span>
                  </div>
                )}
              </div>
            )
          })
        )}
      </div>

      {/* Follow-up input */}
      <div className="relative z-10 mt-2.5 flex items-center gap-2 rounded-2xl border border-white/12 bg-white/[0.06] px-3 py-2">
        <input
          ref={inputRef}
          type="text"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault()
              handleSubmit()
            }
          }}
          placeholder={isStreaming ? 'Esperando respuesta...' : 'Seguir preguntando a agy...'}
          disabled={isStreaming}
          className="min-w-0 flex-1 bg-transparent text-[12.5px] text-white placeholder-white/35 focus:outline-none disabled:opacity-50 select-text"
        />
        <button
          type="button"
          onClick={handleSubmit}
          disabled={isStreaming || !input.trim()}
          className="flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-lg bg-white text-[#0B0C10] transition hover:bg-white/90 disabled:cursor-not-allowed disabled:opacity-30"
          title="Enviar"
        >
          <Send className="h-3 w-3" />
        </button>
      </div>
    </div>
  )
}
