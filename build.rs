use pipl::*;
#[path = "build_support/windows_pipl.rs"]
mod windows_pipl;
fn main() {
    for name in [
        "does_dialog",
        "with_premiere",
        "threaded_rendering",
        "catch_panics",
    ] {
        println!("cargo:rustc-check-cfg=cfg({name})");
    }
    println!("cargo:rustc-cfg=catch_panics");
    println!("cargo:rerun-if-env-changed=GLITCHTRACE_BUILD_SHA");
    println!(
        "cargo:rustc-env=GLITCHTRACE_BUILD_SHA={}",
        std::env::var("GLITCHTRACE_BUILD_SHA").unwrap_or_else(|_| "local".into())
    );
    let major: u32 = std::env::var("CARGO_PKG_VERSION_MAJOR")
        .unwrap()
        .parse()
        .unwrap();
    let minor: u32 = std::env::var("CARGO_PKG_VERSION_MINOR")
        .unwrap()
        .parse()
        .unwrap();
    let patch: u32 = std::env::var("CARGO_PKG_VERSION_PATCH")
        .unwrap()
        .parse()
        .unwrap();
    assert!(major > 0 && major <= 127 && minor <= 15 && patch <= 15);
    assert!(
        std::env::var("CARGO_PKG_VERSION_PRE")
            .unwrap_or_default()
            .is_empty()
    );
    let display = if minor == 0 && patch == 0 {
        format!("v{major}")
    } else if patch == 0 {
        format!("v{major}.{minor}")
    } else {
        format!("v{major}.{minor}.{patch}")
    };
    println!("cargo:rustc-env=GLITCHTRACE_DISPLAY_VERSION={display}");
    let properties = vec![
        Property::Kind(PIPLType::AEEffect),
        Property::Name("GlitchTrace"),
        Property::Category("Nasaat"),
        Property::CodeWin64X86("EffectMain"),
        Property::AE_PiPL_Version { major: 2, minor: 0 },
        Property::AE_Effect_Spec_Version {
            major: 13,
            minor: 28,
        },
        Property::AE_Effect_Version {
            version: major,
            subversion: minor,
            bugversion: patch,
            stage: Stage::Release,
            build: 0,
        },
        Property::AE_Effect_Info_Flags(0),
        // Detection depends on the whole image. Never advertise PixIndependent.
        Property::AE_Effect_Global_OutFlags(
            OutFlags::DeepColorAware
                | OutFlags::WideTimeInput
                | OutFlags::SendUpdateParamsUI
                | OutFlags::NonParamVary,
        ),
        // SmartFX has a complete CPU path; MFR and GPU remain disabled.
        Property::AE_Effect_Global_OutFlags_2(
            OutFlags2::SupportsSmartRender
                | OutFlags2::FloatColorAware
                | OutFlags2::ParamGroupStartCollapsedFlag
                | OutFlags2::AutomaticWideTimeInput
                | OutFlags2::SupportsQueryDynamicFlags,
        ),
        Property::AE_Effect_Match_Name("Nasaat GlitchTrace"),
        Property::AE_Reserved_Info(8),
        Property::AE_Effect_Support_URL("https://github.com/NasaatR/Glitch_Trace/issues"),
    ];
    println!("cargo:rerun-if-changed=build_support/windows_pipl.rs");
    println!("cargo:rerun-if-env-changed=GLITCHTRACE_WINDRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && (std::env::var("HOST").unwrap() != std::env::var("TARGET").unwrap()
            || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu"))
    {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let bytes = windows_pipl::encode(&properties);
        let pipl_path = out.join("GlitchTrace.pipl");
        std::fs::write(&pipl_path, bytes).unwrap();
        let pipl_rc_path = pipl_path.to_string_lossy().replace('\\', "/");
        let mut rc = format!("16000 PiPL \"{pipl_rc_path}\"\n");
        rc.push_str(&format!(
            r#"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 2
FILESUBTYPE 0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "CompanyName", "Nasaat\0"
   VALUE "FileDescription", "GlitchTrace {display}\0"
   VALUE "FileVersion", "{major}.{minor}.{patch}\0"
   VALUE "OriginalFilename", "GlitchTrace.aex\0"
   VALUE "ProductName", "GlitchTrace {display}\0"
   VALUE "ProductVersion", "{major}.{minor}.{patch}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
        ));
        std::fs::write(out.join("GlitchTrace.rc"), rc).unwrap();
        let object = out.join("GlitchTrace-resource.o");
        let default_windres = if std::env::var("HOST").unwrap() == std::env::var("TARGET").unwrap()
        {
            "windres"
        } else {
            "x86_64-w64-mingw32-windres"
        };
        let windres =
            std::env::var("GLITCHTRACE_WINDRES").unwrap_or_else(|_| default_windres.into());
        let status = std::process::Command::new(windres)
            .arg("-i")
            .arg(out.join("GlitchTrace.rc"))
            .arg("-o")
            .arg(&object)
            .args(["-O", "coff"])
            .status()
            .expect("Windows resource compiler unavailable; set GLITCHTRACE_WINDRES");
        assert!(status.success(), "Windows PiPL resource compilation failed");
        println!("cargo:rustc-link-arg-cdylib={}", object.display());
    }
    pipl::plugin_build(properties);
}
