use horizon_core::accent::WindowsAccent;
use horizon_core::audio::{AudioState, PowerStatus};
use horizon_core::launcher::{LauncherApp, PinnedApp};
use horizon_core::media::MediaState;
use horizon_core::storage::HorizonConfig;
use horizon_core::system_stats::{SystemStats, WeatherData};
use horizon_core::windows_mgr::WindowItem;

#[derive(Debug, Clone, Default)]
pub struct AppSnapshot {
    pub config: HorizonConfig,
    pub accent: WindowsAccent,
    pub windows: Vec<WindowItem>,
    pub pinned: Vec<PinnedApp>,
    pub installed_apps: Vec<LauncherApp>,
    pub audio: AudioState,
    pub power: PowerStatus,
    pub media: MediaState,
    pub stats: SystemStats,
    pub weather: Option<WeatherData>,
    pub zenith_fullscreen_hidden: bool,
    pub harbor_fullscreen_hidden: bool,
}
