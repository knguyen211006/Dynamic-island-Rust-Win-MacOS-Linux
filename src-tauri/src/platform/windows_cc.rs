//! Windows Control Center helpers.
//!
//! - Volume / mute / output listing: native CoreAudio COM (`IAudioEndpointVolume`, `IMMDeviceEnumerator`).
//! - Default output switching: `IPolicyConfig` (same API used by the Windows Sound panel); graceful `false` on failure.
//! - Battery: `GetSystemPowerStatus` (zero spawn).
//! - Brightness: dxva2 DDC/CI first, WMI (hidden PowerShell) fallback for laptop panels.
//! - Wi-Fi SSID / Bluetooth / WMI brightness: slow probes, ONLY called from the background loop.
//! - Caffeine: `SetThreadExecutionState` on a dedicated long-lived thread (state is per-thread).
//!
//! Every spawned process uses `CREATE_NO_WINDOW` (0x0800_0000) so no console window ever flashes.

use crate::models::{AudioOutputDevice, BluetoothDeviceInfo};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use windows::core::{HRESULT, PCWSTR};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    STGM_READ,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED,
    ES_SYSTEM_REQUIRED, SYSTEM_POWER_STATUS,
};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// RAII COM apartment guard (MTA). Balances `CoInitializeEx` only when it succeeded.
pub struct ComGuard {
    owns: bool,
}

impl ComGuard {
    pub fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self { owns: hr.is_ok() }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owns {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn device_enumerator() -> Option<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}

pub fn device_id(dev: &IMMDevice) -> Option<String> {
    unsafe {
        let pw = dev.GetId().ok()?;
        if pw.is_null() {
            return None;
        }
        let s = pw.to_string().ok();
        CoTaskMemFree(Some(pw.0 as *const _));
        s
    }
}

fn device_name(dev: &IMMDevice) -> String {
    unsafe {
        dev.OpenPropertyStore(STGM_READ)
            .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
            .map(|v| v.to_string())
            .unwrap_or_default()
    }
}

fn default_endpoint_volume() -> Option<IAudioEndpointVolume> {
    let en = device_enumerator()?;
    unsafe {
        let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

/// Returns (volume 0..100, muted) of the default playback endpoint.
pub fn get_volume() -> Option<(u8, bool)> {
    let _com = ComGuard::new();
    let ep = default_endpoint_volume()?;
    unsafe {
        let level = ep.GetMasterVolumeLevelScalar().ok()?;
        let muted = ep.GetMute().map(|m| m.as_bool()).unwrap_or(false);
        Some(((level.clamp(0.0, 1.0) * 100.0).round() as u8, muted))
    }
}

pub fn set_volume(percent: u8) -> bool {
    let _com = ComGuard::new();
    let Some(ep) = default_endpoint_volume() else { return false };
    let level = (percent.min(100) as f32) / 100.0;
    unsafe {
        let ok = ep.SetMasterVolumeLevelScalar(level, std::ptr::null()).is_ok();
        // Raising the slider above 0 implicitly un-mutes, matching OS behaviour.
        if ok && percent > 0 {
            let _ = ep.SetMute(false, std::ptr::null());
        }
        ok
    }
}

/// Toggles master mute. Returns the NEW muted state.
pub fn toggle_mute() -> Option<bool> {
    let _com = ComGuard::new();
    let ep = default_endpoint_volume()?;
    unsafe {
        let cur = ep.GetMute().ok()?.as_bool();
        ep.SetMute(!cur, std::ptr::null()).ok()?;
        Some(!cur)
    }
}

pub fn list_audio_outputs() -> Vec<AudioOutputDevice> {
    let _com = ComGuard::new();
    let Some(en) = device_enumerator() else { return Vec::new() };
    let mut out = Vec::new();
    unsafe {
        let default_id = en
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()
            .and_then(|d| device_id(&d))
            .unwrap_or_default();
        let Ok(coll) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return out };
        let count = coll.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(dev) = coll.Item(i) else { continue };
            let Some(id) = device_id(&dev) else { continue };
            let mut name = device_name(&dev);
            if name.trim().is_empty() {
                name = "Audio Output".into();
            }
            out.push(AudioOutputDevice { is_default: id == default_id, id, name });
        }
    }
    out
}

/// Undocumented-but-stable `IPolicyConfig` (Win7..Win11) used by the Sound control panel.
/// Only the vtable slot order matters for the unused methods.
#[allow(dead_code, non_snake_case, clippy::upper_case_acronyms)]
mod policy {
    use std::ffi::c_void;
    use windows::core::{IUnknown, IUnknown_Vtbl, HRESULT, PCWSTR};
    use windows::Win32::Media::Audio::ERole;

    #[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self, id: PCWSTR, fmt: *mut *mut c_void) -> HRESULT;
        fn GetDeviceFormat(&self, id: PCWSTR, default: i32, fmt: *mut *mut c_void) -> HRESULT;
        fn ResetDeviceFormat(&self, id: PCWSTR) -> HRESULT;
        fn SetDeviceFormat(&self, id: PCWSTR, fmt: *mut c_void, mix: *mut c_void) -> HRESULT;
        fn GetProcessingPeriod(&self, id: PCWSTR, default: i32, a: *mut i64, b: *mut i64) -> HRESULT;
        fn SetProcessingPeriod(&self, id: PCWSTR, a: *mut i64) -> HRESULT;
        fn GetShareMode(&self, id: PCWSTR, mode: *mut c_void) -> HRESULT;
        fn SetShareMode(&self, id: PCWSTR, mode: *mut c_void) -> HRESULT;
        fn GetPropertyValue(&self, id: PCWSTR, fx: i32, key: *const c_void, v: *mut c_void) -> HRESULT;
        fn SetPropertyValue(&self, id: PCWSTR, fx: i32, key: *const c_void, v: *mut c_void) -> HRESULT;
        fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
        fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
    }

    pub const CLSID_POLICY_CONFIG_CLIENT: windows::core::GUID =
        windows::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    pub unsafe fn set_default_endpoint(pc: &IPolicyConfig, id: PCWSTR, role: ERole) -> HRESULT {
        pc.SetDefaultEndpoint(id, role)
    }
}

pub fn set_audio_output(id: &str) -> bool {
    if id.trim().is_empty() {
        return false;
    }
    let _com = ComGuard::new();
    // Validate the id refers to an active render endpoint before touching policy config.
    let valid = list_audio_outputs_inner().iter().any(|d| d == id);
    if !valid {
        return false;
    }
    let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let pc: windows::core::Result<policy::IPolicyConfig> =
            CoCreateInstance(&policy::CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL);
        let Ok(pc) = pc else { return false };
        let mut ok = true;
        for role in [eConsole, eMultimedia, eCommunications] {
            let hr: HRESULT = policy::set_default_endpoint(&pc, PCWSTR(wide.as_ptr()), role);
            ok &= hr.is_ok();
        }
        ok
    }
}

fn list_audio_outputs_inner() -> Vec<String> {
    let Some(en) = device_enumerator() else { return Vec::new() };
    let mut ids = Vec::new();
    unsafe {
        let Ok(coll) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return ids };
        for i in 0..coll.GetCount().unwrap_or(0) {
            if let Some(id) = coll.Item(i).ok().and_then(|d| device_id(&d)) {
                ids.push(id);
            }
        }
    }
    ids
}

/// Returns (battery percent, charging). `None` percent on desktops without a battery.
pub fn get_battery() -> (Option<u8>, bool) {
    let mut st = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut st) }.is_err() {
        return (None, false);
    }
    // BatteryFlag 128 = no system battery, 255 = unknown.
    let has_battery = st.BatteryFlag != 128 && st.BatteryFlag != 255 && st.BatteryLifePercent <= 100;
    let pct = if has_battery { Some(st.BatteryLifePercent) } else { None };
    let charging = has_battery && (st.ACLineStatus == 1 || (st.BatteryFlag & 8) != 0);
    (pct, charging)
}

// ===== Brightness =====
fn with_primary_physical_monitors<R>(f: impl FnOnce(&[PHYSICAL_MONITOR]) -> Option<R>) -> Option<R> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count: u32 = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).ok()?;
        if count == 0 || count > 8 {
            return None;
        }
        let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
        GetPhysicalMonitorsFromHMONITOR(hmon, &mut mons).ok()?;
        let res = f(&mons);
        let _ = DestroyPhysicalMonitors(&mons);
        res
    }
}

/// DDC/CI brightness (external monitors). `None` if unsupported.
pub fn get_brightness_ddc() -> Option<u8> {
    with_primary_physical_monitors(|mons| unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(mons[0].hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0 && max > min {
            Some((((cur.saturating_sub(min)) as f32 / (max - min) as f32) * 100.0).round() as u8)
        } else {
            None
        }
    })
}

fn set_brightness_ddc(percent: u8) -> bool {
    with_primary_physical_monitors(|mons| unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(mons[0].hPhysicalMonitor, &mut min, &mut cur, &mut max) == 0 || max <= min {
            return None;
        }
        let target = min + ((max - min) as f32 * percent.min(100) as f32 / 100.0).round() as u32;
        let mut ok = false;
        for m in mons {
            ok |= SetMonitorBrightness(m.hPhysicalMonitor, target) != 0;
        }
        Some(ok)
    })
    .unwrap_or(false)
}

fn hidden_powershell(script: &str) -> Option<String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn set_brightness(percent: u8) -> bool {
    let p = percent.min(100);
    if set_brightness_ddc(p) {
        return true;
    }
    let script = format!(
        "$ErrorActionPreference='SilentlyContinue'; $m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods; if ($m) {{ $m | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=0;Brightness=[byte]{p}}} | Out-Null; 'OK' }}"
    );
    hidden_powershell(&script).map(|s| s.contains("OK")).unwrap_or(false)
}

// ===== Slow probes (background loop only) =====
pub fn probe_wifi() -> (bool, String) {
    let Ok(out) = Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return (false, String::new());
    };
    let ssid = parse_netsh_ssid(&String::from_utf8_lossy(&out.stdout));
    (!ssid.is_empty(), ssid)
}

pub fn parse_netsh_ssid(text: &str) -> String {
    for line in text.lines() {
        let t = line.trim();
        if let Some((k, v)) = t.split_once(':') {
            if k.trim().eq_ignore_ascii_case("SSID") {
                return v.trim().to_string();
            }
        }
    }
    String::new()
}

/// One hidden PowerShell pass: Bluetooth radio + paired BT devices (connected flag, battery
/// `DEVPKEY_Bluetooth_Battery`) + WMI laptop brightness. Returns (bt_enabled, devices, wmi_brightness).
pub fn probe_bluetooth_and_brightness() -> (bool, Vec<BluetoothDeviceInfo>, Option<u8>) {
    const SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$bk='{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2'
$ck='{83DA6326-97A6-4088-9453-A1923F573B29} 15'
$radio=@(Get-PnpDevice -Class Bluetooth -PresentOnly | Where-Object { $_.InstanceId -notmatch '^(BTHENUM|BTHLE|BTHLEDEVICE|BTHHFENUM)\\' -and $_.Status -eq 'OK' }).Count -gt 0
"RADIO|$radio"
$all=@(Get-PnpDevice | Where-Object { $_.InstanceId -match '^(BTHENUM|BTHHFENUM|BTHLE)\\' })
foreach($d in $all){ "D|$($d.InstanceId)|$($d.FriendlyName)" }
if($all.Count -gt 0){ foreach($p in @(Get-PnpDeviceProperty -InstanceId $all.InstanceId -KeyName $bk,$ck)){ if($null -ne $p.Data){ "P|$($p.InstanceId)|$($p.KeyName)|$($p.Data)" } } }
$b=Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1
if($b){ "BR|$($b.CurrentBrightness)" }"#;
    let Some(text) = hidden_powershell(SCRIPT) else { return (false, Vec::new(), None) };
    let (enabled, devices, br) = parse_bt_probe(&text);
    (enabled, devices, br)
}

const AUDIO_UUIDS: [&str; 5] = ["0000110B", "0000110D", "0000111E", "00001108", "0000110A"];

fn extract_mac(instance_id: &str) -> Option<String> {
    // Find a 12-hex-digit run delimited by non-hex chars (BT address).
    let bytes: Vec<char> = instance_id.chars().collect();
    let mut i = 0;
    let mut found = None;
    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i - start == 12 {
                let cand: String = bytes[start..i].iter().collect();
                // Skip all-zero placeholders.
                if cand.chars().any(|c| c != '0') {
                    found = Some(cand.to_uppercase());
                }
            }
        } else {
            i += 1;
        }
    }
    found
}

fn strip_profile_suffix(name: &str) -> String {
    let mut n = name.trim().to_string();
    for suf in [" Hands-Free AG Audio", " Hands-Free AG", " Hands-Free", " Stereo", " Avrcp Transport", " Headset"] {
        if let Some(stripped) = n.strip_suffix(suf) {
            n = stripped.trim().to_string();
        }
    }
    n
}

pub fn parse_bt_probe(text: &str) -> (bool, Vec<BluetoothDeviceInfo>, Option<u8>) {
    use std::collections::HashMap;
    let mut radio = false;
    let mut brightness = None;
    let mut names: HashMap<String, String> = HashMap::new(); // instance -> friendly
    let mut props: HashMap<(String, bool), String> = HashMap::new(); // (instance, is_battery) -> data
    for line in text.lines() {
        let line = line.trim();
        let parts: Vec<&str> = line.splitn(4, '|').collect();
        match parts.first().copied() {
            Some("RADIO") => radio = parts.get(1).map(|v| v.eq_ignore_ascii_case("true")).unwrap_or(false),
            Some("BR") => brightness = parts.get(1).and_then(|v| v.trim().parse::<u8>().ok()).map(|v| v.min(100)),
            Some("D") if parts.len() >= 3 => {
                names.insert(parts[1].to_uppercase(), parts[2..].join("|").trim().to_string());
            }
            Some("P") if parts.len() == 4 => {
                let is_batt = parts[2].starts_with("{104EA319");
                props.insert((parts[1].to_uppercase(), is_batt), parts[3].trim().to_string());
            }
            _ => {}
        }
    }

    // Primary device nodes: BTHENUM\DEV_<mac> and BTHLE\DEV_<mac>.
    let mut devices: Vec<BluetoothDeviceInfo> = Vec::new();
    let mut keys: Vec<&String> = names.keys().collect();
    keys.sort();
    for inst in keys {
        let is_primary = inst.starts_with("BTHENUM\\DEV_") || inst.starts_with("BTHLE\\DEV_");
        if !is_primary {
            continue;
        }
        let Some(mac) = extract_mac(inst) else { continue };
        if devices.iter().any(|d| d.id == mac) {
            continue;
        }
        let name = names.get(inst).cloned().unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let base = strip_profile_suffix(&name).to_lowercase();
        let related = |other: &String| -> bool {
            extract_mac(other).as_deref() == Some(mac.as_str())
                || (other.starts_with("BTHHFENUM\\")
                    && names.get(other).map(|n| strip_profile_suffix(n).to_lowercase() == base).unwrap_or(false))
        };
        let connected = names
            .keys()
            .filter(|o| related(o))
            .any(|o| props.get(&(o.clone(), false)).map(|v| v.eq_ignore_ascii_case("true")).unwrap_or(false));
        let battery = names
            .keys()
            .filter(|o| related(o))
            .filter_map(|o| props.get(&(o.clone(), true)).and_then(|v| v.parse::<u8>().ok()))
            .max()
            .map(|b| b.min(100));
        let lname = name.to_lowercase();
        let is_audio = names.keys().filter(|o| related(o)).any(|o| {
            o.starts_with("BTHHFENUM\\") || AUDIO_UUIDS.iter().any(|u| o.contains(&format!("{{{u}")))
        }) || ["headphone", "headset", "buds", "airpods", "speaker", "earbud", "wh-", "wf-", "jbl", "soundcore"]
            .iter()
            .any(|k| lname.contains(k));
        devices.push(BluetoothDeviceInfo { id: mac, name, connected, battery_percent: battery, is_audio });
    }
    devices.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
    (radio, devices, brightness)
}

// ===== Caffeine (dedicated thread: SetThreadExecutionState is per-thread) =====
static CAFFEINE_TX: OnceLock<Mutex<Sender<bool>>> = OnceLock::new();

pub fn set_caffeine(enable: bool) -> bool {
    let tx = CAFFEINE_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<bool>();
        let _ = std::thread::Builder::new()
            .name("axiom-caffeine".into())
            .spawn(move || {
                while let Ok(on) = rx.recv() {
                    unsafe {
                        if on {
                            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
                        } else {
                            SetThreadExecutionState(ES_CONTINUOUS);
                        }
                    }
                }
            });
        Mutex::new(tx)
    });
    tx.lock().map(|t| t.send(enable).is_ok()).unwrap_or(false)
}

pub fn open_settings_uri(section: &str) -> &'static str {
    match section {
        "wifi" | "network" => "ms-settings:network-wifi",
        "bluetooth" => "ms-settings:bluetooth",
        "sound" | "audio" => "ms-settings:sound",
        "display" | "brightness" => "ms-settings:display",
        "battery" | "power" => "ms-settings:batterysaver",
        _ => "ms-settings:",
    }
}

/// Opens a file / folder / URL / ms-settings URI with the shell, no console window.
pub fn shell_open(target: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    (h.0 as isize) > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netsh_ssid_parsing_ignores_bssid() {
        let txt = "    Name                   : Wi-Fi\r\n    State                  : connected\r\n    SSID                   : Axiom Home 5G\r\n    BSSID                  : aa:bb:cc:dd:ee:ff\r\n";
        assert_eq!(parse_netsh_ssid(txt), "Axiom Home 5G");
        assert_eq!(parse_netsh_ssid("There is no wireless interface"), "");
    }

    #[test]
    fn bt_probe_parsing_groups_by_mac() {
        let txt = "RADIO|True\n\
D|BTHENUM\\DEV_A0B1C2D3E4F5\\7&1&0&BLUETOOTHDEVICE_A0B1C2D3E4F5|WH-1000XM4\n\
D|BTHENUM\\{0000110B-0000-1000-8000-00805F9B34FB}_LOCALMFG&0002\\7&2&0&A0B1C2D3E4F5_C00000000|WH-1000XM4 Stereo\n\
D|BTHLE\\DEV_112233445566\\8&3&0&112233445566|MX Keys\n\
P|BTHENUM\\DEV_A0B1C2D3E4F5\\7&1&0&BLUETOOTHDEVICE_A0B1C2D3E4F5|{83DA6326-97A6-4088-9453-A1923F573B29} 15|True\n\
P|BTHENUM\\{0000110B-0000-1000-8000-00805F9B34FB}_LOCALMFG&0002\\7&2&0&A0B1C2D3E4F5_C00000000|{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2|80\n\
BR|65\n";
        let (radio, devs, br) = parse_bt_probe(txt);
        assert!(radio);
        assert_eq!(br, Some(65));
        assert_eq!(devs.len(), 2);
        let wh = devs.iter().find(|d| d.name == "WH-1000XM4").unwrap();
        assert!(wh.connected && wh.is_audio);
        assert_eq!(wh.battery_percent, Some(80));
        let kb = devs.iter().find(|d| d.name == "MX Keys").unwrap();
        assert!(!kb.connected && !kb.is_audio);
    }
}
