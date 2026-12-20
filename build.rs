use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn find_sdk_tool(env_var: &str, exe_name: &str) -> Option<PathBuf> {
    if let Ok(path) = env::var(env_var) {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(output) = Command::new("where.exe").arg(exe_name).output()
        && output.status.success()
    {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let p = PathBuf::from(line.trim());
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits) {
        let rel = format!(r"x64\{exe_name}");
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path().join(&rel)))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        return versions.pop();
    }
    None
}

fn compile_shader(fxc: &Path, src: &Path, out: &Path, entry: &str, profile: &str) {
    let status = Command::new(fxc)
        .args(["/nologo", "/O3", "/T", profile, "/E", entry, "/Fo"])
        .arg(out)
        .arg(src)
        .status()
        .expect("run fxc.exe");
    assert!(
        status.success(),
        "fxc.exe failed compiling {entry} ({profile}) with status {status}"
    );
}

fn parse_version(v: &str) -> (u32, u32, u32, u32) {
    let core = v.split(['-', '+']).next().unwrap_or(v);
    let mut parts = core.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/blackhole.hlsl");
    println!("cargo:rerun-if-changed=assets/icons/event-horizon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Precompile HLSL shaders at build time to avoid loading d3dcompiler_47.dll (4.5 MiB) at runtime.
    let fxc = find_sdk_tool("FXC_PATH", "fxc.exe")
        .expect("Windows SDK fxc.exe not found; required to precompile HLSL shaders.");
    let hlsl = manifest_dir.join("src/blackhole.hlsl");
    compile_shader(
        &fxc,
        &hlsl,
        &out_dir.join("blackhole_vs.cso"),
        "vs",
        "vs_5_0",
    );
    compile_shader(
        &fxc,
        &hlsl,
        &out_dir.join("blackhole_ps.cso"),
        "ps",
        "ps_5_0",
    );

    let icon = manifest_dir.join("assets/icons/event-horizon.ico");
    if !icon.is_file() {
        println!("cargo:warning=Missing icon file at {}", icon.display());
        return;
    }

    let Some(rc) = find_sdk_tool("RC_PATH", "rc.exe") else {
        println!(
            "cargo:warning=Windows SDK rc.exe not found; skipping embedded icon/version resources."
        );
        return;
    };

    let pkg_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let (maj, min, pat, bld) = parse_version(&pkg_version);
    let file_ver_comma = format!("{maj},{min},{pat},{bld}");
    let file_ver_str = format!("{maj}.{min}.{pat}.{bld}");

    let manifest_path = out_dir.join("event_horizon.manifest");
    let manifest_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="{file_ver_str}" processorArchitecture="*" name="altairflyy.EventHorizon" type="win32"/>
  <description>Event Horizon - Living Black Hole Recycle Bin</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#
    );
    fs::write(&manifest_path, manifest_xml).expect("write manifest");

    let icon_escaped = icon.to_string_lossy().replace('\\', "/");
    let manifest_escaped = manifest_path.to_string_lossy().replace('\\', "/");
    let rc_path = out_dir.join("event_horizon.rc");
    let rc_script = format!(
        r#"1 ICON "{icon_escaped}"
1 24 "{manifest_escaped}"

1 VERSIONINFO
FILEVERSION {file_ver_comma}
PRODUCTVERSION {file_ver_comma}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "altairflyy\0"
            VALUE "FileDescription", "Turn your Recycle Bin into a living black hole.\0"
            VALUE "FileVersion", "{pkg_version}\0"
            VALUE "InternalName", "EventHorizon\0"
            VALUE "LegalCopyright", "Copyright (c) 2026 altairflyy (MIT License)\0"
            VALUE "OriginalFilename", "EventHorizon.exe\0"
            VALUE "ProductName", "Event Horizon\0"
            VALUE "ProductVersion", "{pkg_version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );
    fs::write(&rc_path, rc_script).expect("write rc");

    let res_path = out_dir.join("event_horizon.res");
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .expect("run rc.exe");
    assert!(status.success(), "rc.exe failed with status {status}");

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
