import { useState, useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { motion, AnimatePresence } from 'framer-motion';
import {
  FilePlus,
  FolderPlus,
  Trash2,
  Folder,
  FileText,
  FileCode2,
  Image as ImageIcon,
  Video,
  Music,
  FileArchive,
  AppWindow,
  File as FileIcon,
  Eye,
  X,
  ExternalLink,
  FolderOpen,
  Copy,
  Play,
  Pause,
  Volume2,
  VolumeX,
  AlertTriangle,
  UploadCloud,
  Check,
} from 'lucide-react';

export interface ShelfItem {
  id: string;
  path: string;
  name: string;
  is_dir: boolean;
  ext: string;
  size_bytes: number;
  added_at_ms: number;
  exists: boolean;
  text_snippet?: string | null;
  child_count?: number | null;
  child_preview?: string[];
  modified_ms?: number | null;
}

export interface FolderChild {
  name: string;
  path: string;
  is_dir: boolean;
  ext: string;
  size_bytes: number;
}

export interface ShelfPreview {
  kind: 'image' | 'video' | 'audio' | 'text' | 'folder' | 'other' | string;
  data_url: string | null;
  text_content: string | null;
  text_truncated: boolean;
  children: FolderChild[];
  total_children: number;
  modified_ms: number | null;
  size_bytes: number;
  note: string | null;
}

interface Props {
  items: ShelfItem[];
  fileDragOver: boolean;
  onAddPaths: (paths: string[]) => void;
  onRemove: (id: string) => void;
  onClearAll: () => void;
  onOpenItem: (item: ShelfItem) => void;
  onRevealItem: (item: ShelfItem) => void;
  onRefresh: () => void;
  onPickerGuard: (active: boolean) => void;
  onOutboundDragChange?: (active: boolean, result?: 'dropped' | 'cancelled' | 'error') => void;
}

interface ContextMenuState {
  item: ShelfItem;
  x: number;
  y: number;
}

const AUDIO_EXTS = new Set(['mp3', 'wav', 'flac', 'ogg', 'm4a', 'aac', 'wma', 'opus']);
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'ico', 'svg', 'jfif']);
const VIDEO_EXTS = new Set(['mp4', 'webm', 'mov', 'mkv', 'avi', 'm4v', 'wmv']);
const CODE_EXTS = new Set([
  'ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs', 'rs', 'py', 'go', 'java', 'c', 'cpp', 'h', 'hpp',
  'cs', 'rb', 'php', 'html', 'css', 'scss', 'json', 'toml', 'yaml', 'yml', 'xml', 'sql', 'sh', 'ps1',
]);
const TEXT_EXTS = new Set(['txt', 'md', 'markdown', 'log', 'csv', 'ini', 'cfg', 'conf', 'env', 'pdf', 'doc', 'docx']);
const ARCHIVE_EXTS = new Set(['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz']);
const BIN_EXTS = new Set(['exe', 'msi', 'bat', 'cmd', 'lnk', 'appx', 'msix']);

const isAudioExt = (ext: string) => AUDIO_EXTS.has(ext.toLowerCase());
const isImageExt = (ext: string) => IMAGE_EXTS.has(ext.toLowerCase());
const isVideoExt = (ext: string) => VIDEO_EXTS.has(ext.toLowerCase());

// Module-level caches so thumbnails & audio waveforms survive tab switches
const thumbCache = new Map<string, string | null>();
const audioDataCache = new Map<string, string>();
const waveformCache = new Map<string, number[]>();

function fallbackWaveform(seedText: string, count = 44): number[] {
  let hash = 2166136261;
  for (let i = 0; i < seedText.length; i++) {
    hash ^= seedText.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  const bars: number[] = [];
  for (let i = 0; i < count; i++) {
    hash ^= i * 37 + 17;
    hash = Math.imul(hash, 16777619);
    const norm = ((hash >>> 0) % 1000) / 1000;
    const envelope = Math.sin((i / (count - 1)) * Math.PI) * 0.45 + 0.55;
    bars.push(Math.max(0.14, Math.min(1, (0.2 + norm * 0.8) * envelope)));
  }
  return bars;
}

async function decodeWaveformPeaks(dataUrl: string, count = 44): Promise<number[]> {
  try {
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return fallbackWaveform(dataUrl.slice(0, 64), count);

    const res = await fetch(dataUrl);
    const buf = await res.arrayBuffer();
    const ctx = new AudioCtx();
    try {
      const audioBuf = await ctx.decodeAudioData(buf.slice(0));
      const channel = audioBuf.getChannelData(0);
      const blockSize = Math.max(1, Math.floor(channel.length / count));
      const raw: number[] = [];
      let maxVal = 0.001;
      for (let i = 0; i < count; i++) {
        const start = i * blockSize;
        const end = Math.min(channel.length, start + blockSize);
        let peak = 0;
        const step = Math.max(1, Math.floor((end - start) / 64));
        for (let j = start; j < end; j += step) {
          const v = Math.abs(channel[j]);
          if (v > peak) peak = v;
        }
        raw.push(peak);
        if (peak > maxVal) maxVal = peak;
      }
      return raw.map((v) => Math.max(0.12, Math.min(1, v / maxVal)));
    } finally {
      await ctx.close().catch(() => {});
    }
  } catch {
    return fallbackWaveform(dataUrl.slice(0, 64), count);
  }
}

function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || bytes < 0) return '';
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let val = bytes / 1024;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val < 10 ? val.toFixed(1) : Math.round(val)} ${units[idx]}`;
}

function formatAudioClock(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return '0:00';
  const total = Math.floor(sec);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${s < 10 ? '0' : ''}${s}`;
}

function formatModifiedDate(ms: number | null | undefined): string {
  if (!ms) return '';
  try {
    return new Date(ms).toLocaleDateString('es-ES', {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    });
  } catch {
    return '';
  }
}

function getItemVisual(item: ShelfItem) {
  if (item.is_dir) {
    return { Icon: Folder, color: 'text-amber-300', bg: 'bg-amber-400/12 border-amber-300/20' };
  }
  const e = item.ext.toLowerCase();
  if (isImageExt(e)) {
    return { Icon: ImageIcon, color: 'text-sky-300', bg: 'bg-sky-400/12 border-sky-300/20' };
  }
  if (isVideoExt(e)) {
    return { Icon: Video, color: 'text-violet-300', bg: 'bg-violet-400/12 border-violet-300/20' };
  }
  if (isAudioExt(e)) {
    return { Icon: Music, color: 'text-emerald-300', bg: 'bg-emerald-400/12 border-emerald-300/20' };
  }
  if (CODE_EXTS.has(e)) {
    return { Icon: FileCode2, color: 'text-cyan-300', bg: 'bg-cyan-400/12 border-cyan-300/20' };
  }
  if (TEXT_EXTS.has(e)) {
    return { Icon: FileText, color: 'text-zinc-200', bg: 'bg-white/10 border-white/15' };
  }
  if (ARCHIVE_EXTS.has(e)) {
    return { Icon: FileArchive, color: 'text-orange-300', bg: 'bg-orange-400/12 border-orange-300/20' };
  }
  if (BIN_EXTS.has(e)) {
    return { Icon: AppWindow, color: 'text-indigo-300', bg: 'bg-indigo-400/12 border-indigo-300/20' };
  }
  return { Icon: FileIcon, color: 'text-white/75', bg: 'bg-white/[0.07] border-white/12' };
}

function WaveformBars({
  peaks,
  progress,
  onSeek,
  className = '',
}: {
  peaks: number[];
  progress: number;
  onSeek?: (ratio: number) => void;
  className?: string;
}) {
  return (
    <div
      className={`flex items-center gap-[2px] ${onSeek ? 'cursor-pointer' : ''} ${className}`}
      onPointerDown={(e) => {
        e.stopPropagation();
        if (!onSeek) return;
        const rect = e.currentTarget.getBoundingClientRect();
        const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
        onSeek(ratio);
      }}
    >
      {peaks.map((amp, i) => {
        const barRatio = (i + 0.5) / peaks.length;
        const active = barRatio <= progress;
        return (
          <div
            key={i}
            className={`flex-1 rounded-full transition-colors duration-100 ${
              active ? 'bg-emerald-400' : 'bg-white/25'
            }`}
            style={{ height: `${Math.round(Math.max(16, amp * 100))}%` }}
          />
        );
      })}
    </div>
  );
}

export function ShelfTab({
  items,
  fileDragOver,
  onAddPaths,
  onRemove,
  onClearAll,
  onOpenItem,
  onRevealItem,
  onPickerGuard,
  onOutboundDragChange,
}: Props) {
  const containerRef = useRef<HTMLDivElement>(null);

  const [thumbVersion, setThumbVersion] = useState(0);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [copiedPath, setCopiedPath] = useState<string | null>(null);

  // Outbound Windows drag-and-drop tracking
  const dragIntentRef = useRef<{ item: ShelfItem; startX: number; startY: number } | null>(null);
  const suppressClickRef = useRef(false);
  const [draggingPath, setDraggingPath] = useState<string | null>(null);
  const onOutboundDragChangeRef = useRef(onOutboundDragChange);
  onOutboundDragChangeRef.current = onOutboundDragChange;

  // Quick Look overlay state
  const [previewItem, setPreviewItem] = useState<ShelfItem | null>(null);
  const [previewData, setPreviewData] = useState<ShelfPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);

  // Audio playback state (inside Quick Look only)
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [audioPlaying, setAudioPlaying] = useState(false);
  const [audioMuted, setAudioMuted] = useState(false);
  const [audioTime, setAudioTime] = useState(0);
  const [audioDuration, setAudioDuration] = useState(0);
  const [audioPeaks, setAudioPeaks] = useState<number[]>([]);

  // Fetch Windows Shell thumbnails/icons for ALL existing items
  useEffect(() => {
    let cancelled = false;
    const pending = items.filter((item) => item.exists && !thumbCache.has(item.path));
    if (pending.length === 0) return;

    (async () => {
      for (const item of pending) {
        if (cancelled) break;
        try {
          const url = await invoke<string | null>('get_shelf_thumbnail', { path: item.path });
          thumbCache.set(item.path, url ?? null);
        } catch {
          thumbCache.set(item.path, null);
        }
        if (!cancelled) {
          setThumbVersion((v) => v + 1);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [items]);

  // Native Windows outbound drag initiation when pointer moves >= 6px with primary button held
  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      const intent = dragIntentRef.current;
      if (!intent) return;
      if ((e.buttons & 1) === 0) {
        dragIntentRef.current = null;
        return;
      }
      if (Math.hypot(e.clientX - intent.startX, e.clientY - intent.startY) < 6) {
        return;
      }

      dragIntentRef.current = null;
      suppressClickRef.current = true;
      setDraggingPath(intent.item.path);
      setContextMenu(null);
      onOutboundDragChangeRef.current?.(true);

      invoke<'dropped' | 'cancelled'>('start_shelf_drag', { path: intent.item.path })
        .then((res) => {
          onOutboundDragChangeRef.current?.(false, res);
        })
        .catch(() => {
          onOutboundDragChangeRef.current?.(false, 'error');
        })
        .finally(() => {
          setDraggingPath(null);
          window.setTimeout(() => {
            suppressClickRef.current = false;
          }, 160);
        });
    };

    const clearIntent = () => {
      dragIntentRef.current = null;
    };

    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', clearIntent);
    window.addEventListener('pointercancel', clearIntent);
    return () => {
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', clearIntent);
      window.removeEventListener('pointercancel', clearIntent);
    };
  }, []);

  // Dismiss context menu on outside click
  useEffect(() => {
    if (!contextMenu) return;
    const onDown = () => setContextMenu(null);
    window.addEventListener('pointerdown', onDown);
    return () => window.removeEventListener('pointerdown', onDown);
  }, [contextMenu]);

  // Escape closes context menu first, otherwise Quick Look modal
  useEffect(() => {
    if (!contextMenu && !previewItem) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        if (contextMenu) {
          setContextMenu(null);
        } else if (previewItem) {
          closePreview();
        }
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [contextMenu, previewItem]);

  // Cleanup audio when preview closes
  useEffect(() => {
    return () => {
      if (audioRef.current) {
        audioRef.current.pause();
        audioRef.current.src = '';
      }
    };
  }, []);

  function closePreview() {
    if (audioRef.current) {
      audioRef.current.pause();
      audioRef.current.src = '';
      audioRef.current = null;
    }
    setAudioPlaying(false);
    setAudioTime(0);
    setAudioDuration(0);
    setPreviewItem(null);
    setPreviewData(null);
    setPreviewError(null);
  }

  async function openPreview(item: ShelfItem) {
    setContextMenu(null);
    if (audioRef.current) {
      audioRef.current.pause();
      audioRef.current.src = '';
      audioRef.current = null;
    }
    setAudioPlaying(false);
    setAudioTime(0);
    setAudioDuration(0);
    setPreviewItem(item);
    setPreviewData(null);
    setPreviewError(null);
    setPreviewLoading(true);

    try {
      const data = await invoke<ShelfPreview>('get_shelf_preview', { path: item.path });
      setPreviewData(data);

      if (data.kind === 'audio' && data.data_url) {
        audioDataCache.set(item.path, data.data_url);
        const cachedPeaks = waveformCache.get(item.path);
        if (cachedPeaks) {
          setAudioPeaks(cachedPeaks);
        } else {
          const decoded = await decodeWaveformPeaks(data.data_url, 44);
          waveformCache.set(item.path, decoded);
          setAudioPeaks(decoded);
        }
      } else if (data.kind === 'audio') {
        setAudioPeaks(fallbackWaveform(item.name, 44));
      }
    } catch (err) {
      setPreviewError(String(err));
    } finally {
      setPreviewLoading(false);
    }
  }

  function toggleAudioPlay() {
    if (!previewData?.data_url) return;
    if (!audioRef.current) {
      const el = new Audio(previewData.data_url);
      el.muted = audioMuted;
      el.addEventListener('timeupdate', () => setAudioTime(el.currentTime));
      el.addEventListener('loadedmetadata', () => setAudioDuration(el.duration || 0));
      el.addEventListener('ended', () => {
        setAudioPlaying(false);
        setAudioTime(0);
      });
      audioRef.current = el;
    }
    if (audioPlaying) {
      audioRef.current.pause();
      setAudioPlaying(false);
    } else {
      audioRef.current.play().then(() => setAudioPlaying(true)).catch(() => {});
    }
  }

  function handleAudioSeek(ratio: number) {
    const el = audioRef.current;
    if (!el || !Number.isFinite(el.duration) || el.duration <= 0) return;
    const next = ratio * el.duration;
    el.currentTime = next;
    setAudioTime(next);
  }

  function toggleAudioMute() {
    const next = !audioMuted;
    setAudioMuted(next);
    if (audioRef.current) {
      audioRef.current.muted = next;
    }
  }

  async function handlePick(folders: boolean) {
    onPickerGuard(true);
    try {
      const selected = await invoke<string[]>('pick_shelf_entries', { pickFolders: folders });
      if (selected && selected.length > 0) {
        onAddPaths(selected);
      }
    } catch {
      // ignore picker errors
    } finally {
      onPickerGuard(false);
    }
  }

  async function handleCopyPath(path: string) {
    setContextMenu(null);
    try {
      await navigator.clipboard.writeText(path);
      setCopiedPath(path);
      setTimeout(() => {
        setCopiedPath((prev) => (prev === path ? null : prev));
      }, 1500);
    } catch {
      // ignore clipboard error
    }
  }

  function handleTileContextMenu(e: React.MouseEvent, item: ShelfItem) {
    e.preventDefault();
    e.stopPropagation();
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect) return;
    const menuW = 192;
    const menuH = 190;
    const relX = e.clientX - rect.left;
    const relY = e.clientY - rect.top;
    const clampedX = Math.max(8, Math.min(rect.width - menuW - 8, relX));
    const clampedY = Math.max(8, Math.min(rect.height - menuH - 8, relY));
    setContextMenu({ item, x: clampedX, y: clampedY });
  }

  // Trigger dependency read for thumbVersion so re-renders pick up fresh thumbCache
  void thumbVersion;

  return (
    <div
      ref={containerRef}
      className="relative flex h-full w-full flex-col select-none text-white"
    >
      {/* Top Toolbar */}
      <div className="mb-2.5 flex items-center justify-between gap-2 px-1">
        <div className="flex items-center gap-2">
          <span className="text-[13px] font-semibold tracking-tight text-white/95">
            Archivos
          </span>
          <span className="rounded-full border border-white/10 bg-white/[0.06] px-2 py-0.5 text-[10px] font-medium tabular-nums text-white/65">
            {items.length}
          </span>
          {copiedPath && (
            <span className="inline-flex items-center gap-1 rounded-full border border-emerald-400/25 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
              <Check className="h-2.5 w-2.5" />
              Ruta copiada
            </span>
          )}
        </div>

        <div
          className="flex items-center gap-1.5"
          onPointerDown={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            onClick={() => handlePick(false)}
            className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-white/[0.06] px-2.5 py-1 text-[11px] font-medium text-white/85 transition hover:border-white/20 hover:bg-white/[0.11] active:scale-95"
            title="Añadir archivos"
          >
            <FilePlus className="h-3.5 w-3.5 text-emerald-300" />
            Archivo
          </button>
          <button
            type="button"
            onClick={() => handlePick(true)}
            className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-white/[0.06] px-2.5 py-1 text-[11px] font-medium text-white/85 transition hover:border-white/20 hover:bg-white/[0.11] active:scale-95"
            title="Añadir carpeta"
          >
            <FolderPlus className="h-3.5 w-3.5 text-sky-300" />
            Carpeta
          </button>
          {items.length > 0 && (
            <button
              type="button"
              onClick={onClearAll}
              className="inline-flex items-center justify-center rounded-lg border border-white/10 bg-white/[0.05] p-1.5 text-white/55 transition hover:border-red-400/30 hover:bg-red-500/15 hover:text-red-300 active:scale-95"
              title="Vaciar lista"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Main Grid / Empty Area */}
      <div className="nusa-scroll relative min-h-0 flex-1 overflow-y-auto pr-0.5 [scrollbar-width:thin] [scrollbar-color:rgba(255,255,255,0.16)_transparent]">
        {items.length === 0 ? (
          <div
            onPointerDown={(e) => e.stopPropagation()}
            className="flex h-full flex-col items-center justify-center rounded-2xl border border-dashed border-white/15 bg-white/[0.025] px-6 text-center"
          >
            <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl border border-white/12 bg-white/[0.06] text-emerald-300 shadow-inner">
              <UploadCloud className="h-6 w-6" />
            </div>
            <p className="text-[13px] font-medium text-white/90">
              Arrastra archivos o carpetas aquí
            </p>
            <p className="mt-1 max-w-[300px] text-[11px] leading-relaxed text-white/50">
              Acceso rápido estilo Explorador de Windows. Luego podrás arrastrarlos directamente a Discord, WhatsApp u otras apps.
            </p>
            <div className="mt-4 flex items-center gap-2">
              <button
                type="button"
                onClick={() => handlePick(false)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/12 bg-white/[0.08] px-3 py-1.5 text-[11px] font-medium text-white/90 transition hover:bg-white/[0.14]"
              >
                <FilePlus className="h-3.5 w-3.5 text-emerald-300" />
                Elegir archivo
              </button>
              <button
                type="button"
                onClick={() => handlePick(true)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/12 bg-white/[0.08] px-3 py-1.5 text-[11px] font-medium text-white/90 transition hover:bg-white/[0.14]"
              >
                <FolderPlus className="h-3.5 w-3.5 text-sky-300" />
                Elegir carpeta
              </button>
            </div>
          </div>
        ) : (
          <div className="grid grid-cols-4 gap-2 pb-1">
            {items.map((item) => {
              const thumbUrl = item.exists ? thumbCache.get(item.path) ?? null : null;
              const isMediaThumb = isImageExt(item.ext) || isVideoExt(item.ext);
              const visual = getItemVisual(item);
              const FallbackIcon = visual.Icon;
              const isDragging = draggingPath === item.path;

              return (
                <div
                  key={item.id}
                  draggable={false}
                  onPointerDown={(e) => {
                    e.stopPropagation();
                    if (e.button === 0 && item.exists) {
                      dragIntentRef.current = {
                        item,
                        startX: e.clientX,
                        startY: e.clientY,
                      };
                    }
                  }}
                  onClick={() => {
                    if (suppressClickRef.current) return;
                    onOpenItem(item);
                  }}
                  onContextMenu={(e) => handleTileContextMenu(e, item)}
                  title={`${item.name}\n${item.path}`}
                  className={`group relative flex cursor-pointer flex-col items-center rounded-xl border px-1.5 py-2.5 transition-all duration-150 ${
                    isDragging
                      ? 'scale-[0.96] border-emerald-400/40 bg-emerald-500/12'
                      : 'border-transparent hover:border-white/12 hover:bg-white/[0.08] active:scale-[0.97]'
                  } ${!item.exists ? 'opacity-55' : ''}`}
                >
                  {/* Hover actions (Preview & Remove) */}
                  <div
                    className="absolute top-1 right-1 z-10 flex items-center gap-0.5 opacity-0 transition-opacity duration-150 group-hover:opacity-100"
                    onPointerDown={(e) => e.stopPropagation()}
                  >
                    {item.exists && (
                      <button
                        type="button"
                        onPointerDown={(e) => e.stopPropagation()}
                        onClick={(e) => {
                          e.stopPropagation();
                          openPreview(item);
                        }}
                        className="flex h-5 w-5 items-center justify-center rounded-md border border-white/12 bg-[#14171d]/90 text-white/75 backdrop-blur-md transition hover:border-white/25 hover:bg-white/15 hover:text-white"
                        title="Vista previa"
                      >
                        <Eye className="h-2.5 w-2.5" />
                      </button>
                    )}
                    <button
                      type="button"
                      onPointerDown={(e) => e.stopPropagation()}
                      onClick={(e) => {
                        e.stopPropagation();
                        onRemove(item.id);
                      }}
                      className="flex h-5 w-5 items-center justify-center rounded-md border border-white/12 bg-[#14171d]/90 text-white/70 backdrop-blur-md transition hover:border-red-400/35 hover:bg-red-500/25 hover:text-red-200"
                      title="Quitar"
                    >
                      <X className="h-2.5 w-2.5" />
                    </button>
                  </div>

                  {/* Native Windows Icon / Thumbnail */}
                  <div className="relative mb-1.5 flex h-12 w-12 shrink-0 items-center justify-center">
                    {thumbUrl ? (
                      <>
                        <img
                          src={thumbUrl}
                          alt={item.name}
                          draggable={false}
                          className={
                            isMediaThumb
                              ? 'h-12 w-12 rounded-xl object-cover shadow-[0_6px_16px_rgba(0,0,0,0.45)] ring-1 ring-white/15'
                              : 'h-12 w-12 object-contain drop-shadow-[0_6px_12px_rgba(0,0,0,0.45)]'
                          }
                        />
                        {isVideoExt(item.ext) && (
                          <span className="pointer-events-none absolute right-0.5 bottom-0.5 flex h-4 w-4 items-center justify-center rounded-full border border-white/25 bg-black/70 text-white shadow">
                            <Play className="h-2 w-2 translate-x-[0.5px] fill-current" />
                          </span>
                        )}
                      </>
                    ) : (
                      <div
                        className={`flex h-11 w-11 items-center justify-center rounded-xl border ${visual.bg} ${visual.color}`}
                      >
                        <FallbackIcon className="h-6 w-6" />
                      </div>
                    )}

                    {!item.exists && (
                      <span
                        className="absolute -right-0.5 -bottom-0.5 flex h-4 w-4 items-center justify-center rounded-full border border-amber-400/40 bg-amber-500/25 text-amber-300"
                        title="No encontrado en disco"
                      >
                        <AlertTriangle className="h-2.5 w-2.5" />
                      </span>
                    )}
                  </div>

                  {/* Centered Windows-style filename */}
                  <span className="line-clamp-2 w-full break-words text-center text-[11px] leading-[1.25] font-medium text-white/92">
                    {item.name}
                  </span>
                </div>
              );
            })}
          </div>
        )}

        {/* Active Drag-Drop Overlay */}
        <AnimatePresence>
          {fileDragOver && (
            <motion.div
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              className="pointer-events-none absolute inset-0 z-20 flex flex-col items-center justify-center rounded-2xl border-2 border-dashed border-emerald-400/70 bg-emerald-950/55 backdrop-blur-sm"
            >
              <UploadCloud className="mb-2 h-8 w-8 text-emerald-300" />
              <p className="text-[13px] font-semibold text-emerald-100">
                Suelta aquí para fijar en Zenith
              </p>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Subtle Bottom Hint */}
      {items.length > 0 && (
        <p className="mt-1.5 text-center text-[10px] text-white/40">
          Clic para abrir · Arrastra fuera a Discord/WhatsApp · Clic derecho para opciones
        </p>
      )}

      {/* Optical Glass Right-Click Context Menu */}
      <AnimatePresence>
        {contextMenu && (
          <motion.div
            initial={{ opacity: 0, scale: 0.95, y: -4 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: -4 }}
            transition={{ duration: 0.12 }}
            onPointerDown={(e) => e.stopPropagation()}
            style={{ left: contextMenu.x, top: contextMenu.y }}
            className="absolute z-30 w-48 overflow-hidden rounded-xl border border-white/15 bg-[#12151c]/95 p-1 shadow-[0_14px_34px_rgba(0,0,0,0.65)] backdrop-blur-xl"
          >
            <div className="truncate border-b border-white/10 px-2.5 py-1.5 text-[10px] font-medium text-white/50">
              {contextMenu.item.name}
            </div>
            <button
              type="button"
              onClick={() => {
                const target = contextMenu.item;
                setContextMenu(null);
                onOpenItem(target);
              }}
              className="mt-0.5 flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[11.5px] font-medium text-white/90 transition hover:bg-white/10"
            >
              <ExternalLink className="h-3.5 w-3.5 text-emerald-300" />
              Abrir
            </button>
            {contextMenu.item.exists && (
              <button
                type="button"
                onClick={() => openPreview(contextMenu.item)}
                className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[11.5px] font-medium text-white/90 transition hover:bg-white/10"
              >
                <Eye className="h-3.5 w-3.5 text-sky-300" />
                Vista previa
              </button>
            )}
            <button
              type="button"
              onClick={() => {
                const target = contextMenu.item;
                setContextMenu(null);
                onRevealItem(target);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[11.5px] font-medium text-white/90 transition hover:bg-white/10"
            >
              <FolderOpen className="h-3.5 w-3.5 text-amber-300" />
              Mostrar en Explorador
            </button>
            <button
              type="button"
              onClick={() => handleCopyPath(contextMenu.item.path)}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[11.5px] font-medium text-white/90 transition hover:bg-white/10"
            >
              <Copy className="h-3.5 w-3.5 text-white/65" />
              Copiar ruta
            </button>
            <div className="my-1 h-px bg-white/10" />
            <button
              type="button"
              onClick={() => {
                const targetId = contextMenu.item.id;
                setContextMenu(null);
                onRemove(targetId);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[11.5px] font-medium text-red-300 transition hover:bg-red-500/15"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Quitar
            </button>
          </motion.div>
        )}
      </AnimatePresence>

      {/* In-Place Quick Look Preview Overlay */}
      <AnimatePresence>
        {previewItem && (
          <motion.div
            initial={{ opacity: 0, scale: 0.97 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.97 }}
            transition={{ duration: 0.16 }}
            onPointerDown={(e) => e.stopPropagation()}
            className="absolute inset-0 z-40 flex flex-col overflow-hidden rounded-2xl border border-white/14 bg-[#0d1016]/96 p-3 shadow-2xl backdrop-blur-xl"
          >
            {/* Preview Header */}
            <div className="mb-2.5 flex items-center justify-between gap-2 border-b border-white/10 pb-2">
              <div className="min-w-0 flex-1">
                <p className="truncate text-[12.5px] font-semibold text-white/95">
                  {previewItem.name}
                </p>
                <p className="truncate text-[10px] text-white/45">
                  {[
                    previewItem.is_dir ? 'Carpeta' : previewItem.ext ? previewItem.ext.toUpperCase() : 'Archivo',
                    previewItem.is_dir ? null : formatBytes(previewData?.size_bytes ?? previewItem.size_bytes),
                    formatModifiedDate(previewData?.modified_ms ?? previewItem.modified_ms),
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </p>
              </div>
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => onOpenItem(previewItem)}
                  className="inline-flex items-center gap-1 rounded-lg border border-white/12 bg-white/[0.07] px-2 py-1 text-[10.5px] font-medium text-white/90 transition hover:bg-white/[0.14]"
                  title="Abrir en Windows"
                >
                  <ExternalLink className="h-3 w-3 text-emerald-300" />
                  Abrir
                </button>
                <button
                  type="button"
                  onClick={() => onRevealItem(previewItem)}
                  className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/12 bg-white/[0.07] text-white/75 transition hover:bg-white/[0.14] hover:text-white"
                  title="Mostrar en Explorador"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={closePreview}
                  className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/12 bg-white/[0.07] text-white/75 transition hover:bg-white/[0.14] hover:text-white"
                  title="Cerrar vista previa"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>

            {/* Preview Body */}
            <div className="min-h-0 flex-1 overflow-hidden">
              {previewLoading ? (
                <div className="flex h-full items-center justify-center text-[12px] text-white/55">
                  Cargando vista previa...
                </div>
              ) : previewError ? (
                <div className="flex h-full flex-col items-center justify-center px-4 text-center">
                  <AlertTriangle className="mb-2 h-7 w-7 text-amber-300" />
                  <p className="text-[12px] text-white/80">{previewError}</p>
                </div>
              ) : previewData?.kind === 'image' && previewData.data_url ? (
                <div className="flex h-full flex-col items-center justify-center rounded-xl bg-black/35 p-2">
                  <img
                    src={previewData.data_url}
                    alt={previewItem.name}
                    draggable={false}
                    className="max-h-full max-w-full rounded-lg object-contain"
                  />
                  {previewData.note && (
                    <p className="mt-1.5 text-[10px] text-white/45">{previewData.note}</p>
                  )}
                </div>
              ) : previewData?.kind === 'video' && previewData.data_url ? (
                <div className="flex h-full items-center justify-center rounded-xl bg-black/45 p-1.5">
                  <video
                    src={previewData.data_url}
                    controls
                    autoPlay
                    className="max-h-full max-w-full rounded-lg"
                  />
                </div>
              ) : previewData?.kind === 'audio' ? (
                <div className="flex h-full flex-col justify-between rounded-xl border border-white/10 bg-white/[0.03] p-4">
                  <div className="flex items-center gap-3">
                    <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl border border-emerald-400/25 bg-emerald-500/15 text-emerald-300">
                      <Music className="h-6 w-6" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-semibold text-white/95">
                        {previewItem.name}
                      </p>
                      <p className="text-[11px] text-white/50">
                        {previewItem.ext ? previewItem.ext.toUpperCase() : 'Audio'} ·{' '}
                        {formatBytes(previewData.size_bytes)}
                      </p>
                      {previewData.note && (
                        <p className="mt-0.5 text-[10px] text-amber-300/80">{previewData.note}</p>
                      )}
                    </div>
                  </div>

                  <div className="my-3 flex h-24 items-center rounded-xl border border-white/10 bg-black/25 px-3 py-2">
                    <WaveformBars
                      peaks={
                        audioPeaks.length > 0
                          ? audioPeaks
                          : fallbackWaveform(previewItem.name, 44)
                      }
                      progress={audioDuration > 0 ? audioTime / audioDuration : 0}
                      onSeek={previewData.data_url ? handleAudioSeek : undefined}
                      className="h-full w-full"
                    />
                  </div>

                  <div className="flex items-center justify-between gap-3">
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        disabled={!previewData.data_url}
                        onClick={toggleAudioPlay}
                        className="flex h-9 w-9 items-center justify-center rounded-full bg-emerald-500 text-black transition hover:bg-emerald-400 disabled:opacity-40"
                      >
                        {audioPlaying ? (
                          <Pause className="h-4 w-4 fill-current" />
                        ) : (
                          <Play className="h-4 w-4 translate-x-[0.5px] fill-current" />
                        )}
                      </button>
                      <button
                        type="button"
                        onClick={toggleAudioMute}
                        className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/10 bg-white/[0.06] text-white/75 transition hover:bg-white/[0.12] hover:text-white"
                      >
                        {audioMuted ? (
                          <VolumeX className="h-3.5 w-3.5" />
                        ) : (
                          <Volume2 className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                    <span className="text-[11px] font-medium tabular-nums text-white/60">
                      {formatAudioClock(audioTime)} / {formatAudioClock(audioDuration)}
                    </span>
                  </div>
                </div>
              ) : previewData?.kind === 'text' && previewData.text_content !== null ? (
                <div className="flex h-full flex-col overflow-hidden rounded-xl border border-white/10 bg-black/35">
                  <pre className="nusa-scroll min-h-0 flex-1 overflow-auto p-3 font-mono text-[11px] leading-relaxed whitespace-pre-wrap break-words text-white/85 [scrollbar-width:thin]">
                    {previewData.text_content}
                  </pre>
                  {previewData.text_truncated && (
                    <div className="border-t border-white/10 bg-white/[0.03] px-3 py-1 text-[10px] text-white/45">
                      Vista previa recortada a los primeros fragmentos del archivo.
                    </div>
                  )}
                </div>
              ) : previewData?.kind === 'folder' ? (
                <div className="flex h-full flex-col overflow-hidden rounded-xl border border-white/10 bg-black/25 p-2">
                  <div className="mb-1.5 flex items-center justify-between px-1.5 text-[10.5px] text-white/55">
                    <span>Contenido de la carpeta</span>
                    <span>{previewData.total_children} elementos</span>
                  </div>
                  <div className="nusa-scroll min-h-0 flex-1 space-y-1 overflow-y-auto pr-1 [scrollbar-width:thin]">
                    {previewData.children.length === 0 ? (
                      <div className="flex h-full items-center justify-center text-[11.5px] text-white/45">
                        Carpeta vacía
                      </div>
                    ) : (
                      previewData.children.map((child) => (
                        <button
                          key={child.path}
                          type="button"
                          onClick={() =>
                            onOpenItem({
                              id: child.path,
                              path: child.path,
                              name: child.name,
                              is_dir: child.is_dir,
                              ext: child.ext,
                              size_bytes: child.size_bytes,
                              added_at_ms: 0,
                              exists: true,
                            })
                          }
                          className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-[11.5px] text-white/85 transition hover:bg-white/[0.08]"
                        >
                          {child.is_dir ? (
                            <Folder className="h-3.5 w-3.5 shrink-0 text-amber-300" />
                          ) : (
                            <FileIcon className="h-3.5 w-3.5 shrink-0 text-white/55" />
                          )}
                          <span className="truncate">{child.name}</span>
                        </button>
                      ))
                    )}
                  </div>
                </div>
              ) : (
                <div className="flex h-full flex-col items-center justify-center gap-3 rounded-xl border border-white/10 bg-white/[0.03] p-4 text-center">
                  {previewData?.data_url ? (
                    <img
                      src={previewData.data_url}
                      alt={previewItem.name}
                      draggable={false}
                      className="h-20 w-20 object-contain drop-shadow-[0_10px_20px_rgba(0,0,0,0.5)]"
                    />
                  ) : (
                    <FileIcon className="h-12 w-12 text-white/45" />
                  )}
                  <div className="space-y-0.5">
                    <p className="text-[12.5px] font-medium text-white/90">{previewItem.name}</p>
                    <p className="text-[10.5px] text-white/50">
                      {previewData?.note ||
                        formatBytes(previewData?.size_bytes ?? previewItem.size_bytes) ||
                        'Sin vista previa integrada'}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => onOpenItem(previewItem)}
                    className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.08] px-3 py-1.5 text-[11.5px] font-medium text-white transition hover:bg-white/[0.15]"
                  >
                    <ExternalLink className="h-3.5 w-3.5 text-emerald-300" />
                    Abrir con Windows
                  </button>
                </div>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
