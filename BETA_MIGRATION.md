# Horizon Native Beta (`100% Rust`, sin WebView2)

Rama **`beta`**: migración de Horizon (**Zenith + Harbor**) a un **único binario nativo `horizon.exe`** basado en:

- **Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition** (`DXGI_ALPHA_MODE_PREMULTIPLIED`, flip-model swap chain, sin GDI bitmap redirection ni Chromium/WebView2).
- **Taffy** (Flexbox nativo en Rust).
- **Motor propio de físicas *spring*** (`suave`, `gelatina`, `extremo`, `snappy`) con sub-pasos fijos.
- **Iconos nativos BGRA directos a VRAM** (`IShellItemImageFactory` / `HICON` → `ID2D1Bitmap1`, **cero PNG / cero base64**).
- **Per-Monitor DPI v2** y *click-through* dinámico (`WS_EX_TRANSPARENT`).

## Workspace

| Crate | Responsabilidad |
| --- | --- |
| `crates/horizon-core` | Backend puro Windows 11 sin Tauri: `accent`, `audio` (WASAPI + `IPolicyConfig`), `taskbar`, `icons` (`BgraBitmap`), `windows_mgr`, `launcher` (fuzzy + frecency + calculadora segura), `media` (SMTC), `system_stats` (CPU/RAM + Open-Meteo), `secrets` (DPAPI), `hotkey`, `watchdog`, `storage`. |
| `crates/horizon-ui` | Motor gráfico y de ventanas: `color`, `spring`, `geom`, `layout` (Taffy), `d2d`, `window`, `tray`. |
| `crates/horizon-native` | Binario único **`horizon.exe`** combinando Zenith (pill superior) y Harbor (dock magnético + Launcher + Audio Mixer). |

> Los proyectos Tauri legacy (`harbor/` y `zenith/`) permanecen intactos en esta rama como referencia durante la migración.

## Ya migrado (Nativo, 0 WebView)

- [x] **Zenith Dynamic Island superior**: reloj en vivo, barras de CPU/RAM, batería, clima Open-Meteo, estado y controles de música **SMTC** (Prev / Play-Pause / Next) y auto-ocultado en pantalla completa con *peek*.
- [x] **Harbor Dock flotante magnético**: iconos nativos en GPU (`BgraBitmap`), indicador de ventana enfocada, tooltips, ocultado seguro de barra nativa de Windows con restauración garantizada (exit / panic / crash-loop watchdog) y bandeja del sistema (`Shell_NotifyIconW`).
- [x] **Power Launcher nativo**: apertura por `Win` / `Alt+Espacio` / `F23`, búsqueda *fuzzy* insensible a tildes + *frecency*, calculadora matemática segura (`eval_math_expr`), URLs directas, comandos del sistema y `Ctrl+Shift+Enter` para Administrador.
- [x] **Mezclador de audio WASAPI nativo**: volumen maestro, silencio, sesiones por aplicación y selector de dispositivo de salida (`IPolicyConfig`).
- [x] **Cifrado DPAPI** de credenciales de Discord RPC (`secrets.rs`).

## Pendiente para siguientes iteraciones de `beta`

- [ ] Historial de notificaciones de Windows (`wpndatabase.db`) + banners nativos en Zenith.
- [ ] Carátula de álbum decodificada a `BgraBitmap` (via WIC) + letras sincronizadas LRCLIB en Zenith.
- [ ] Cliente UI nativo para Discord Voice RPC (usando `secrets.rs`).
- [ ] Panel nativo de Ajustes (opacidad, preset spring, ciudad clima, hotkey, barra nativa).
- [ ] Chat nativo de Antigravity (`agy`) con renderizado Markdown en DirectWrite.
- [ ] Shelf drag-and-drop y Phone Link nativos.

## Descargar o compilar `horizon.exe`

- **GitHub Actions (automático en cada push a `beta`):** pestaña *Actions → Horizon Native (Beta) CI → Artifacts → `horizon-native-win64`*.
- **Local en Windows 11:**
  ```powershell
  cargo build --release -p horizon-native
  # Salida: target\release\horizon.exe
  ```
