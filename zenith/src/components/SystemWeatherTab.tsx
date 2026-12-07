import { invoke } from '@tauri-apps/api/core'
import { motion } from 'framer-motion'
import {
  Cloud,
  CloudDrizzle,
  CloudFog,
  CloudLightning,
  CloudRain,
  CloudSnow,
  CloudSun,
  Cpu,
  Gauge,
  MemoryStick,
  Moon,
  RefreshCw,
  Sun,
  Thermometer,
  Wind,
} from 'lucide-react'
import { useEffect, useState } from 'react'

export interface SystemStats {
  cpu_percent: number
  ram_percent: number
  ram_used_gb: number
  ram_total_gb: number
  gpu_name: string | null
  gpu_percent: number | null
  gpu_temp_c: number | null
  vram_used_gb: number | null
  vram_total_gb: number | null
}

export interface HourlyForecast {
  time: string
  temp_c: number
  weather_code: number
}

export interface WeatherData {
  city: string
  temp_c: number
  feels_like_c: number
  min_c: number
  max_c: number
  wind_kmh: number
  weather_code: number
  is_day: boolean
  hourly: HourlyForecast[]
}

interface Props {
  weather: WeatherData | null
  weatherLoading: boolean
  weatherError: string | null
  onRefreshWeather: () => void
  isActiveView: boolean
}

export function WeatherIcon({
  code,
  isDay = true,
  className,
}: {
  code: number
  isDay?: boolean
  className?: string
}) {
  if (code === 0) return isDay ? <Sun className={className} /> : <Moon className={className} />
  if (code <= 2) return <CloudSun className={className} />
  if (code === 3) return <Cloud className={className} />
  if (code === 45 || code === 48) return <CloudFog className={className} />
  if (code >= 51 && code <= 57) return <CloudDrizzle className={className} />
  if ((code >= 61 && code <= 67) || (code >= 80 && code <= 82)) {
    return <CloudRain className={className} />
  }
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) {
    return <CloudSnow className={className} />
  }
  if (code >= 95) return <CloudLightning className={className} />
  return <Cloud className={className} />
}

function weatherLabel(code: number): string {
  if (code === 0) return 'Despejado'
  if (code <= 2) return 'Parcialmente nublado'
  if (code === 3) return 'Nublado'
  if (code === 45 || code === 48) return 'Niebla'
  if (code >= 51 && code <= 57) return 'Llovizna'
  if ((code >= 61 && code <= 67) || (code >= 80 && code <= 82)) return 'Lluvia'
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return 'Nieve'
  if (code >= 95) return 'Tormenta'
  return 'Variable'
}

function usageColor(pct: number): string {
  if (pct >= 85) return '#F87171'
  if (pct >= 65) return '#FBBF24'
  return '#FFFFFF'
}

function tempColor(c: number): string {
  if (c >= 80) return '#F87171'
  if (c >= 65) return '#FBBF24'
  return '#34D399'
}

const EMPTY_STATS: SystemStats = {
  cpu_percent: 0,
  ram_percent: 0,
  ram_used_gb: 0,
  ram_total_gb: 0,
  gpu_name: null,
  gpu_percent: null,
  gpu_temp_c: null,
  vram_used_gb: null,
  vram_total_gb: null,
}

export function SystemWeatherTab({
  weather,
  weatherLoading,
  weatherError,
  onRefreshWeather,
  isActiveView,
}: Props) {
  const [stats, setStats] = useState<SystemStats>(EMPTY_STATS)

  useEffect(() => {
    if (!isActiveView) return
    let active = true
    const poll = async () => {
      try {
        const s = await invoke<SystemStats>('get_system_stats')
        if (active) setStats(s)
      } catch {
        // Ignore transient errors
      }
    }
    void poll()
    const id = setInterval(() => void poll(), 1600)
    return () => {
      active = false
      clearInterval(id)
    }
  }, [isActiveView])

  return (
    <div className="flex h-full flex-col gap-3">
      {/* Weather Hero Card */}
      <div className="optical-surface flex flex-col justify-between rounded-[20px] px-4 py-3.5">
        <div className="flex items-start justify-between gap-3">
          {weather ? (
            <>
              <div className="flex items-center gap-3">
                <div className="flex h-11 w-11 items-center justify-center rounded-2xl border border-white/12 bg-white/[0.06] text-white">
                  <WeatherIcon
                    code={weather.weather_code}
                    isDay={weather.is_day}
                    className="h-6 w-6"
                  />
                </div>
                <div>
                  <div className="flex items-baseline gap-2">
                    <span className="font-display text-3xl font-semibold leading-none tracking-tight text-white tabular-nums">
                      {Math.round(weather.temp_c)}°
                    </span>
                    <span className="text-xs font-medium text-white/80">
                      {weatherLabel(weather.weather_code)}
                    </span>
                  </div>
                  <div className="mt-1 flex items-center gap-2 text-[11px] text-[#A1A6B3]">
                    <span className="truncate font-medium text-white/75">{weather.city}</span>
                    <span>·</span>
                    <span className="tabular-nums">
                      {Math.round(weather.min_c)}° / {Math.round(weather.max_c)}°
                    </span>
                    <span>·</span>
                    <span className="flex items-center gap-0.5 tabular-nums">
                      <Wind className="h-3 w-3 text-white/45" />
                      {Math.round(weather.wind_kmh)} km/h
                    </span>
                  </div>
                </div>
              </div>
            </>
          ) : (
            <div className="py-2 text-xs text-white/50">
              {weatherLoading
                ? 'Cargando clima...'
                : weatherError || 'Sin datos de clima disponibles'}
            </div>
          )}

          <motion.button
            whileTap={{ rotate: 180 }}
            onClick={onRefreshWeather}
            className="cursor-pointer rounded-lg p-1 text-white/45 transition hover:bg-white/10 hover:text-white"
            title="Actualizar clima"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${weatherLoading ? 'animate-spin' : ''}`} />
          </motion.button>
        </div>

        {/* Hourly strip */}
        {weather && weather.hourly.length > 0 && (
          <div className="mt-3 grid grid-cols-5 gap-1.5 border-t border-white/[0.08] pt-2.5">
            {weather.hourly.map((h) => (
              <div
                key={h.time}
                className="flex flex-col items-center gap-1 rounded-xl bg-white/[0.03] py-1.5"
              >
                <span className="font-mono-chip text-[10px] text-white/45">{h.time}</span>
                <WeatherIcon code={h.weather_code} className="h-3.5 w-3.5 text-white/80" />
                <span className="font-display text-xs font-semibold tabular-nums text-white">
                  {Math.round(h.temp_c)}°
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Hardware Telemetry (CPU / GPU / RAM) */}
      <div className="optical-surface flex min-h-0 flex-1 flex-col justify-between rounded-[20px] p-4">
        <div className="mb-2 flex items-center justify-between">
          <span className="font-mono-chip text-[10px] uppercase tracking-[0.14em] text-white/45">
            Rendimiento del sistema
          </span>
          {stats.gpu_name && (
            <span className="font-mono-chip truncate text-[10px] text-white/40">
              {stats.gpu_name}
            </span>
          )}
        </div>

        <div className="space-y-3">
          {/* CPU */}
          <MetricBar
            icon={<Cpu className="h-3.5 w-3.5 text-white/75" />}
            label="CPU"
            valueText={`${stats.cpu_percent}%`}
            percent={stats.cpu_percent}
          />

          {/* GPU */}
          <MetricBar
            icon={<Gauge className="h-3.5 w-3.5 text-white/75" />}
            label="GPU"
            sublabel={
              stats.vram_used_gb !== null && stats.vram_total_gb !== null
                ? `${stats.vram_used_gb.toFixed(1)} / ${stats.vram_total_gb.toFixed(1)} GB VRAM`
                : undefined
            }
            valueText={stats.gpu_percent !== null ? `${stats.gpu_percent}%` : 'N/D'}
            percent={stats.gpu_percent ?? 0}
            tempC={stats.gpu_temp_c}
          />

          {/* RAM */}
          <MetricBar
            icon={<MemoryStick className="h-3.5 w-3.5 text-white/75" />}
            label="RAM"
            sublabel={
              stats.ram_total_gb > 0
                ? `${stats.ram_used_gb.toFixed(1)} / ${stats.ram_total_gb.toFixed(1)} GB`
                : undefined
            }
            valueText={`${stats.ram_percent}%`}
            percent={stats.ram_percent}
          />
        </div>
      </div>
    </div>
  )
}

function MetricBar({
  icon,
  label,
  sublabel,
  valueText,
  percent,
  tempC,
}: {
  icon: React.ReactNode
  label: string
  sublabel?: string
  valueText: string
  percent: number
  tempC?: number | null
}) {
  const barColor = usageColor(percent)
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          {icon}
          <span className="font-display text-xs font-semibold text-white">{label}</span>
          {sublabel && (
            <span className="font-mono-chip truncate text-[10px] text-white/40">{sublabel}</span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {typeof tempC === 'number' && (
            <span
              className="flex items-center gap-0.5 rounded-md border border-white/10 bg-white/[0.05] px-1.5 py-0.5 font-mono-chip text-[10px] tabular-nums"
              style={{ color: tempColor(tempC) }}
            >
              <Thermometer className="h-2.5 w-2.5" />
              {tempC}°C
            </span>
          )}
          <span
            className="font-mono-chip w-9 text-right text-xs font-semibold tabular-nums"
            style={{ color: barColor }}
          >
            {valueText}
          </span>
        </div>
      </div>

      <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.08]">
        <motion.div
          animate={{ width: `${Math.min(100, Math.max(0, percent))}%` }}
          transition={{ type: 'spring', stiffness: 220, damping: 24 }}
          className="h-full rounded-full"
          style={{ backgroundColor: barColor }}
        />
      </div>
    </div>
  )
}
