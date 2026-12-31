//! Native and headless shell entry points and browser refusals.
//! Provenance: our own launch code, moved from egui_app/mod.rs.

use super::gpu;
#[cfg(not(target_arch = "wasm32"))]
use super::{shell, shell_window};

/// Entry for `--ui egui`; returns the process exit code. `--headless`
/// selects the no-window proof (seeded document, or the file named on the
/// command line (#2648); fallback adapter, View3D readback); anything else
/// opens the windowed shell.
pub fn run(args: &[String]) -> i32 {
    // M4.2: the backend pick is validated before anything opens - a bad
    // name refuses by name (exit 2, the `--ui` shape), never silently auto.
    let env = std::env::var("CAMCRAFT_GPU_BACKEND").ok();
    let pick = match gpu::pick_from(args, env.as_deref()) {
        Ok(p) => p,
        Err(err) => {
            diag_warn!("gpu: {err}");
            return 2;
        }
    };
    // #74: the adapter-name choice (`--gpu <substring>` over CAMCRAFT_GPU).
    let want_env = std::env::var("CAMCRAFT_GPU").ok();
    let want = match gpu::adapter_from(args, want_env.as_deref()) {
        Ok(w) => w,
        Err(err) => {
            diag_warn!("gpu: {err}");
            return 2;
        }
    };
    // #183: the live MCP server is opt-in - off unless asked for.
    let mcp_env = std::env::var("CAMCRAFT_MCP_PORT").ok();
    let mcp_port = match camcraft_app::mcp::port_from(args, mcp_env.as_deref()) {
        Ok(p) => p,
        Err(err) => {
            diag_warn!("mcp: {err}");
            return 2;
        }
    };
    let idle_env = std::env::var("CAMCRAFT_MCP_IDLE_TIMEOUT").ok();
    let mcp_idle = match camcraft_app::mcp::idle_timeout_from(args, idle_env.as_deref()) {
        Ok(idle) => idle,
        Err(err) => {
            diag_warn!("mcp: {err}");
            return 2;
        }
    };
    if args.iter().any(|a| a == "--headless") {
        if pick != gpu::GpuPick::Auto || want.is_some() {
            diag_info!("gpu: --headless pins the fallback adapter for determinism; backend and adapter picks ignored");
        }
        // #2648: a file named on a headless start opens there too, or is
        // refused by name (rc 2) - never ignored.
        match crate::launch_file::command(&crate::cli_options::files(args)) {
            Ok(open) => run_headless(open),
            Err(msg) => {
                diag_warn!("egui shell headless: {msg}");
                2
            }
        }
    } else {
        // #2462: the file named on the command line opens in the window;
        // #3609: read-only with `--read-only`.
        run_windowed(pick, want, mcp_port, mcp_idle, &crate::cli_options::files(args), crate::cli_options::start_mode(args), crate::cli_options::read_only(args))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_headless(open: Option<crate::state::CommandKind>) -> i32 {
    match shell::headless::run(open) {
        Ok(drawn) => {
            diag_info!("egui shell headless: {drawn}, View3D green");
            0
        }
        Err(err) => {
            diag_warn!("egui shell headless FAILED: {err}");
            1
        }
    }
}

/// #31: the headless proof blocks on the adapter and the readback; the
/// browser build refuses it by name like the windowed entry.
#[cfg(target_arch = "wasm32")]
fn run_headless(_open: Option<crate::state::CommandKind>) -> i32 {
    diag_warn!("{WASM_NO_WINDOW}");
    2
}

#[cfg(not(target_arch = "wasm32"))]
fn run_windowed(pick: gpu::GpuPick, want: Option<String>, mcp_port: Option<u16>, mcp_idle: std::time::Duration, files: &[String], start: crate::cli_options::StartMode, read_only: bool) -> i32 {
    shell_window::run_windowed(pick, want, mcp_port, mcp_idle, files, start, read_only)
}

/// #31: the browser build has no winit window to open - its shell is the
/// web runner still owed on that issue - so the windowed entry refuses by
/// name instead of pretending.
#[cfg(target_arch = "wasm32")]
fn run_windowed(_pick: gpu::GpuPick, _want: Option<String>, _mcp_port: Option<u16>, _mcp_idle: std::time::Duration, _files: &[String], _start: crate::cli_options::StartMode, _read_only: bool) -> i32 {
    diag_warn!("{WASM_NO_WINDOW}");
    2
}

/// What the wasm32 build says when asked for a native window (#31).
#[cfg(target_arch = "wasm32")]
pub(crate) const WASM_NO_WINDOW: &str =
    "camcraft-ui: the windowed shell and the headless proof are native-only; in a browser the page starts the shell (camcraft_start, #31)";
