use super::{
    Report, Row,
    audio::{Apartment, string},
    storage::bytes,
};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::{
    Win32::System::{Com::*, Variant::*, Wmi::*},
    core::{BSTR, HSTRING},
};
fn connect(locator: &IWbemLocator, ns: &str) -> Option<IWbemServices> {
    unsafe {
        let none = BSTR::default();
        let service = locator
            .ConnectServer(&BSTR::from(ns), &none, &none, &none, 0, &none, None)
            .ok()?;
        // Use local Windows authentication and the caller's identity for provider access.
        const WINNT: u32 = 10;
        CoSetProxyBlanket(
            &service,
            WINNT,
            0,
            windows::core::PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        Some(service)
    }
}
fn query(
    service: Option<&IWbemServices>,
    class: &str,
    fields: &[&str],
    stop: &AtomicBool,
) -> Vec<Vec<String>> {
    let mut rows = vec![];
    if stop.load(Ordering::Relaxed) {
        return rows;
    }
    let Some(service) = service else { return rows };
    unsafe {
        let stmt = format!("SELECT {} FROM {class}", fields.join(","));
        let Ok(list) = service.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(stmt.as_str()),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        ) else {
            return rows;
        };
        for _ in 0..32 {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let mut obj = [None];
            let mut count = 0;
            if list.Next(1500, &mut obj, &mut count).is_err() || count == 0 {
                break;
            }
            let Some(item) = obj[0].take() else { break };
            let values = fields
                .iter()
                .map(|field| {
                    let mut val = VARIANT::default();
                    if item
                        .Get(&HSTRING::from(*field), 0, &mut val, None, None)
                        .is_err()
                    {
                        return String::new();
                    }
                    let result = VariantToStringAlloc(&val)
                        .ok()
                        .and_then(string)
                        .unwrap_or_default();
                    let _ = VariantClear(&mut val);
                    result
                })
                .collect();
            rows.push(values)
        }
    }
    rows
}
fn health(design: u64, full: u64) -> Option<String> {
    if design == 0 || full == 0 {
        return None;
    }
    Some(format!("{:.1}%", 100. * full as f64 / design as f64))
}
pub(super) fn report(stop: &AtomicBool) -> Report {
    let _com = Apartment::open();
    let Ok(locator): windows::core::Result<IWbemLocator> =
        (unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) })
    else {
        return Report::message("Windows hardware information is unavailable.");
    };
    let mut rows = vec![];
    let mut push = |title: &str, detail: String, value: String| {
        rows.push(Row {
            title: title.into(),
            detail,
            value,
            ..Default::default()
        })
    };
    let Some(cim) = connect(&locator, r"ROOT\CIMV2") else {
        return Report::message("Windows hardware provider unavailable.");
    };
    let get = |class: &str, fields: &[&str]| query(Some(&cim), class, fields, stop);
    let size = |s: &str| s.parse().map(bytes).unwrap_or_default();
    for v in get(
        "Win32_OperatingSystem",
        &["Caption", "Version", "OSArchitecture"],
    ) {
        push("Windows", v[0].clone(), format!("{} · {}", v[1], v[2]))
    }
    for v in get(
        "Win32_ComputerSystem",
        &["Manufacturer", "Model", "TotalPhysicalMemory"],
    ) {
        push(
            "Computer",
            format!("{} {}", v[0], v[1]),
            format!("{} RAM", size(&v[2])),
        )
    }
    for v in get(
        "Win32_Processor",
        &["Name", "NumberOfCores", "NumberOfLogicalProcessors"],
    ) {
        push(
            "Processor",
            v[0].clone(),
            format!("{} cores · {} threads", v[1], v[2]),
        )
    }
    for v in get("Win32_VideoController", &["Name", "DriverVersion"]) {
        push("Graphics", v[0].clone(), v[1].clone())
    }
    for v in get("Win32_DiskDrive", &["Model", "Size"]) {
        push("Physical disk", v[0].clone(), size(&v[1]))
    }
    for v in get(
        "Win32_LogicalDisk",
        &["DeviceID", "Size", "FreeSpace", "DriveType"],
    ) {
        if v[3] == "3" {
            push(
                "Volume",
                format!("{} · {} total", v[0], size(&v[1])),
                format!("{} free", size(&v[2])),
            )
        }
    }
    let sensors = connect(&locator, r"ROOT\WMI");
    let sensor = |class: &str, fields: &[&str]| query(sensors.as_ref(), class, fields, stop);
    let mut reported = false;
    for v in sensor("MSAcpi_ThermalZoneTemperature", &["CurrentTemperature"]) {
        if let Ok(n) = v[0].parse::<u32>()
            && (2231..=4231).contains(&n)
        {
            push(
                "Thermal zone",
                "Firmware sensor".into(),
                format!("{:.1} °C", n as f64 * 0.1 - 273.15),
            );
            reported = true
        }
    }
    if !reported {
        push(
            "Thermal zone",
            "No readable ACPI temperature sensor".into(),
            "Unavailable".into(),
        )
    }
    let design = sensor("BatteryStaticData", &["InstanceName", "DesignedCapacity"]);
    let full = sensor(
        "BatteryFullChargedCapacity",
        &["InstanceName", "FullChargedCapacity"],
    );
    for v in get("Win32_Battery", &["Name", "EstimatedChargeRemaining"]) {
        push("Battery", v[0].clone(), format!("{}% charged", v[1]))
    }
    let mut found = false;
    for d in design {
        if let Some(f) = full.iter().find(|f| f[0] == d[0])
            && let Some(percent) = health(d[1].parse().unwrap_or(0), f[1].parse().unwrap_or(0))
        {
            push(
                "Battery health",
                "Full charge capacity / design capacity".into(),
                percent,
            );
            found = true
        }
    }
    if !found {
        push(
            "Battery health",
            "No matching capacity data".into(),
            "Unavailable".into(),
        )
    }
    Report {
        summary: "Hardware snapshot · refresh to read again".into(),
        rows,
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn requires_real_capacity() {
        assert_eq!(super::health(50000, 41000).unwrap(), "82.0%");
        assert!(super::health(0, 10).is_none());
    }
    #[test]
    #[ignore = "read-only Windows hardware inventory"]
    fn system_snapshot() {
        let report = super::report(&false.into());
        assert!(
            report
                .rows
                .iter()
                .any(|r| r.title == "Processor" && !r.detail.is_empty()),
            "{} · {} rows",
            report.summary,
            report.rows.len()
        );
        assert!(
            report
                .rows
                .iter()
                .any(|r| r.title == "Windows" && !r.detail.is_empty())
        );
    }
}
