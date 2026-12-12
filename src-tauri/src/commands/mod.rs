//! Native commands that never import Tauri (AD-1, AD-12).

pub mod audit;
pub mod corporate;
pub mod devices;
pub mod diagnostics;
pub mod pair_adb;
pub mod quit;
pub mod session;
pub mod settings;

pub use audit::{
    audit_status, chain_view, export_report, integrity_of, AuditOutcome, AuditSummary, ChainView,
    ExportInput, ExportOutcome, Integrity, ReportFormat, SessionRow,
};
pub use devices::{
    device_presence, forget_device, list_devices, set_nickname, DeviceRow, ForgetOutcome,
    ListOutcome, NicknameOutcome, PresenceOutcome, PresenceRow,
};
pub use diagnostics::{run_doctor, DoctorCheck, DoctorOutcome};
pub use pair_adb::{pair_adb, PairAdbOutcome};
pub use quit::{end_all_sessions, QuitLatch, QuitOutcome};
pub use session::{cancel_pending, connect_with_code, ConnectOutcome, PendingConnect};
pub use settings::{apply_settings, build_config, settings_view, SettingsInput, SettingsView};
