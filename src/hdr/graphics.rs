use hdr_core::autohdr::{self, AutoHdr};
use hdr_win::{nvapi, registry};

pub fn auto_label(program: &str) -> &'static str {
    match registry::gpu_preferences(program)
        .as_deref()
        .and_then(autohdr::read)
    {
        Some(true) => "Windows Auto HDR · On",
        Some(false) => "Windows Auto HDR · Off",
        None => "Windows Auto HDR · System default",
    }
}

pub fn cycle_auto(program: &str) -> Result<(), String> {
    let previous = registry::gpu_preferences(program);
    let next = match previous.as_deref().and_then(autohdr::read) {
        None => AutoHdr::On,
        Some(true) => AutoHdr::Off,
        Some(false) => AutoHdr::Windows,
    };
    let updated = autohdr::edit(previous.as_deref(), next);
    registry::set_gpu_preferences(program, updated.as_deref()).map_err(|error| error.to_string())
}

pub fn rtx_label(program: &str) -> &'static str {
    let Some(session) = nvapi::Session::open() else {
        return "NVIDIA RTX HDR · Unavailable";
    };
    match session.rtx_hdr(program) {
        Ok(Some(1)) => "NVIDIA RTX HDR · On",
        Ok(Some(0)) => "NVIDIA RTX HDR · Off",
        Ok(_) => "NVIDIA RTX HDR · Driver default",
        Err(_) => "NVIDIA RTX HDR · Unavailable",
    }
}

pub fn cycle_rtx(program: &str) -> Result<(), String> {
    let mut session =
        nvapi::Session::open().ok_or("The NVIDIA driver settings are unavailable.")?;
    let previous = session
        .rtx_hdr(program)
        .map_err(|error| error.to_string())?;
    let next = match previous {
        Some(1) => Some(0),
        Some(0) => None,
        _ => Some(1),
    };
    let hash = hdr_win::hash::sha256_hex(program.as_bytes());
    session
        .set_rtx_hdr(program, &format!("RockyKit HDR {}", &hash[..12]), next)
        .map_err(|error| error.to_string())?;
    session.save().map_err(|error| error.to_string())
}
