//! Thin Tauri commands. All the logic is in `backend` / `views`; blocking work (SQLite, the pipe) runs off the UI
//! thread.

// An async command that borrows the managed state must return a `Result`. These cannot fail (errors travel inside the data), so
// the error type is empty.
#![allow(clippy::result_unit_err)]

use std::sync::Arc;

use serde::Serialize;

use syntrac_core::{AddressScope, SystemClock};
use tauri::State;

use crate::activity::ActivityView;
use crate::backend::{Backend, Data};
use crate::data_move::{self, DataLocationView, MoveOutcome, MoveProgress, MoveState, PowerShellRunner};
use crate::health::HealthView;
use crate::history::SystemHistoryView;
use crate::history_findings::{FindingsView, ReviewView};
use crate::history_map::ConnectionMapView;
use crate::history_network::{
    DestinationHistoryView, DestinationOrderParam, DestinationsView, NewDestinationsView, OwnersView,
    ProgramDestinationsView,
};
use crate::history_programs::{Grouping, ProgramHistoryView, ProgramMetricParam, ProgramsView};
use crate::history_tree::ProcessTreeView;
use crate::known_view::KnownProgramsView;
use crate::owner_data_view::OwnerDataStateView;
use crate::prefs::PrefsHandle;
use crate::views::{ConnectionRowView, OverviewView, ProcessListParams, ProcessRowView};

pub type SharedBackend = Arc<Backend<SystemClock>>;

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tauri::async_runtime::spawn_blocking(work).await.ok()
}

fn internal<T>() -> Data<T> {
    Data::Error { message: "Internal error while reading the data.".to_owned() }
}

#[tauri::command]
pub async fn get_health(backend: State<'_, SharedBackend>) -> Result<HealthView, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.health()).await.unwrap_or_else(|| HealthView::unknown("Internal error.")))
}

#[tauri::command]
pub async fn get_activity(backend: State<'_, SharedBackend>, range_secs: u64) -> Result<Data<ActivityView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.activity(range_secs)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_overview(backend: State<'_, SharedBackend>, range_secs: u64) -> Result<Data<OverviewView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.overview(range_secs)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_system_history(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
) -> Result<Data<SystemHistoryView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.system_history(range_secs)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_top_programs(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    metric: ProgramMetricParam,
    limit: Option<usize>,
    group_by_product: Option<bool>,
) -> Result<Data<ProgramsView>, ()> {
    let backend = Arc::clone(&backend);
    let grouping = if group_by_product.unwrap_or(false) { Grouping::ByProduct } else { Grouping::None };
    Ok(blocking(move || backend.top_programs(range_secs, metric, limit, grouping)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_program_history(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    path: String,
) -> Result<Data<ProgramHistoryView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.program_history(range_secs, path)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_process_tree(
    backend: State<'_, SharedBackend>,
    window_secs: u64,
) -> Result<Data<ProcessTreeView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.process_tree(window_secs)).await.unwrap_or_else(internal))
}

fn scope_of(all_addresses: Option<bool>) -> AddressScope {
    if all_addresses.unwrap_or(false) {
        AddressScope::All
    } else {
        AddressScope::Internet
    }
}

#[tauri::command]
pub async fn get_top_destinations(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    order: DestinationOrderParam,
    limit: Option<usize>,
    all_addresses: Option<bool>,
) -> Result<Data<DestinationsView>, ()> {
    let backend = Arc::clone(&backend);
    let scope = scope_of(all_addresses);
    Ok(blocking(move || backend.top_destinations(range_secs, order, scope, limit)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_program_destinations(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    path: String,
    limit: Option<usize>,
    all_addresses: Option<bool>,
) -> Result<Data<ProgramDestinationsView>, ()> {
    let backend = Arc::clone(&backend);
    let scope = scope_of(all_addresses);
    Ok(blocking(move || backend.program_destinations(range_secs, path, scope, limit)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_findings(
    backend: State<'_, SharedBackend>,
    status: Option<String>,
    limit: Option<usize>,
) -> Result<Data<FindingsView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.findings(status, limit)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn decide_finding(
    backend: State<'_, SharedBackend>,
    id: i64,
    decision: String,
    days: Option<u32>,
    note: Option<String>,
    scope: Option<String>,
) -> Result<WriteOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.decide_finding(id, decision, days, note, scope).map(|()| None)).await;
    Ok(WriteOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

#[tauri::command]
pub async fn get_review(backend: State<'_, SharedBackend>, limit: Option<usize>) -> Result<Data<ReviewView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.review(limit)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn confirm_review(backend: State<'_, SharedBackend>, root: String) -> Result<WriteOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.confirm_review(root).map(|()| None)).await;
    Ok(WriteOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

#[tauri::command]
pub async fn confirm_review_programs(
    backend: State<'_, SharedBackend>,
    root: String,
    publisher: Option<String>,
) -> Result<WriteOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.confirm_review_programs(root, publisher).map(|()| None)).await;
    Ok(WriteOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

#[tauri::command]
pub async fn remove_expectation(backend: State<'_, SharedBackend>, id: i64) -> Result<WriteOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.remove_expectation(id).map(|()| None)).await;
    Ok(WriteOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

#[tauri::command]
pub async fn get_top_owners(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    limit: Option<usize>,
    all_addresses: Option<bool>,
) -> Result<Data<OwnersView>, ()> {
    let backend = Arc::clone(&backend);
    let scope = scope_of(all_addresses);
    Ok(blocking(move || backend.top_owners(range_secs, scope, limit)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_connection_map(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    programs: Option<usize>,
    networks: Option<usize>,
    all_addresses: Option<bool>,
) -> Result<Data<ConnectionMapView>, ()> {
    let backend = Arc::clone(&backend);
    let scope = scope_of(all_addresses);
    Ok(blocking(move || backend.connection_map(range_secs, scope, programs, networks)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_new_destinations(
    backend: State<'_, SharedBackend>,
    window_secs: u64,
    limit: Option<usize>,
    all_addresses: Option<bool>,
) -> Result<Data<NewDestinationsView>, ()> {
    let backend = Arc::clone(&backend);
    let scope = scope_of(all_addresses);
    Ok(blocking(move || backend.new_destinations(window_secs, scope, limit)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_destination_history(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    addr: String,
) -> Result<Data<DestinationHistoryView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.destination_history(range_secs, addr)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn get_known_programs(backend: State<'_, SharedBackend>) -> Result<Data<KnownProgramsView>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.known_programs()).await.unwrap_or_else(internal))
}

/// The result of a change request: the service's own words when it refuses.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteOutcome {
    pub ok: bool,
    pub id: Option<i64>,
    pub message: Option<String>,
}

impl WriteOutcome {
    fn from_result(result: Result<Option<i64>, String>) -> Self {
        match result {
            Ok(id) => Self { ok: true, id, message: None },
            Err(message) => Self { ok: false, id: None, message: Some(message) },
        }
    }
}

#[tauri::command]
pub async fn mark_known_program(
    backend: State<'_, SharedBackend>,
    path: String,
    label: String,
    note: Option<String>,
) -> Result<WriteOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.mark_known(path, label, note).map(Some)).await;
    Ok(WriteOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

#[tauri::command]
pub async fn unmark_known_program(backend: State<'_, SharedBackend>, id: i64) -> Result<WriteOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.unmark_known(id).map(|()| None)).await;
    Ok(WriteOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

/// The result of asking the service about owner data: its state, or why it could not say.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerDataOutcome {
    pub ok: bool,
    pub state: Option<OwnerDataStateView>,
    pub message: Option<String>,
}

impl OwnerDataOutcome {
    fn from_result(result: Result<OwnerDataStateView, String>) -> Self {
        match result {
            Ok(state) => Self { ok: true, state: Some(state), message: None },
            Err(message) => Self { ok: false, state: None, message: Some(message) },
        }
    }
}

#[tauri::command]
pub async fn get_owner_data_status(backend: State<'_, SharedBackend>) -> Result<OwnerDataOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.owner_data_status()).await;
    Ok(OwnerDataOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

/// Starts the download of the owner data. The window asks the user to confirm first; the service does the download.
#[tauri::command]
pub async fn refresh_owner_data(backend: State<'_, SharedBackend>) -> Result<OwnerDataOutcome, ()> {
    let backend = Arc::clone(&backend);
    let result = blocking(move || backend.refresh_owner_data()).await;
    Ok(OwnerDataOutcome::from_result(result.unwrap_or_else(|| Err("The request could not be run.".to_owned()))))
}

#[tauri::command]
pub async fn list_processes(
    backend: State<'_, SharedBackend>,
    params: ProcessListParams,
) -> Result<Data<Vec<ProcessRowView>>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.processes(params)).await.unwrap_or_else(internal))
}

#[tauri::command]
pub async fn list_connections(
    backend: State<'_, SharedBackend>,
    range_secs: u64,
    limit: Option<usize>,
) -> Result<Data<Vec<ConnectionRowView>>, ()> {
    let backend = Arc::clone(&backend);
    Ok(blocking(move || backend.connections(range_secs, limit)).await.unwrap_or_else(internal))
}

/// Whether Windows notifications for new suspicious findings are on (a setting of the program, not of the page).
#[tauri::command]
pub fn get_notifications_on(prefs: State<'_, PrefsHandle>) -> bool {
    prefs.notifications_on()
}

/// Switches the notifications and keeps the tray menu's check mark in step.
#[tauri::command]
pub fn set_notifications_on(app: tauri::AppHandle, prefs: State<'_, PrefsHandle>, on: bool) {
    prefs.set_notifications_on(on);
    crate::tray::refresh_notifications_item(&app, on);
}

/// The folder of the installed program (where its setup scripts are), or None when that cannot be told.
fn program_folder() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()?.parent().map(std::path::Path::to_path_buf)
}

/// Settings, "Data location": where the database is, how big, and the room left on its drive.
#[tauri::command]
pub async fn get_data_location(backend: State<'_, SharedBackend>) -> Result<DataLocationView, ()> {
    let backend = Arc::clone(&backend);
    let view = blocking(move || {
        let database = backend.database_path();
        let script = program_folder().and_then(|folder| data_move::locate_script(&folder));
        data_move::data_location(&database, data_move::drive_free_bytes(&database), script.is_some())
    })
    .await;
    view.ok_or(())
}

/// Where a running check or move has got to (the step, and how many bytes of its work are done); None before the script has said.
#[tauri::command]
pub async fn move_progress() -> Result<Option<MoveProgress>, ()> {
    let progress = blocking(|| data_move::read_progress(&data_move::progress_file())).await;
    progress.ok_or(())
}

/// Checks a folder for the data (`dry_run`) or moves the database there. The real move asks Windows for administrator rights and
/// can take minutes, so this runs off the UI thread and the page waits for it.
#[tauri::command]
pub async fn move_data(folder: String, dry_run: bool) -> Result<MoveOutcome, ()> {
    let outcome = blocking(move || match program_folder().and_then(|folder| data_move::locate_script(&folder)) {
        Some(script) => data_move::run_move(&PowerShellRunner { script }, &folder, dry_run),
        None => MoveOutcome {
            state: MoveState::Unavailable,
            mode: None,
            lines: vec!["Moving the data is only possible in an installed SYNTRAC.".into()],
        },
    })
    .await;
    outcome.ok_or(())
}
