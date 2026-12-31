mod admin;
mod apps;
mod benchmarks;
mod bloatware;
mod cache;
mod cleanup;
mod control;
mod firewall;
mod gpu;
mod gpu_bench_hud;
mod gpu_bench_native;
mod hardware;
mod jobs;
mod llm_bench;
mod mft;
mod models;
mod network;
mod performance;
mod predict;
mod process;
mod progress;
mod scheduler;
mod services;
mod shellutil;
mod silicon_specs;
mod startup;
mod storage;
mod system_extra;
mod tools;
mod treemap;
mod updater;
mod users;
mod winmgmt;

use models::*;
use progress::ProgressEmitter;
use tauri::AppHandle;

async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

async fn blocking_res<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_admin_status() -> Result<AdminStatus, String> {
    blocking(admin::status).await
}

#[tauri::command]
async fn take_boot_view() -> Result<Option<String>, String> {
    blocking(|| {
        let path = std::env::temp_dir().join("kyrus-next-view.txt");
        if !path.exists() {
            return None;
        }
        let raw = std::fs::read_to_string(&path).ok()?;
        let _ = std::fs::remove_file(&path);
        let v = raw.trim().to_string();
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    })
    .await
}

#[tauri::command]
async fn relaunch_admin() -> Result<(), String> {
    blocking_res(admin::relaunch_as_admin).await
}

#[tauri::command]
async fn list_drives() -> Result<Vec<DriveInfo>, String> {
    blocking(storage::list_drives).await
}

#[tauri::command]
async fn scan_storage(app: AppHandle, options: ScanOptions) -> Result<StorageScanResult, String> {
    let emitter = ProgressEmitter::new(app, "storage");
    let root_label = options.root.clone();
    blocking_res(move || {
        let job = jobs::JobHandle::start("storage", "Deep storage scan", &root_label, 0, false, false);
        let res = storage::scan_storage_with_progress(options, Some(&emitter));
        match &res {
            Ok(r) => job.finish("completed", &format!("{} items · {} ms", r.entries.len(), r.elapsed_ms), r.total_scanned_bytes),
            Err(e) => job.finish("failed", e, 0),
        }
        res
    })
    .await
}

#[tauri::command]
async fn clear_storage_cache() -> Result<(), String> {
    blocking(|| {
        cache::clear_dir_size_cache();
        mft::clear_all();
    })
    .await
}

#[tauri::command]
async fn check_for_update() -> Result<updater::UpdateInfo, String> {
    blocking_res(updater::check_for_update).await
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    url: String,
    asset_name: String,
    asset_size: Option<u64>,
) -> Result<String, String> {
    let emitter = ProgressEmitter::new(app.clone(), "update");
    let res = blocking_res(move || {
        updater::download_and_launch_update(&url, &asset_name, asset_size, Some(&emitter))
    })
    .await?;
    // Give the installer a moment to spawn, then exit cleanly so files can be updated
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(900));
        app.exit(0);
    });
    Ok(res)
}

#[tauri::command]
async fn find_largest_files(
    app: AppHandle,
    root: String,
    limit: Option<usize>,
    min_size_bytes: Option<u64>,
) -> Result<Vec<storage::LargeFile>, String> {
    let emitter = ProgressEmitter::new(app, "largest");
    let lim = limit.unwrap_or(200);
    let min = min_size_bytes.unwrap_or(50 * 1024 * 1024);
    blocking_res(move || {
        storage::find_largest_files_with_progress(&root, lim, min, Some(&emitter))
    })
    .await
}

#[tauri::command]
async fn build_treemap(
    app: AppHandle,
    root: String,
    max_children: Option<usize>,
    max_depth: Option<usize>,
) -> Result<TreemapNode, String> {
    let emitter = ProgressEmitter::new(app, "treemap");
    let mc = max_children.unwrap_or(24);
    let md = max_depth.unwrap_or(2);
    blocking_res(move || {
        emitter.emit("mapping", &root, 0, 0, 0, true);
        let result = treemap::build_treemap(&root, mc, md);
        if result.is_ok() {
            emitter.finish("Treemap ready");
        }
        result
    })
    .await
}

#[tauri::command]
async fn delete_paths(app: AppHandle, paths: Vec<String>) -> DeleteResult {
    let emitter = ProgressEmitter::new(app, "delete");
    tauri::async_runtime::spawn_blocking(move || {
        jobs::delete_paths_managed(paths, Some(&emitter))
    })
    .await
    .unwrap_or(DeleteResult {
        deleted: vec![],
        failed: vec![],
        freed_bytes: 0,
    })
}

#[tauri::command]
async fn discover_temp(app: AppHandle) -> Vec<TempCandidate> {
    let emitter = ProgressEmitter::new(app, "cleanup");
    tauri::async_runtime::spawn_blocking(move || {
        emitter.emit("scanning", "Temp & junk locations", 0, 0, 0, true);
        let rows = cleanup::discover_temp();
        emitter.finish(&format!("{} candidates", rows.len()));
        rows
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn list_processes() -> Result<Vec<ProcessInfo>, String> {
    blocking(process::refresh_and_list).await
}

#[tauri::command]
async fn kill_process(pid: u32) -> Result<(), String> {
    blocking_res(move || process::kill_process(pid)).await
}

#[tauri::command]
async fn kill_processes(pids: Vec<u32>) -> Result<Vec<(u32, Result<(), String>)>, String> {
    blocking(move || process::kill_processes(pids)).await
}

#[tauri::command]
async fn set_process_priority(pid: u32, class: String) -> Result<(), String> {
    blocking_res(move || process::set_priority(pid, &class)).await
}

#[tauri::command]
async fn get_performance() -> Result<PerformanceSnapshot, String> {
    blocking(performance::snapshot).await
}

#[tauri::command]
async fn list_apps() -> Result<Vec<InstalledApp>, String> {
    blocking(apps::list_installed_apps).await
}

#[tauri::command]
async fn uninstall_app(
    id: String,
    prefer_quiet: bool,
    auto_advance: bool,
) -> Result<UninstallResult, String> {
    blocking(move || apps::uninstall_app(&id, prefer_quiet, auto_advance)).await
}

#[tauri::command]
async fn uninstall_apps(
    app: AppHandle,
    ids: Vec<String>,
    prefer_quiet: bool,
    auto_advance: bool,
) -> Result<Vec<UninstallResult>, String> {
    let emitter = ProgressEmitter::new(app, "uninstall");
    blocking(move || jobs::uninstall_apps_managed(ids, prefer_quiet, auto_advance, Some(&emitter)))
        .await
}

#[tauri::command]
async fn get_hardware_suite(force: Option<bool>) -> Result<hardware::HardwareSuite, String> {
    let f = force.unwrap_or(false);
    blocking_res(move || hardware::hardware_suite(f)).await
}

#[tauri::command]
async fn get_sensors_snapshot() -> Result<hardware::SensorSnapshot, String> {
    blocking(hardware::sensors_snapshot).await
}

#[tauri::command]
async fn list_jobs() -> Result<Vec<jobs::JobInfo>, String> {
    blocking(jobs::list_jobs).await
}

#[tauri::command]
async fn pause_job(id: String) -> Result<String, String> {
    blocking_res(move || jobs::pause_job(&id)).await
}

#[tauri::command]
async fn resume_job(id: String) -> Result<String, String> {
    blocking_res(move || jobs::resume_job(&id)).await
}

#[tauri::command]
async fn cancel_job(id: String) -> Result<String, String> {
    blocking_res(move || jobs::cancel_job(&id)).await
}

#[tauri::command]
async fn revert_job(id: String) -> Result<String, String> {
    blocking_res(move || jobs::revert_job(&id)).await
}

#[tauri::command]
async fn dismiss_job(id: String) -> Result<(), String> {
    blocking_res(move || jobs::dismiss_job(&id)).await
}

#[tauri::command]
async fn list_services() -> Result<Vec<ServiceInfo>, String> {
    blocking_res(services::list_services).await
}

#[tauri::command]
async fn control_service(name: String, action: String) -> Result<String, String> {
    blocking_res(move || services::control_service(&name, &action)).await
}

#[tauri::command]
async fn list_startup() -> Result<Vec<StartupItem>, String> {
    blocking(startup::list_startup).await
}

#[tauri::command]
async fn disable_startup(name: String, location: String) -> Result<(), String> {
    blocking_res(move || startup::disable_startup(&name, &location)).await
}

#[tauri::command]
async fn predict_space(request: PredictRequest) -> Result<SpacePrediction, String> {
    blocking(move || predict::predict(request)).await
}

#[tauri::command]
async fn control_catalog() -> Result<Vec<control::ControlAction>, String> {
    blocking(control::catalog).await
}

#[tauri::command]
async fn run_control_action(id: String) -> Result<String, String> {
    blocking_res(move || control::run_action(&id)).await
}

#[tauri::command]
async fn list_gpus() -> Result<Vec<gpu::GpuInfo>, String> {
    blocking(gpu::list_gpus).await
}

#[tauri::command]
async fn nvidia_snapshot() -> Result<gpu::NvidiaSnapshot, String> {
    blocking(gpu::nvidia_snapshot).await
}

#[tauri::command]
async fn firewall_profiles() -> Result<Vec<firewall::FirewallProfile>, String> {
    blocking_res(firewall::list_profiles).await
}

#[tauri::command]
async fn firewall_rules(limit: Option<usize>) -> Result<Vec<firewall::FirewallRule>, String> {
    let lim = limit.unwrap_or(200);
    blocking_res(move || firewall::list_rules(lim)).await
}

#[tauri::command]
async fn firewall_set_state(profile: String, enable: bool) -> Result<String, String> {
    blocking_res(move || firewall::set_profile_state(&profile, enable)).await
}

#[tauri::command]
async fn list_scheduled_tasks(
    limit: Option<usize>,
) -> Result<Vec<scheduler::ScheduledTask>, String> {
    let lim = limit.unwrap_or(400);
    blocking_res(move || scheduler::list_tasks(lim)).await
}

#[tauri::command]
async fn run_scheduled_task(name: String) -> Result<String, String> {
    blocking_res(move || scheduler::run_task(&name)).await
}

#[tauri::command]
async fn end_scheduled_task(name: String) -> Result<String, String> {
    blocking_res(move || scheduler::end_task(&name)).await
}

#[tauri::command]
async fn set_scheduled_task(name: String, enable: bool) -> Result<String, String> {
    blocking_res(move || scheduler::change_task(&name, enable)).await
}

#[tauri::command]
async fn list_network_adapters() -> Result<Vec<network::NetworkAdapter>, String> {
    blocking(network::list_adapters).await
}

#[tauri::command]
async fn ipconfig_all() -> Result<Vec<network::IpConfigEntry>, String> {
    blocking_res(network::ipconfig_all).await
}

#[tauri::command]
async fn list_user_sessions() -> Result<Vec<users::UserSession>, String> {
    blocking_res(users::list_sessions).await
}

#[tauri::command]
async fn list_local_users() -> Result<Vec<String>, String> {
    blocking_res(users::list_local_users).await
}

#[tauri::command]
async fn list_env_vars() -> Result<Vec<system_extra::EnvVar>, String> {
    blocking(system_extra::list_env_vars).await
}

#[tauri::command]
async fn list_power_plans() -> Result<Vec<system_extra::PowerPlan>, String> {
    blocking_res(system_extra::list_power_plans).await
}

#[tauri::command]
async fn set_power_plan(guid: String) -> Result<String, String> {
    blocking_res(move || system_extra::set_power_plan(&guid)).await
}

#[tauri::command]
async fn recent_system_errors(
    limit: Option<usize>,
) -> Result<Vec<system_extra::EventEntry>, String> {
    let lim = limit.unwrap_or(80);
    blocking_res(move || system_extra::recent_errors(lim)).await
}

#[tauri::command]
async fn reveal_in_explorer(path: String) -> Result<String, String> {
    blocking_res(move || system_extra::reveal_in_explorer(&path)).await
}

#[tauri::command]
async fn kill_process_tree(pid: u32) -> Result<(), String> {
    blocking_res(move || process::kill_process_tree(pid)).await
}

#[tauri::command]
async fn suspend_process(pid: u32) -> Result<(), String> {
    blocking_res(move || process::suspend_process(pid)).await
}

#[tauri::command]
async fn resume_process(pid: u32) -> Result<(), String> {
    blocking_res(move || process::resume_process(pid)).await
}

#[tauri::command]
async fn disk_inventory() -> Result<winmgmt::DiskInventory, String> {
    blocking_res(winmgmt::disk_inventory).await
}

#[tauri::command]
async fn set_disk_online(number: i32, online: bool) -> Result<String, String> {
    blocking_res(move || winmgmt::set_disk_online(number, online)).await
}

#[tauri::command]
async fn set_disk_readonly(number: i32, read_only: bool) -> Result<String, String> {
    blocking_res(move || winmgmt::set_disk_readonly(number, read_only)).await
}

#[tauri::command]
async fn list_devices(class: Option<String>) -> Result<Vec<winmgmt::DeviceEntry>, String> {
    blocking_res(move || winmgmt::list_devices(class)).await
}

#[tauri::command]
async fn set_device_enabled(instance_id: String, enable: bool) -> Result<String, String> {
    blocking_res(move || winmgmt::set_device_enabled(&instance_id, enable)).await
}

#[tauri::command]
async fn system_about() -> Result<winmgmt::SystemAbout, String> {
    blocking_res(winmgmt::system_about).await
}

#[tauri::command]
async fn list_event_log(
    log: Option<String>,
    limit: Option<usize>,
    level: Option<String>,
) -> Result<Vec<winmgmt::EventLogEntry>, String> {
    blocking_res(move || {
        winmgmt::list_events(
            log.as_deref().unwrap_or("System"),
            limit.unwrap_or(120),
            level,
        )
    })
    .await
}

#[tauri::command]
async fn set_adapter_enabled(name: String, enable: bool) -> Result<String, String> {
    blocking_res(move || winmgmt::set_adapter_enabled(&name, enable)).await
}

#[tauri::command]
async fn rescan_disks() -> Result<String, String> {
    blocking_res(winmgmt::rescan_disks).await
}

#[tauri::command]
async fn assign_drive_letter(
    disk_number: i32,
    partition_number: i32,
    letter: String,
) -> Result<String, String> {
    blocking_res(move || winmgmt::assign_drive_letter(disk_number, partition_number, &letter)).await
}

#[tauri::command]
async fn remove_drive_letter(disk_number: i32, partition_number: i32) -> Result<String, String> {
    blocking_res(move || winmgmt::remove_drive_letter(disk_number, partition_number)).await
}

#[tauri::command]
async fn initialize_disk(number: i32, style: Option<String>) -> Result<String, String> {
    blocking_res(move || winmgmt::initialize_disk(number, style.as_deref().unwrap_or("GPT"))).await
}

#[tauri::command]
async fn open_volume(letter: String) -> Result<String, String> {
    blocking_res(move || winmgmt::open_volume(&letter)).await
}

#[tauri::command]
async fn scan_bloatware(app: AppHandle) -> Result<bloatware::BloatScanResult, String> {
    let emitter = ProgressEmitter::new(app, "bloatware");
    blocking_res(move || bloatware::scan_bloatware(Some(&emitter))).await
}

#[tauri::command]
async fn remove_bloat_items(ids: Vec<String>) -> Vec<bloatware::BloatRemoveResult> {
    tauri::async_runtime::spawn_blocking(move || bloatware::remove_bloat_items(ids))
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn run_cpu_benchmark() -> Result<benchmarks::CpuBenchResult, String> {
    blocking_res(benchmarks::run_cpu_benchmark).await
}

#[tauri::command]
async fn run_ram_benchmark() -> Result<benchmarks::RamBenchResult, String> {
    blocking_res(benchmarks::run_ram_benchmark).await
}

#[tauri::command]
async fn run_disk_benchmark(drive: String) -> Result<benchmarks::DiskBenchResult, String> {
    blocking_res(move || benchmarks::run_disk_benchmark(drive)).await
}

#[tauri::command]
fn start_cpu_stress(threads: Option<usize>) -> benchmarks::StressStatus {
    benchmarks::start_cpu_stress(threads)
}

#[tauri::command]
fn stop_cpu_stress() -> benchmarks::StressStatus {
    benchmarks::stop_cpu_stress()
}

#[tauri::command]
fn get_cpu_stress_status() -> benchmarks::StressStatus {
    benchmarks::get_cpu_stress_status()
}

#[tauri::command]
async fn ping_target(host: String, label: String, port: u16) -> Result<tools::PingResult, String> {
    blocking(move || tools::ping_target(host, label, port)).await
}

#[tauri::command]
async fn list_listening_ports(limit: Option<usize>) -> Result<Vec<tools::ListeningPort>, String> {
    let lim = limit.unwrap_or(150);
    blocking(move || tools::list_listening_ports(lim)).await
}

#[tauri::command]
async fn get_battery_health() -> Result<tools::BatteryHealth, String> {
    blocking(tools::get_battery_health).await
}

#[tauri::command]
async fn run_native_gpu_benchmark(
    app: AppHandle,
    config: gpu_bench_native::NativeGpuBenchConfig,
) -> Result<gpu_bench_native::NativeGpuBenchTick, String> {
    blocking_res(move || gpu_bench_native::launch_native_gpu_bench(app, config)).await
}

#[tauri::command]
async fn get_exe_icons(paths: Vec<String>) -> std::collections::HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(move || apps::get_exe_icons_batch(paths))
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn detect_local_llm_runtimes() -> Vec<llm_bench::LocalLlmEndpoint> {
    tauri::async_runtime::spawn_blocking(llm_bench::detect_local_llm_runtimes)
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn run_ollama_benchmark(model: String) -> Result<llm_bench::LlmBenchResult, String> {
    blocking_res(move || llm_bench::run_ollama_benchmark(model)).await
}

#[tauri::command]
async fn run_optin_gguf_benchmark(
    tier: String,
    auto_delete: bool,
) -> Result<llm_bench::LlmBenchResult, String> {
    blocking_res(move || llm_bench::run_optin_gguf_benchmark(tier, auto_delete)).await
}

#[tauri::command]
async fn delete_cached_llm_models() -> Result<String, String> {
    blocking_res(llm_bench::delete_cached_llm_models).await
}

pub fn run_gpu_bench_cli() {
    gpu_bench_native::run_gpu_bench_cli();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(all(windows, not(debug_assertions)))]
    {
        if !admin::is_elevated() {
            match admin::relaunch_as_admin() {
                Ok(()) => return,
                Err(e) => eprintln!("Failed to elevate: {e}"),
            }
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Start real-time telemetry engine, background job hub + parallel startup pre-warmer.
            jobs::init_app_handle(app.handle().clone());
            performance::start_telemetry_engine(app.handle().clone());
            cache::prewarm_background();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_admin_status,
            take_boot_view,
            relaunch_admin,
            list_drives,
            scan_storage,
            clear_storage_cache,
            check_for_update,
            install_update,
            find_largest_files,
            delete_paths,
            discover_temp,
            list_processes,
            kill_process,
            kill_processes,
            set_process_priority,
            get_performance,
            list_apps,
            uninstall_app,
            uninstall_apps,
            get_hardware_suite,
            get_sensors_snapshot,
            list_jobs,
            pause_job,
            resume_job,
            cancel_job,
            revert_job,
            dismiss_job,
            list_services,
            control_service,
            list_startup,
            disable_startup,
            predict_space,
            control_catalog,
            run_control_action,
            build_treemap,
            list_gpus,
            nvidia_snapshot,
            firewall_profiles,
            firewall_rules,
            firewall_set_state,
            list_scheduled_tasks,
            run_scheduled_task,
            end_scheduled_task,
            set_scheduled_task,
            list_network_adapters,
            ipconfig_all,
            list_user_sessions,
            list_local_users,
            list_env_vars,
            list_power_plans,
            set_power_plan,
            recent_system_errors,
            reveal_in_explorer,
            kill_process_tree,
            suspend_process,
            resume_process,
            disk_inventory,
            set_disk_online,
            set_disk_readonly,
            list_devices,
            set_device_enabled,
            system_about,
            list_event_log,
            set_adapter_enabled,
            rescan_disks,
            assign_drive_letter,
            remove_drive_letter,
            initialize_disk,
            open_volume,
            scan_bloatware,
            remove_bloat_items,
            run_cpu_benchmark,
            run_ram_benchmark,
            run_disk_benchmark,
            start_cpu_stress,
            stop_cpu_stress,
            get_cpu_stress_status,
            ping_target,
            list_listening_ports,
            get_battery_health,
            run_native_gpu_benchmark,
            get_exe_icons,
            detect_local_llm_runtimes,
            run_ollama_benchmark,
            run_optin_gguf_benchmark,
            delete_cached_llm_models,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kyrus Manager");
}
