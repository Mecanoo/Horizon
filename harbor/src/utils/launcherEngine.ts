import { readPersistentItem, writePersistentItem } from './persistentStore'

const FRECENCY_KEY = 'freedock.frecency.v1'

interface FrecencyEntry {
  count: number
  lastUsed: number
}

type FrecencyMap = Record<string, FrecencyEntry>

let memFrecency: FrecencyMap | null = null

function loadFrecency(): FrecencyMap {
  if (memFrecency) return memFrecency
  const parsed = readPersistentItem<unknown>(FRECENCY_KEY)
  if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
    memFrecency = parsed as FrecencyMap
    return memFrecency
  }
  memFrecency = {}
  return memFrecency
}

function saveFrecency(map: FrecencyMap) {
  // Keep top 160 entries by recency/count so storage stays tiny
  const entries = Object.entries(map)
  if (entries.length > 160) {
    entries.sort((a, b) => b[1].lastUsed - a[1].lastUsed)
    const trimmed: FrecencyMap = {}
    for (const [k, v] of entries.slice(0, 160)) {
      trimmed[k] = v
    }
    memFrecency = trimmed
    writePersistentItem(FRECENCY_KEY, trimmed)
    return
  }
  writePersistentItem(FRECENCY_KEY, map)
}

export function recordAppLaunch(key: string) {
  const k = key.trim().toLowerCase()
  if (!k) return
  const map = loadFrecency()
  const prev = map[k]
  map[k] = {
    count: (prev?.count ?? 0) + 1,
    lastUsed: Date.now(),
  }
  saveFrecency(map)
}

export function getFrecencyScore(key: string, nowMs = Date.now()): number {
  const k = key.trim().toLowerCase()
  if (!k) return 0
  const entry = loadFrecency()[k]
  if (!entry) return 0
  const ageHours = Math.max(0, (nowMs - entry.lastUsed) / 3_600_000)
  const recencyBoost = ageHours < 2 ? 26 : ageHours < 12 ? 16 : ageHours < 72 ? 8 : 2
  const freqScore = Math.min(48, entry.count * 6) / (1 + ageHours / 72)
  return recencyBoost + freqScore
}

export function normalizeText(str: string): string {
  return str
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim()
}

/**
 * Accent-insensitive fuzzy + initials matcher.
 * Returns a positive score (higher = better match) or `null` if it does not match.
 */
export function fuzzyScore(candidate: string, rawQuery: string): number | null {
  const q = normalizeText(rawQuery)
  if (!q) return 0
  const text = normalizeText(candidate)
  if (!text) return null

  if (text === q) return 140
  if (text.startsWith(q)) return 115 - Math.min(15, (text.length - q.length) * 0.3)

  // Split words (also split camelCase like "WhatsApp" -> "whats app" for acronym matching)
  const camelSplit = candidate
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
  const words = camelSplit.split(/[\s\-_./]+/).filter(Boolean)

  // Word-start prefix (e.g. "code" in "Visual Studio Code")
  for (let i = 0; i < words.length; i++) {
    if (words[i].startsWith(q)) {
      return 92 - i * 3
    }
  }

  // Acronym / initials match (e.g. "vsc" -> "Visual Studio Code", "wa" -> "WhatsApp")
  if (words.length >= 2 && q.length >= 2 && q.length <= words.length) {
    const initials = words.map((w) => w[0]).join('')
    if (initials.startsWith(q)) {
      return 84
    }
    if (initials.includes(q)) {
      return 74
    }
  }

  // Contiguous substring anywhere
  const subIdx = text.indexOf(q)
  if (subIdx >= 0) {
    return 66 - Math.min(18, subIdx * 0.7)
  }

  // Ordered fuzzy subsequence (e.g. "wsp" -> "whatsapp", "cfg" -> "configuracion")
  let qi = 0
  let consecutive = 0
  let score = 20
  let prevMatched = -2

  for (let ti = 0; ti < text.length && qi < q.length; ti++) {
    if (text[ti] === q[qi]) {
      if (ti === prevMatched + 1) {
        consecutive++
        score += 5 + consecutive * 2
      } else {
        consecutive = 0
        score += 2
      }
      // Bonus for matching right after a word separator or at index 0
      if (ti === 0 || /[\s\-_./]/.test(text[ti - 1])) {
        score += 7
      }
      prevMatched = ti
      qi++
    }
  }

  if (qi < q.length) return null
  return Math.min(62, score - Math.min(16, (text.length - q.length) * 0.25))
}

/**
 * Safe recursive-descent arithmetic evaluator (zero `eval` / `Function`).
 * Supports +, -, *, /, %, ^, parentheses, unary +/-, and decimal `.` or `,`.
 */
export function evalMathExpression(raw: string): { expression: string; formatted: string; rawValue: string } | null {
  const trimmed = raw.trim()
  if (trimmed.length < 3 || trimmed.length > 80) return null
  // Must contain at least one arithmetic operator and only valid math characters
  if (!/[+\-*/^%×÷]/.test(trimmed)) return null
  if (!/^[0-9.,\s+\-*/^%()×÷]+$/.test(trimmed)) return null
  // Must contain at least two digits (so things like "-1" or "---" don't trigger)
  if ((trimmed.match(/\d/g)?.length ?? 0) < 2) return null

  const normalized = trimmed
    .replace(/×/g, '*')
    .replace(/÷/g, '/')
    .replace(/,/g, '.')
    .replace(/\s+/g, '')

  let pos = 0

  function peek(): string {
    return normalized[pos] ?? ''
  }

  function parseExpression(): number {
    let left = parseTerm()
    while (peek() === '+' || peek() === '-') {
      const op = normalized[pos++]
      const right = parseTerm()
      left = op === '+' ? left + right : left - right
    }
    return left
  }

  function parseTerm(): number {
    let left = parsePower()
    while (peek() === '*' || peek() === '/' || peek() === '%') {
      const op = normalized[pos++]
      const right = parsePower()
      if (op === '*') left *= right
      else if (op === '/') {
        if (right === 0) return Number.NaN
        left /= right
      } else {
        if (right === 0) return Number.NaN
        left %= right
      }
    }
    return left
  }

  function parsePower(): number {
    const base = parseUnary()
    if (peek() === '^') {
      pos++
      const exp = parsePower()
      return Math.pow(base, exp)
    }
    return base
  }

  function parseUnary(): number {
    if (peek() === '+') {
      pos++
      return parseUnary()
    }
    if (peek() === '-') {
      pos++
      return -parseUnary()
    }
    return parsePrimary()
  }

  function parsePrimary(): number {
    if (peek() === '(') {
      pos++
      const val = parseExpression()
      if (peek() !== ')') return Number.NaN
      pos++
      return val
    }
    const start = pos
    let hasDot = false
    while (pos < normalized.length) {
      const ch = normalized[pos]
      if (ch >= '0' && ch <= '9') {
        pos++
      } else if (ch === '.' && !hasDot) {
        hasDot = true
        pos++
      } else {
        break
      }
    }
    if (pos === start) return Number.NaN
    return Number.parseFloat(normalized.slice(start, pos))
  }

  const value = parseExpression()
  if (pos !== normalized.length || !Number.isFinite(value)) {
    return null
  }

  // Round tiny floating-point noise like 0.30000000000000004
  const clean = Math.round(value * 1e10) / 1e10
  const rawValue = String(clean)
  const formatted = new Intl.NumberFormat('es-ES', {
    maximumFractionDigits: 6,
  }).format(clean)

  return { expression: trimmed, formatted, rawValue }
}

export interface WebTarget {
  kind: 'url' | 'agy'
  url?: string
  prompt?: string
  label: string
  sublabel: string
}

const DOMAIN_RE =
  /^(?:https?:\/\/)?(?:www\.)?[a-z0-9-]+(?:\.[a-z0-9-]+)*\.(?:com|es|org|net|io|dev|app|ai|gg|tv|me|co|edu|gov|uk|de|fr|it|jp|xyz|info)(?:\/[^\s]*)?$/i

export function parseWebTarget(raw: string): WebTarget | null {
  const trimmed = raw.trim()
  if (!trimmed) return null

  // Explicit Antigravity AI prompt prefix: `?pregunta`, `agy pregunta`, or `ai pregunta`
  if (trimmed.startsWith('?') && trimmed.length > 1) {
    const q = trimmed.slice(1).trim()
    if (!q) return null
    return {
      kind: 'agy',
      prompt: q,
      label: `Preguntar a Antigravity: «${q}»`,
      sublabel: 'Chat rápido con agy',
    }
  }

  if (/^(?:agy|ai)\s+.+/i.test(trimmed)) {
    const q = trimmed.replace(/^(?:agy|ai)\s+/i, '').trim()
    if (!q) return null
    return {
      kind: 'agy',
      prompt: q,
      label: `Preguntar a Antigravity: «${q}»`,
      sublabel: 'Chat rápido con agy',
    }
  }

  // Natural questions ending in '?' jump directly to Agy
  if (trimmed.endsWith('?') && trimmed.length >= 4) {
    return {
      kind: 'agy',
      prompt: trimmed,
      label: `Preguntar a Antigravity: «${trimmed}»`,
      sublabel: 'Enter o Tab para preguntar a agy',
    }
  }

  // Direct URL or recognizable domain
  if (/^https?:\/\/\S+$/i.test(trimmed)) {
    return {
      kind: 'url',
      url: trimmed,
      label: trimmed.replace(/^https?:\/\//i, ''),
      sublabel: 'Abrir en navegador',
    }
  }

  if (!trimmed.includes(' ') && DOMAIN_RE.test(trimmed)) {
    return {
      kind: 'url',
      url: `https://${trimmed}`,
      label: trimmed,
      sublabel: 'Abrir URL',
    }
  }

  return null
}
