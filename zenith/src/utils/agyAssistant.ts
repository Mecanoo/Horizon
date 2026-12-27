import { useCallback, useEffect, useRef, useState } from 'react'

export type AgyMode = 'fast' | 'deep'

export interface AgyEventPayload {
  kind: 'init' | 'status' | 'delta' | 'done' | 'error' | 'stopped'
  conversation_id?: string | null
  text?: string | null
  tool?: string | null
  error?: string | null
}

export interface ScreenCaptureResult {
  path: string
  preview: string
  window_title?: string | null
}

export interface PcContextPreview {
  active_window: string | null
  ram_summary: string
  battery_summary: string | null
  clipboard_chars: number
  dnd_enabled: boolean
}

export interface HorizonActionResult {
  ok: boolean
  summary: string
}

export interface ChatActionRecord {
  id: string
  payload: Record<string, unknown>
  label: string
  requiresConfirm: boolean
  status: 'pending' | 'confirm' | 'done' | 'cancelled' | 'error'
  summary?: string
}

export interface SharedAgyMessage {
  id: string
  role: 'user' | 'assistant' | 'error'
  text: string
  preview?: string
  actions?: ChatActionRecord[]
}

export interface SharedAgyChat {
  version: number
  conversation_id: string | null
  mode: AgyMode
  messages: SharedAgyMessage[]
}

export interface AgyLiveState {
  streaming: boolean
  conversation_id: string | null
  status: string | null
  tool: string | null
  partial_text: string
  started_at_ms: number | null
}

export type SuggestionIconKey = 'window' | 'languages' | 'fileText' | 'activity'

export const QUICK_SUGGESTIONS: {
  id: string
  label: string
  subtitle: string
  iconKey: SuggestionIconKey
  prompt: string
  action?: 'capture_window'
  includeClipboard?: boolean
}[] = [
  {
    id: 'win',
    label: 'Analizar ventana',
    subtitle: 'Captura la app en foco',
    iconKey: 'window',
    prompt: 'Analiza la ventana que tengo abierta y ayúdame con lo que ves.',
    action: 'capture_window',
  },
  {
    id: 'translate',
    label: 'Traducir',
    subtitle: 'Al español natural',
    iconKey: 'languages',
    prompt: 'Traduce al español natural el texto que tengo en el portapapeles.',
    includeClipboard: true,
  },
  {
    id: 'summarize',
    label: 'Resumir',
    subtitle: 'Puntos clave del texto',
    iconKey: 'fileText',
    prompt: 'Resume en puntos claros el contenido que tengo en el portapapeles.',
    includeClipboard: true,
  },
  {
    id: 'ram',
    label: 'Diagnóstico PC',
    subtitle: 'Procesos con más RAM y CPU',
    iconKey: 'activity',
    prompt:
      'Comprueba qué procesos están consumiendo más RAM y CPU ahora mismo en mi PC y dime cuáles destacan.',
  },
]

export type ActionIconKind =
  | 'volume'
  | 'mute'
  | 'dnd'
  | 'media'
  | 'timer'
  | 'app'
  | 'close'
  | 'copy'
  | 'power'
  | 'system'

export function getActionIconKind(payload: Record<string, unknown>): ActionIconKind {
  const type = String(payload.type ?? '')
  switch (type) {
    case 'set_volume':
    case 'set_app_volume':
      return 'volume'
    case 'toggle_mute':
    case 'mute_app':
      return 'mute'
    case 'set_dnd':
      return 'dnd'
    case 'media':
      return 'media'
    case 'timer_start':
    case 'timer_pause':
    case 'timer_stop':
      return 'timer'
    case 'launch_app':
      return 'app'
    case 'close_app':
      return 'close'
    case 'copy_text':
      return 'copy'
    case 'system': {
      const act = String(payload.action ?? '')
      if (act === 'lock' || act === 'sleep' || act === 'restart' || act === 'shutdown') {
        return 'power'
      }
      return 'system'
    }
    default:
      return 'system'
  }
}

export type ToolIconKind = 'terminal' | 'web' | 'vision' | 'files' | 'spark'

export function getToolIconKind(toolName?: string | null): ToolIconKind {
  if (!toolName) return 'spark'
  if (
    toolName === 'run_command' ||
    toolName === 'command_status' ||
    toolName === 'send_command_input'
  ) {
    return 'terminal'
  }
  if (
    toolName === 'search_web' ||
    toolName === 'read_url_content' ||
    toolName.startsWith('browser_') ||
    toolName === 'open_browser_url' ||
    toolName === 'read_browser_page' ||
    toolName === 'capture_browser_screenshot'
  ) {
    return 'web'
  }
  if (toolName === 'view_file') {
    return 'vision'
  }
  if (
    toolName === 'grep_search' ||
    toolName === 'find_by_name' ||
    toolName === 'list_dir' ||
    toolName === 'write_to_file' ||
    toolName === 'replace_file_content' ||
    toolName === 'multi_replace_file_content'
  ) {
    return 'files'
  }
  return 'spark'
}

export function describeHorizonAction(payload: Record<string, unknown>): {
  label: string
  requiresConfirm: boolean
} {
  const type = String(payload.type ?? '')
  switch (type) {
    case 'set_volume':
      return { label: `Volumen al ${Number(payload.level ?? 50)}%`, requiresConfirm: false }
    case 'toggle_mute':
      return { label: 'Silenciar / reactivar audio', requiresConfirm: false }
    case 'set_app_volume':
      return {
        label: `${String(payload.app ?? 'App')} al ${Number(payload.level ?? 50)}%`,
        requiresConfirm: false,
      }
    case 'mute_app':
      return { label: `Silenciar ${String(payload.app ?? 'app')}`, requiresConfirm: false }
    case 'set_dnd':
      return {
        label: payload.enabled ? 'Activar No molestar' : 'Desactivar No molestar',
        requiresConfirm: false,
      }
    case 'media': {
      const cmd = String(payload.command ?? 'play_pause')
      return {
        label:
          cmd === 'next' ? 'Siguiente canción' : cmd === 'prev' ? 'Canción anterior' : 'Play / Pausa',
        requiresConfirm: false,
      }
    }
    case 'timer_start': {
      const secs = Math.max(1, Number(payload.seconds ?? 300))
      const m = Math.floor(secs / 60)
      const s = secs % 60
      const dur = m > 0 && s === 0 ? `${m} min` : `${m}:${String(s).padStart(2, '0')}`
      return { label: `Temporizador ${dur}`, requiresConfirm: false }
    }
    case 'timer_pause':
      return { label: 'Pausar temporizador', requiresConfirm: false }
    case 'timer_stop':
      return { label: 'Detener temporizador', requiresConfirm: false }
    case 'launch_app':
      return { label: `Abrir ${String(payload.target ?? 'aplicación')}`, requiresConfirm: true }
    case 'copy_text': {
      const raw = String(payload.text ?? '').replace(/\s+/g, ' ').trim()
      const preview = raw.length > 36 ? `${raw.slice(0, 36)}…` : raw
      return {
        label: preview ? `Copiar «${preview}»` : 'Copiar texto al portapapeles',
        requiresConfirm: true,
      }
    }
    case 'close_app':
      return { label: `Cerrar ${String(payload.app ?? 'aplicación')}`, requiresConfirm: true }
    case 'system': {
      const act = String(payload.action ?? '')
      if (act === 'lock') return { label: 'Bloquear PC', requiresConfirm: true }
      if (act === 'sleep') return { label: 'Suspender PC', requiresConfirm: true }
      if (act === 'restart') return { label: 'Reiniciar PC', requiresConfirm: true }
      if (act === 'shutdown') return { label: 'Apagar PC', requiresConfirm: true }
      if (act === 'explorer') return { label: 'Abrir Explorador', requiresConfirm: false }
      if (act === 'settings') return { label: 'Abrir Configuración', requiresConfirm: false }
      if (act === 'taskmgr') return { label: 'Abrir Admin. de tareas', requiresConfirm: false }
      if (act === 'recycle_bin') return { label: 'Abrir Papelera', requiresConfirm: false }
      return { label: `Sistema: ${act}`, requiresConfirm: true }
    }
    default:
      return { label: type || 'Acción', requiresConfirm: true }
  }
}

const TAG_PREFIX = '[[HORIZON_ACTION:'

export function parseHorizonActions(
  rawText: string,
  msgSeed = 'act',
): { cleanText: string; actions: ChatActionRecord[] } {
  const actions: ChatActionRecord[] = []
  let out = ''
  let i = 0

  while (i < rawText.length) {
    const start = rawText.indexOf(TAG_PREFIX, i)
    if (start === -1) {
      out += rawText.slice(i)
      break
    }
    out += rawText.slice(i, start)
    const jsonStart = start + TAG_PREFIX.length
    let idx = jsonStart
    while (idx < rawText.length && /\s/.test(rawText[idx])) idx++

    if (rawText[idx] !== '{') {
      // Incomplete or malformed prefix during streaming: hide partial tail if at end
      if (rawText.length - start < 140) {
        break
      }
      out += rawText.slice(start, jsonStart)
      i = jsonStart
      continue
    }

    let depth = 0
    let inStr = false
    let escaped = false
    let jsonEnd = -1

    for (let k = idx; k < rawText.length; k++) {
      const ch = rawText[k]
      if (inStr) {
        if (escaped) {
          escaped = false
        } else if (ch === '\\') {
          escaped = true
        } else if (ch === '"') {
          inStr = false
        }
        continue
      }
      if (ch === '"') {
        inStr = true
      } else if (ch === '{') {
        depth++
      } else if (ch === '}') {
        depth--
        if (depth === 0) {
          jsonEnd = k + 1
          break
        }
      }
    }

    if (jsonEnd === -1) {
      // Still streaming the JSON body
      break
    }

    const closeIdx = rawText.indexOf(']]', jsonEnd)
    if (closeIdx === -1) {
      // Still streaming closing brackets
      break
    }

    const jsonStr = rawText.slice(idx, jsonEnd)
    try {
      const parsed = JSON.parse(jsonStr) as Record<string, unknown>
      if (parsed && typeof parsed === 'object' && typeof parsed.type === 'string') {
        const desc = describeHorizonAction(parsed)
        actions.push({
          id: `${msgSeed}-${actions.length}`,
          payload: parsed,
          label: desc.label,
          requiresConfirm: desc.requiresConfirm,
          status: desc.requiresConfirm ? 'confirm' : 'pending',
        })
      }
    } catch {
      // Ignore malformed tag
    }

    i = closeIdx + 2
    while (i < rawText.length && (rawText[i] === '\r' || rawText[i] === '\n')) {
      if (out.endsWith('\n\n')) {
        i++
      } else {
        break
      }
    }
  }

  return { cleanText: out.replace(/\n{3,}/g, '\n\n').trim(), actions }
}

export function normalizeLoadedMessages(messages: SharedAgyMessage[]): SharedAgyMessage[] {
  return messages.map((m) => {
    if (
      m.role === 'assistant' &&
      m.text.includes(TAG_PREFIX) &&
      (!m.actions || m.actions.length === 0)
    ) {
      const parsed = parseHorizonActions(m.text, m.id)
      return {
        ...m,
        text: parsed.cleanText,
        actions: parsed.actions.map((a) => ({ ...a, status: 'confirm' as const })),
      }
    }
    return m
  })
}

interface SpeechRecLike {
  lang: string
  interimResults: boolean
  continuous: boolean
  onresult: ((ev: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null
  onerror: ((ev: { error?: string }) => void) | null
  onend: (() => void) | null
  start: () => void
  stop: () => void
  abort: () => void
}

export function useVoiceDictation(onTranscript: (text: string) => void) {
  const [listening, setListening] = useState(false)
  const recRef = useRef<SpeechRecLike | null>(null)
  const onTranscriptRef = useRef(onTranscript)
  onTranscriptRef.current = onTranscript

  const SpeechCtor =
    typeof window !== 'undefined'
      ? ((window as unknown as { SpeechRecognition?: new () => SpeechRecLike }).SpeechRecognition ??
        (window as unknown as { webkitSpeechRecognition?: new () => SpeechRecLike })
          .webkitSpeechRecognition ??
        null)
      : null

  const supported = Boolean(SpeechCtor)

  const stop = useCallback(() => {
    try {
      recRef.current?.stop()
    } catch {
      // Ignore
    }
    setListening(false)
  }, [])

  const toggle = useCallback(() => {
    if (!SpeechCtor) return
    if (listening) {
      stop()
      return
    }
    try {
      const rec = new SpeechCtor()
      rec.lang = 'es-ES'
      rec.interimResults = true
      rec.continuous = false
      rec.onresult = (ev) => {
        let joined = ''
        for (let i = 0; i < ev.results.length; i++) {
          joined += ev.results[i]?.[0]?.transcript ?? ''
        }
        onTranscriptRef.current(joined.trim())
      }
      rec.onerror = () => {
        setListening(false)
      }
      rec.onend = () => {
        setListening(false)
      }
      recRef.current = rec
      setListening(true)
      rec.start()
    } catch {
      setListening(false)
    }
  }, [SpeechCtor, listening, stop])

  useEffect(() => {
    return () => {
      try {
        recRef.current?.abort()
      } catch {
        // Ignore
      }
    }
  }, [])

  return { supported, listening, toggle, stop }
}
