#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--gpu-bench") {
        kyrus_manager_lib::run_gpu_bench_cli();
        return;
    }
    kyrus_manager_lib::run();
}
