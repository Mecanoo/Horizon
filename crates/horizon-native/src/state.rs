use horizon_core::accent::WindowsAccent;
use horizon_core::audio::{AudioState, PowerStatus};
use horizon_core::launcher::{LauncherApp, PinnedApp};
use horizon_core::media::MediaState;
use horizon_core::storage::HorizonConfig;
use horizon_core::system_stats::{SystemStats, WeatherData};
use horizon_core::windows_mgr::{HideMode, WindowItem};
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct AppSnapshot {
    pub config: HorizonConfig,
    pub accent: WindowsAccent,
    pub windows: Arc<Vec<WindowItem>>,
    pub pinned: Arc<Vec<PinnedApp>>,
    pub installed_apps: Arc<Vec<LauncherApp>>,
    pub audio: Arc<AudioState>,
    pub power: PowerStatus,
    pub media: Arc<MediaState>,
    pub stats: SystemStats,
    pub weather: Option<Arc<WeatherData>>,
    pub zenith_hide_mode: HideMode,
    pub harbor_hide_mode: HideMode,
    pub harbor_overlapped: bool,
}
