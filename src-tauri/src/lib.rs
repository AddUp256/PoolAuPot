use serde::Serialize;
use tauri::{Emitter, Manager};

pub mod local_api;
mod oauth;
mod obs;
mod secrets;
pub mod storage;
pub mod sync;

#[derive(Debug, Serialize)]
struct AppHealth {
    app: &'static str,
    version: &'static str,
    local_first: bool,
}

#[tauri::command]
fn app_health() -> AppHealth {
    AppHealth {
        app: "PoolAuPot",
        version: env!("CARGO_PKG_VERSION"),
        local_first: true,
    }
}

#[tauri::command]
fn database_health(app: tauri::AppHandle) -> Result<storage::DatabaseHealth, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::database_health(&path).map_err(|error| error.to_string())
}

#[tauri::command]
fn seed_sample_project(app: tauri::AppHandle) -> Result<storage::SeedSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::seed_sample_project(&path).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_projects(app: tauri::AppHandle) -> Result<Vec<storage::ProjectSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_projects(&path).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_project_sync_mode(app: tauri::AppHandle, project_id: String) -> Result<String, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_project_sync_mode(&path, &project_id).map_err(|error| error.to_string())
}

/// `sync_mode` controls whether `SyncPanel` (frontend) runs push/pull on a
/// timer and how often — see `storage::update_project_sync_mode` for what
/// each mode actually means, including the honest caveat that `"realtime"`
/// here means frequent polling, not server-pushed notifications.
#[tauri::command]
fn update_project_sync_mode(
    app: tauri::AppHandle,
    project_id: String,
    sync_mode: String,
) -> Result<storage::UpdateSyncModeSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_project_sync_mode(&path, &project_id, &sync_mode)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_participants(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::ParticipantSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_project_participants(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_queue_entries(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::QueueEntrySummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_project_queue_entries(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_matches(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::MatchSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_project_matches(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_seasons(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::SeasonSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_project_seasons(&path, &project_id).map_err(|error| error.to_string())
}

/// Creates a new season carrying over only the source season's own
/// reusable configuration (registration rules, chat commands) — never its
/// matches or queue history. See `storage::duplicate_season` for why that
/// split is safe: everything else reusable across seasons (leaderboard
/// settings, normalization rules, automation rules) already lives at the
/// project level, shared by every season already.
#[tauri::command]
fn duplicate_season(
    app: tauri::AppHandle,
    project_id: String,
    source_season_id: String,
    new_season_name: String,
) -> Result<storage::DuplicateSeasonSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::duplicate_season(&path, &project_id, &source_season_id, &new_season_name)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn create_match(
    app: tauri::AppHandle,
    project_id: String,
    participant_a_id: String,
    participant_b_id: String,
) -> Result<storage::MatchSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::create_match(&path, &project_id, &participant_a_id, &participant_b_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn record_match_result(
    app: tauri::AppHandle,
    project_id: String,
    match_id: String,
    result_type: Option<String>,
    winner_id: Option<String>,
    forfeit_participant_id: Option<String>,
) -> Result<storage::RecordMatchResultSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::record_match_result(
        &path,
        &project_id,
        &match_id,
        result_type,
        winner_id,
        forfeit_participant_id,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn undo_match_result(
    app: tauri::AppHandle,
    project_id: String,
    match_id: String,
) -> Result<storage::RecordMatchResultSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::undo_match_result(&path, &project_id, &match_id).map_err(|error| error.to_string())
}

/// UX-R13: swaps a no-show out of a pending match for a substitute without
/// touching the other participant or re-running the draw. See
/// `storage::replace_match_participant` for the validation and audit trail.
#[tauri::command]
fn replace_match_participant(
    app: tauri::AppHandle,
    project_id: String,
    match_id: String,
    absent_participant_id: String,
    replacement_participant_id: String,
) -> Result<storage::ReplaceMatchParticipantSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::replace_match_participant(
        &path,
        &project_id,
        &match_id,
        &absent_participant_id,
        &replacement_participant_id,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn record_official_draw(
    app: tauri::AppHandle,
    project_id: String,
    audit: serde_json::Value,
) -> Result<storage::RecordOfficialDrawSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::record_official_draw(&path, &project_id, audit).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_official_draw_audits(
    app: tauri::AppHandle,
    project_id: String,
    limit: Option<u32>,
) -> Result<Vec<storage::OfficialDrawAuditSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_official_draw_audits(&path, &project_id, limit.unwrap_or(8))
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_project_normalization_settings(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::GameNameNormalizationSettings, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_project_normalization_settings(&path, &project_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn update_project_normalization_settings(
    app: tauri::AppHandle,
    project_id: String,
    settings: storage::GameNameNormalizationSettings,
) -> Result<storage::UpdateNormalizationSettingsSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_project_normalization_settings(&path, &project_id, settings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_project_leaderboard_settings(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::LeaderboardSettings, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_project_leaderboard_settings(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn update_project_leaderboard_settings(
    app: tauri::AppHandle,
    project_id: String,
    settings: storage::LeaderboardSettings,
) -> Result<storage::UpdateLeaderboardSettingsSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_project_leaderboard_settings(&path, &project_id, settings)
        .map_err(|error| error.to_string())
}

/// Reads the project's `ProjectFeatureManifest` (see `docs/ux-corrective-roadmap.md`
/// §3), the persisted record of which optional capabilities are enabled --
/// what drives conditional navigation once UX-R4 wires it in.
#[tauri::command]
fn get_project_feature_manifest(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::ProjectFeatureManifest, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_project_feature_manifest(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn update_project_feature_manifest(
    app: tauri::AppHandle,
    project_id: String,
    manifest: storage::ProjectFeatureManifest,
) -> Result<storage::UpdateFeatureManifestSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_project_feature_manifest(&path, &project_id, manifest)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_project_automation_rules(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::ProjectAutomationRulesSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_project_automation_rules(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn update_project_automation_rules(
    app: tauri::AppHandle,
    project_id: String,
    rules: Vec<storage::AutomationRuleConfig>,
) -> Result<storage::UpdateAutomationRulesSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_project_automation_rules(&path, &project_id, rules)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn create_manual_participant(
    app: tauri::AppHandle,
    project_id: String,
    display_name: String,
) -> Result<storage::CreateParticipantSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::create_manual_participant(&path, &project_id, &display_name)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn preview_participant_csv(
    app: tauri::AppHandle,
    project_id: String,
    csv_text: String,
) -> Result<storage::CsvParticipantPreviewSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::preview_participant_csv(&path, &project_id, &csv_text)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn import_participant_csv(
    app: tauri::AppHandle,
    project_id: String,
    csv_text: String,
) -> Result<storage::ImportParticipantCsvSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::import_participant_csv(&path, &project_id, &csv_text)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn rollback_participant_csv_import(
    app: tauri::AppHandle,
    project_id: String,
    import_batch_id: String,
) -> Result<storage::RollbackParticipantCsvImportSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::rollback_participant_csv_import(&path, &project_id, &import_batch_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn request_identity_link(
    app: tauri::AppHandle,
    project_id: String,
    platform: String,
    stable_platform_id: String,
    display_name: String,
) -> Result<storage::RequestIdentityLinkSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::request_identity_link(
        &path,
        &project_id,
        &platform,
        &stable_platform_id,
        &display_name,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_identity_link_requests(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::IdentityLinkRequestSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_identity_link_requests(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn resolve_identity_link_request(
    app: tauri::AppHandle,
    project_id: String,
    request_id: String,
    decision: String,
) -> Result<storage::ResolveIdentityLinkRequestSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::resolve_identity_link_request(&path, &project_id, &request_id, &decision)
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn apply_chat_command(
    app: tauri::AppHandle,
    project_id: String,
    platform: String,
    stable_platform_id: String,
    display_name: String,
    command_kind: String,
    game_name: Option<String>,
    raw_text: String,
    message_id: String,
    received_at: String,
) -> Result<storage::ApplyChatCommandSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::apply_chat_command(
        &path,
        &project_id,
        &platform,
        &stable_platform_id,
        &display_name,
        &command_kind,
        game_name,
        &raw_text,
        &message_id,
        &received_at,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn update_participant_status(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
    status: String,
) -> Result<storage::UpdateParticipantStatusSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_participant_status(&path, &project_id, &participant_id, &status)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn ban_participant(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
    scope: String,
    season_id: Option<String>,
    reason: Option<String>,
) -> Result<storage::BanParticipantSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::ban_participant(
        &path,
        &project_id,
        &participant_id,
        &scope,
        season_id.as_deref(),
        reason.as_deref(),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn lift_participant_ban(
    app: tauri::AppHandle,
    project_id: String,
    ban_event_id: String,
) -> Result<storage::LiftParticipantBanSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::lift_participant_ban(&path, &project_id, &ban_event_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_participant_bans(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
) -> Result<Vec<storage::BanEventSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_participant_bans(&path, &project_id, &participant_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_active_project_ban_events(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::BanEventSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_active_project_ban_events(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn join_participant_to_queue(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
) -> Result<storage::JoinParticipantQueueSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::join_participant_to_queue(&path, &project_id, &participant_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn suspend_participant(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
    penalty_points: i64,
) -> Result<storage::SuspendParticipantSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::suspend_participant(&path, &project_id, &participant_id, penalty_points)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn lift_all_active_suspensions(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::ParticipantSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::lift_all_active_suspensions(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn create_duel_rule(
    app: tauri::AppHandle,
    project_id: String,
    name: String,
    description: Option<String>,
) -> Result<storage::DuelRuleSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::create_duel_rule(&path, &project_id, &name, description.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_duel_rules(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::DuelRuleSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_project_duel_rules(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn delete_duel_rule(
    app: tauri::AppHandle,
    project_id: String,
    rule_id: String,
) -> Result<(), String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::delete_duel_rule(&path, &project_id, &rule_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_installation_acquisition_mode(app: tauri::AppHandle) -> Result<String, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_installation_acquisition_mode(&path).map_err(|error| error.to_string())
}

#[tauri::command]
fn set_installation_acquisition_mode(
    app: tauri::AppHandle,
    mode: String,
) -> Result<String, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::set_installation_acquisition_mode(&path, &mode).map_err(|error| error.to_string())
}

#[tauri::command]
fn rename_participant(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
    display_name: String,
) -> Result<storage::RenameParticipantSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::rename_participant(&path, &project_id, &participant_id, &display_name)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn delete_or_archive_participant(
    app: tauri::AppHandle,
    project_id: String,
    participant_id: String,
) -> Result<storage::DeleteParticipantSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::delete_or_archive_participant(&path, &project_id, &participant_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn export_project_to_app_data(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::ExportSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::export_project_to_directory(&path, &export_dir, &project_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn export_official_draw_audit_to_app_data(
    app: tauri::AppHandle,
    project_id: String,
    snapshot_id: String,
) -> Result<storage::ExportOfficialDrawAuditSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::export_official_draw_audit_to_directory(&path, &export_dir, &project_id, &snapshot_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_exports(app: tauri::AppHandle) -> Result<Vec<storage::LocalExportSummary>, String> {
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::list_project_exports(&export_dir).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_official_draw_audit_exports(
    app: tauri::AppHandle,
) -> Result<Vec<storage::LocalExportSummary>, String> {
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::list_official_draw_audit_exports(&export_dir).map_err(|error| error.to_string())
}

#[tauri::command]
fn read_official_draw_audit_export_from_app_data(
    app: tauri::AppHandle,
    file_name: String,
) -> Result<storage::ReadOfficialDrawAuditExportSummary, String> {
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::read_official_draw_audit_export_from_directory(&export_dir, &file_name)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn import_project_export_from_app_data(
    app: tauri::AppHandle,
    file_name: String,
) -> Result<storage::ImportSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::import_project_export_from_directory(&path, &export_dir, &file_name)
        .map_err(|error| error.to_string())
}

/// Exports reusable structure/config only (Stage D) — never participants,
/// matches, or other history. See `storage::export_project_template_to_directory`.
#[tauri::command]
fn export_project_template_to_app_data(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::ExportTemplateSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::export_project_template_to_directory(&path, &export_dir, &project_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_project_templates(
    app: tauri::AppHandle,
) -> Result<Vec<storage::LocalExportSummary>, String> {
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::list_project_templates(&export_dir).map_err(|error| error.to_string())
}

/// Creates a brand-new, empty project (name + one active season) — the
/// primitive the creation wizard (`docs/ux-corrective-roadmap.md` UX-R3)
/// needs. See `storage::create_project`.
#[tauri::command]
fn create_project(
    app: tauri::AppHandle,
    project_name: String,
    season_name: String,
) -> Result<storage::CreateProjectSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::create_project(&path, &project_name, &season_name).map_err(|error| error.to_string())
}

/// Creates a brand new project from a template file. See
/// `storage::import_project_template_from_directory` — always mints a
/// fresh project, unlike importing a full export, which refuses to
/// overwrite an already-present project id.
#[tauri::command]
fn import_project_template_from_app_data(
    app: tauri::AppHandle,
    file_name: String,
    new_project_name: String,
) -> Result<storage::ImportTemplateSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("exports");
    storage::import_project_template_from_directory(
        &path,
        &export_dir,
        &file_name,
        &new_project_name,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_project_asset_links(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::ProjectAssetLinksSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::get_project_asset_links(&path, &project_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn update_project_asset_links(
    app: tauri::AppHandle,
    project_id: String,
    links: Vec<storage::AssetLinkConfig>,
) -> Result<storage::UpdateAssetLinksSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::update_project_asset_links(&path, &project_id, links)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn scan_local_asset_folder(root: String) -> Result<Vec<storage::ScannedAssetMatch>, String> {
    storage::scan_local_asset_folder(std::path::Path::new(&root)).map_err(|error| error.to_string())
}

/// Grants the webview's asset protocol (`convertFileSrc`) read access to a
/// folder the organizer picked, so a slot's image can actually be rendered.
/// This grant is in-memory only and does not persist across app restarts —
/// callers must re-request it for every folder backing a saved asset link
/// each time the app starts, not just when a folder is first chosen.
#[tauri::command]
fn allow_asset_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    app.asset_protocol_scope()
        .allow_directory(&path, false)
        .map_err(|error| error.to_string())
}

/// Which secret, per namespace, indicates that integration is configured
/// at all — the same key each credentials panel already checks to show
/// its own "Configuré" badge (see `IntegrationCredentialGroup` /
/// `SYNC_PROJECT_ID` handling in `src/App.tsx`). `streamerbot` and
/// `mixitup` are allowed secret namespaces (`secrets.rs`) but have no
/// credentials UI yet, so there is no known key to check for them —
/// they are deliberately left out of diagnostics rather than guessed at.
const DIAGNOSTICS_INTEGRATION_PRESENCE_KEYS: &[(&str, &str)] = &[
    ("twitch", "clientId"),
    ("youtube", "clientId"),
    ("obs", "host"),
    ("sync", "baseUrl"),
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticsIntegrationState {
    namespace: String,
    configured: bool,
}

/// A support-shareable snapshot of app/database state. Redacts exactly
/// what `docs/security.md` → "Logs and Diagnostics" requires by
/// construction, not by scrubbing afterward: it is built only from a
/// version string, a platform/arch pair, non-sensitive database counts
/// (deliberately excluding `DatabaseHealth.path`, a private filesystem
/// path), and a configured/not-configured boolean per integration — no
/// secret value, token, or path is ever read into this struct in the
/// first place.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticsBundle {
    generated_at: String,
    app_version: &'static str,
    platform: &'static str,
    arch: &'static str,
    schema_version: i64,
    latest_schema_version: i64,
    project_count: i64,
    season_count: i64,
    participant_count: i64,
    event_count: i64,
    integrations: Vec<DiagnosticsIntegrationState>,
}

fn build_diagnostics_bundle(app: &tauri::AppHandle) -> Result<DiagnosticsBundle, String> {
    let path = storage::app_database_path(app).map_err(|error| error.to_string())?;
    let health = storage::database_health(&path).map_err(|error| error.to_string())?;
    let generated_at = storage::current_timestamp_utc(&path).map_err(|error| error.to_string())?;

    let integrations = DIAGNOSTICS_INTEGRATION_PRESENCE_KEYS
        .iter()
        .map(|(namespace, presence_key)| {
            Ok(DiagnosticsIntegrationState {
                namespace: namespace.to_string(),
                configured: secrets::read_secret(namespace, presence_key)?.is_some(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(DiagnosticsBundle {
        generated_at,
        app_version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        schema_version: health.schema_version,
        latest_schema_version: health.latest_schema_version,
        project_count: health.project_count,
        season_count: health.season_count,
        participant_count: health.participant_count,
        event_count: health.event_count,
        integrations,
    })
}

/// Returns the diagnostics bundle without writing it to disk, for showing
/// it on screen before the organizer decides whether to export it.
#[tauri::command]
fn get_diagnostics_bundle(app: tauri::AppHandle) -> Result<DiagnosticsBundle, String> {
    build_diagnostics_bundle(&app)
}

#[tauri::command]
fn export_diagnostics_bundle_to_app_data(
    app: tauri::AppHandle,
) -> Result<storage::LocalExportSummary, String> {
    let bundle = build_diagnostics_bundle(&app)?;
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("diagnostics");
    storage::write_diagnostics_bundle_to_directory(&export_dir, &bundle.generated_at, &bundle)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_diagnostics_bundles(
    app: tauri::AppHandle,
) -> Result<Vec<storage::LocalExportSummary>, String> {
    let export_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("diagnostics");
    storage::list_diagnostics_bundles(&export_dir).map_err(|error| error.to_string())
}

/// Builds an OAuth 2.0 Authorization Code + PKCE authorization-request URL
/// for an arbitrary provider. Provider-specific detail (which endpoint,
/// which scopes, which redirect URI) is intentionally not hardcoded here —
/// this command is a generic primitive for whichever live adapter
/// (Twitch, YouTube, ...) is wired up to call it.
#[tauri::command]
fn build_oauth_authorization_request(
    authorize_endpoint: String,
    client_id: String,
    redirect_uri: String,
    scopes: Vec<String>,
) -> Result<oauth::AuthorizationRequest, String> {
    let scope_refs: Vec<&str> = scopes.iter().map(String::as_str).collect();
    oauth::build_authorization_request(&authorize_endpoint, &client_id, &redirect_uri, &scope_refs)
}

#[tauri::command]
async fn check_obs_connection() -> Result<obs::ObsConnectionSummary, String> {
    let host = secrets::read_secret("obs", "host")?.unwrap_or_else(|| "127.0.0.1".to_string());
    let port_value = secrets::read_secret("obs", "port")?.unwrap_or_else(|| "4455".to_string());
    let port: u16 = port_value
        .trim()
        .parse()
        .map_err(|_| format!("invalid OBS WebSocket port '{port_value}'"))?;
    let password = secrets::read_secret("obs", "password")?;

    obs::check_connection(&host, port, password.as_deref()).await
}

/// UX-R12: lists the operator's real OBS scenes and sources so the
/// automation panel's selectors reflect the actual stream layout instead of
/// hand-typed names. Reuses the same `obs`-namespaced secrets as
/// `check_obs_connection` (host/port/password), since both talk to the same
/// local obs-websocket v5 server.
#[tauri::command]
async fn fetch_obs_scene_catalog() -> Result<Vec<obs::ObsSceneCatalogEntry>, String> {
    let host = secrets::read_secret("obs", "host")?.unwrap_or_else(|| "127.0.0.1".to_string());
    let port_value = secrets::read_secret("obs", "port")?.unwrap_or_else(|| "4455".to_string());
    let port: u16 = port_value
        .trim()
        .parse()
        .map_err(|_| format!("invalid OBS WebSocket port '{port_value}'"))?;
    let password = secrets::read_secret("obs", "password")?;

    obs::fetch_scene_catalog(&host, port, password.as_deref()).await
}

/// Redeems a single-use invitation code against a self-hosted sync server
/// (see sync-server/) and stores the resulting project-scoped access token
/// locally via the OS credential store, alongside the server URL.
#[tauri::command]
async fn join_sync_server(
    project_id: String,
    base_url: String,
    invite_code: String,
    label: String,
) -> Result<(), String> {
    let access_token = sync::join(&base_url, &project_id, &invite_code, &label).await?;
    secrets::store_secret("sync", "baseUrl", &base_url)?;
    secrets::store_secret("sync", "accessToken", &access_token)?;
    Ok(())
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PushLocalEventsSummary {
    pushed_count: usize,
    accepted_count: usize,
}

/// Pushes every not-yet-synced local domain event to the configured sync
/// server. See `pull_remote_events` below for the other direction.
#[tauri::command]
async fn push_local_events(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<PushLocalEventsSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let base_url = secrets::read_secret("sync", "baseUrl")?
        .ok_or_else(|| "sync server is not configured".to_string())?;
    let access_token = secrets::read_secret("sync", "accessToken")?
        .ok_or_else(|| "sync server is not configured".to_string())?;

    let events =
        storage::unsynced_domain_events(&path, &project_id).map_err(|error| error.to_string())?;
    let accepted_count = sync::push_events(&base_url, &project_id, &access_token, &events).await?;

    let event_ids: Vec<String> = events.iter().map(|event| event.id.clone()).collect();
    storage::mark_domain_events_synced(&path, &project_id, &event_ids)
        .map_err(|error| error.to_string())?;

    Ok(PushLocalEventsSummary {
        pushed_count: events.len(),
        accepted_count,
    })
}

/// Pulls every event newer than this installation's saved cursor from the
/// configured sync server and applies it locally (see
/// storage::apply_remote_events — only participant.registered has a
/// read-model projector today; every other event type is still recorded in
/// domain_events for audit completeness, just not reflected in the UI yet).
#[tauri::command]
async fn pull_remote_events(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<storage::ApplyRemoteEventsSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    let base_url = secrets::read_secret("sync", "baseUrl")?
        .ok_or_else(|| "sync server is not configured".to_string())?;
    let access_token = secrets::read_secret("sync", "accessToken")?
        .ok_or_else(|| "sync server is not configured".to_string())?;

    let cursor = storage::get_sync_cursor(&path, &project_id).map_err(|error| error.to_string())?;
    let events =
        sync::pull_events(&base_url, &project_id, &access_token, cursor.as_deref()).await?;

    storage::apply_remote_events(&path, &project_id, &events).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_pending_sync_conflicts(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<storage::SyncConflictSummary>, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::list_pending_sync_conflicts(&path, &project_id).map_err(|error| error.to_string())
}

/// Resolves a conflict `pull_remote_events` queued instead of overwriting
/// an unsynced local change. `resolution` is `"keepLocal"` (do nothing —
/// the remote change was never applied) or `"keepRemote"` (apply it now).
/// See `storage::resolve_sync_conflict`.
#[tauri::command]
fn resolve_sync_conflict(
    app: tauri::AppHandle,
    project_id: String,
    conflict_id: String,
    resolution: String,
) -> Result<storage::ResolveSyncConflictSummary, String> {
    let path = storage::app_database_path(&app).map_err(|error| error.to_string())?;
    storage::resolve_sync_conflict(&path, &project_id, &conflict_id, &resolution)
        .map_err(|error| error.to_string())
}

/// Signals to the sync server that this installation is currently active.
/// Deliberately independent of `sync_mode` / push / pull — an organizer on
/// "manual" sync should still be able to show up as present while the app
/// is open, so this is its own command rather than piggybacking on
/// `push_local_events` / `pull_remote_events`.
#[tauri::command]
async fn send_sync_presence_heartbeat(project_id: String) -> Result<(), String> {
    let base_url = secrets::read_secret("sync", "baseUrl")?
        .ok_or_else(|| "sync server is not configured".to_string())?;
    let access_token = secrets::read_secret("sync", "accessToken")?
        .ok_or_else(|| "sync server is not configured".to_string())?;

    sync::send_presence_heartbeat(&base_url, &project_id, &access_token).await
}

/// Lists which installations joined to this project have sent a presence
/// heartbeat, and when. See `send_sync_presence_heartbeat`.
#[tauri::command]
async fn list_sync_presence(project_id: String) -> Result<Vec<sync::PresenceEntry>, String> {
    let base_url = secrets::read_secret("sync", "baseUrl")?
        .ok_or_else(|| "sync server is not configured".to_string())?;
    let access_token = secrets::read_secret("sync", "accessToken")?
        .ok_or_else(|| "sync server is not configured".to_string())?;

    sync::list_presence(&base_url, &project_id, &access_token).await
}

/// Waits for a single push-notification from the sync server's SSE
/// stream (see `sync::wait_for_next_event_notification`), then returns.
/// The frontend calls this in a loop while in "realtime" sync mode, so
/// that a remote change from another installation is reflected as soon
/// as the server sees it, instead of waiting for the next tick of the
/// existing polling-interval fallback (see `SyncPanel` in `src/App.tsx`).
#[tauri::command]
async fn wait_for_sync_notification(project_id: String) -> Result<(), String> {
    let base_url = secrets::read_secret("sync", "baseUrl")?
        .ok_or_else(|| "sync server is not configured".to_string())?;
    let access_token = secrets::read_secret("sync", "accessToken")?
        .ok_or_else(|| "sync server is not configured".to_string())?;

    sync::wait_for_next_event_notification(&base_url, &project_id, &access_token).await
}

/// Publishes a project's public view snapshot (Stage D — see
/// `docs/roadmap.md`) to the configured sync server, overwriting whatever
/// was published before. `snapshot` is passed through as opaque JSON —
/// this command does not itself decide what's safe to include; the
/// frontend builds it from data it already computed (the leaderboard,
/// see `computeLeaderboard` in `src/domain/leaderboard.ts`), which is
/// where the allow-list decision belongs, since only the frontend knows
/// what a `LeaderboardRow` actually contains. Requires a sync server to
/// already be configured (same `join_sync_server` prerequisite as push
/// and pull) — the public snapshot rides on the same project-scoped
/// access token, it just lands on a different, publicly-readable
/// endpoint server-side.
#[tauri::command]
async fn publish_public_snapshot(
    project_id: String,
    snapshot: serde_json::Value,
) -> Result<String, String> {
    let base_url = secrets::read_secret("sync", "baseUrl")?
        .ok_or_else(|| "sync server is not configured".to_string())?;
    let access_token = secrets::read_secret("sync", "accessToken")?
        .ok_or_else(|| "sync server is not configured".to_string())?;

    sync::publish_public_snapshot(&base_url, &project_id, &access_token, &snapshot).await?;

    Ok(sync::public_snapshot_view_url(&base_url, &project_id))
}

#[tauri::command]
fn store_integration_secret(namespace: String, key: String, value: String) -> Result<(), String> {
    secrets::store_secret(&namespace, &key, &value)
}

#[tauri::command]
fn read_integration_secret(namespace: String, key: String) -> Result<Option<String>, String> {
    secrets::read_secret(&namespace, &key)
}

#[tauri::command]
fn delete_integration_secret(namespace: String, key: String) -> Result<(), String> {
    secrets::delete_secret(&namespace, &key)
}

/// UX-R13 PANIC control. Toggles the same `Arc<AtomicBool>` the local HTTP
/// API's `ensure_not_paused` reads on every mutating request -- flipping it
/// here takes effect on the already-running server immediately, no restart
/// needed. Purely in-memory (no database write), so there's nothing to lose
/// or roll back: "Reprendre" just flips it back.
#[tauri::command]
fn activate_panic_mode(panic_flag: tauri::State<std::sync::Arc<std::sync::atomic::AtomicBool>>) {
    panic_flag.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn deactivate_panic_mode(panic_flag: tauri::State<std::sync::Arc<std::sync::atomic::AtomicBool>>) {
    panic_flag.store(false, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn get_panic_mode(panic_flag: tauri::State<std::sync::Arc<std::sync::atomic::AtomicBool>>) -> bool {
    panic_flag.load(std::sync::atomic::Ordering::SeqCst)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri_plugin_deep_link::DeepLinkExt;

            #[cfg(desktop)]
            app.deep_link().register_all()?;

            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                let urls: Vec<String> = event.urls().iter().map(ToString::to_string).collect();
                let _ = handle.emit("oauth://deep-link", urls);
            });

            // UX-R13 PANIC control: a single flag shared between the local
            // API server task (checked on every mutating request, see
            // local_api::ensure_not_paused) and the activate/deactivate
            // Tauri commands below (managed as app state so the commands
            // can reach the same flag the already-running server reads).
            let panic_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            app.manage(panic_flag.clone());

            // UX-R11: the local HTTP API for Streamer.bot/Mix It Up and
            // other automation tools -- see local_api.rs for scope and
            // the 127.0.0.1-only trust boundary. local_api.rs itself has
            // no tauri dependency (so tests/local_api_integration.rs can
            // exercise it as a plain HTTP service); the event-emitting
            // glue lives here instead.
            if let Ok(database_path) = storage::app_database_path(app.handle()) {
                let event_handle = app.handle().clone();
                let local_api_state = local_api::LocalApiState {
                    database_path,
                    on_command: Some(std::sync::Arc::new(move |endpoint: &str, payload| {
                        let _ = event_handle.emit(
                            "local-api://command",
                            serde_json::json!({ "endpoint": endpoint, "payload": payload }),
                        );
                    })),
                    paused: panic_flag,
                };

                tauri::async_runtime::spawn(async move {
                    let addr =
                        std::net::SocketAddr::from(([127, 0, 0, 1], local_api::LOCAL_API_PORT));
                    match tokio::net::TcpListener::bind(addr).await {
                        Ok(listener) => {
                            let _ = local_api::serve(listener, local_api_state).await;
                        }
                        Err(error) => {
                            eprintln!("local API: failed to bind {addr}: {error}");
                        }
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_health,
            database_health,
            seed_sample_project,
            list_projects,
            get_project_sync_mode,
            update_project_sync_mode,
            list_project_participants,
            list_project_queue_entries,
            list_project_matches,
            list_project_seasons,
            duplicate_season,
            create_match,
            record_match_result,
            undo_match_result,
            replace_match_participant,
            activate_panic_mode,
            deactivate_panic_mode,
            get_panic_mode,
            record_official_draw,
            list_official_draw_audits,
            get_project_normalization_settings,
            update_project_normalization_settings,
            get_project_leaderboard_settings,
            update_project_leaderboard_settings,
            get_project_feature_manifest,
            update_project_feature_manifest,
            get_project_automation_rules,
            update_project_automation_rules,
            create_manual_participant,
            preview_participant_csv,
            import_participant_csv,
            rollback_participant_csv_import,
            request_identity_link,
            list_identity_link_requests,
            resolve_identity_link_request,
            apply_chat_command,
            update_participant_status,
            ban_participant,
            lift_participant_ban,
            list_participant_bans,
            list_active_project_ban_events,
            join_participant_to_queue,
            suspend_participant,
            lift_all_active_suspensions,
            create_duel_rule,
            list_project_duel_rules,
            delete_duel_rule,
            get_installation_acquisition_mode,
            set_installation_acquisition_mode,
            rename_participant,
            delete_or_archive_participant,
            export_project_to_app_data,
            export_official_draw_audit_to_app_data,
            list_project_exports,
            list_official_draw_audit_exports,
            read_official_draw_audit_export_from_app_data,
            import_project_export_from_app_data,
            export_project_template_to_app_data,
            create_project,
            list_project_templates,
            import_project_template_from_app_data,
            get_project_asset_links,
            update_project_asset_links,
            scan_local_asset_folder,
            allow_asset_folder,
            store_integration_secret,
            read_integration_secret,
            delete_integration_secret,
            get_diagnostics_bundle,
            export_diagnostics_bundle_to_app_data,
            list_diagnostics_bundles,
            check_obs_connection,
            fetch_obs_scene_catalog,
            build_oauth_authorization_request,
            join_sync_server,
            push_local_events,
            pull_remote_events,
            list_pending_sync_conflicts,
            resolve_sync_conflict,
            send_sync_presence_heartbeat,
            list_sync_presence,
            wait_for_sync_notification,
            publish_public_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("failed to run PoolAuPot");
}
