//! What an external MCP server must pass before it starts and before each
//! request (#5179): the chat turn's reach, and the program the person trusted.
//! Provenance: our own design, specced from issue #5179; SHA-256 per FIPS 180-4 (`camcraft_kernel`).

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::prefs::ExternalMcpServer;

/// How much of a program file is read at a time for its digest.
const READ_CHUNK: usize = 1 << 16;

/// The chat turn that wants an external server. It has no `Default` on
/// purpose: each caller states each field, so no field is forgotten open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// The model of the turn is a cloud model.
    pub cloud_model: bool,
    /// The chat's offline-only switch is on.
    pub offline_only: bool,
    /// The chat is in its read-only mode.
    pub read_only: bool,
}

/// Why this turn may not use a server, checked before each request.
/// Offline-only refuses each external server: CamCraft cannot see where an
/// external program sends its data.
pub(super) fn admit_turn(allow_cloud_data: bool, reach: &Reach) -> Result<(), String> {
    if reach.read_only {
        return Err("the chat is read-only: no external tool runs".into());
    }
    if reach.offline_only {
        return Err("the chat is offline-only: no external server runs".into());
    }
    if reach.cloud_model && !allow_cloud_data {
        return Err("this server's data may not go to a cloud model".into());
    }
    Ok(())
}

/// The program of `server`, when it is the file the person trusted: its
/// SHA-256 is the entry's `trustedHash`. The answer never holds the command.
pub(super) fn resolve_trusted(server: &ExternalMcpServer) -> Result<PathBuf, String> {
    let id = &server.id;
    let Some(trusted) = server.trusted_hash.as_deref() else {
        return Err(format!("the external MCP server '{id}' has no trusted hash: its program was never trusted"));
    };
    let program = resolve(&server.command).map_err(|why| format!("the external MCP server '{id}': {why}"))?;
    let hash = hash_file(&program).map_err(|why| format!("the program of '{id}' is not readable: {why}"))?;
    if hash != trusted {
        return Err(format!("the program of '{id}' is not the one that was trusted: its SHA-256 differs"));
    }
    Ok(program)
}

/// A full path as it is; a bare name on `PATH`. A relative path with a
/// folder in it would depend on CamCraft's working folder, so it is refused.
fn resolve(command: &str) -> Result<PathBuf, String> {
    let path = Path::new(command);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    if command.contains(['/', '\\']) || path.components().count() != 1 {
        return Err("the command is a relative path; give a full path or a bare program name".into());
    }
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&dirs)
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| names(command).into_iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| "its program is not on PATH".into())
}

/// The file names that a bare command can have: on Windows also with each
/// ending of `PATHEXT`.
fn names(command: &str) -> Vec<String> {
    let mut out = vec![command.to_owned()];
    if cfg!(windows) {
        let endings = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        out.extend(endings.split(';').filter(|e| !e.is_empty()).map(|e| format!("{command}{e}")));
    }
    out
}

/// The SHA-256 of a file in lower-case hex, read in parts.
fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = camcraft_geometry::solidcraft::Sha256::new();
    let mut buf = vec![0u8; READ_CHUNK];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        match buf.get(..n) {
            Some([]) | None => break,
            Some(got) => hash.update(got),
        }
    }
    Ok(hash.finish_hex())
}
