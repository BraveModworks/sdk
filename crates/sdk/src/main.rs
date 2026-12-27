use bms_sdk::{
    inspect_file, load_directory,
    project::{create_project, ProjectSpec},
    replay_file, verify_file, write_package, MockHost, PreviewPolicy,
};
use std::{env, path::Path, process::ExitCode};

mod policy_inspection;

fn run(args: &[std::ffi::OsString]) -> Result<(), String> {
    if let [command, input] = args {
        if let Some(kind) = policy_inspection::Kind::parse(command) {
            println!("{}", policy_inspection::inspect(kind, Path::new(input))?);
            return Ok(());
        }
    }
    match args {
        [command, kind, dir, repository, name, license] if command == "init" => {
            init_project(kind, dir, repository, name, license)
        }
        [command, input] if command == "repository-id" => {
            let repository = resolve_repository(input)?;
            println!("{}", serde_json::to_string(&repository.identity()).map_err(|e| e.to_string())?);
            Ok(())
        }
        [command, input] if command == "settings-lint" => {
            let schema = bms_sdk::form_settings::read_form_schema(Path::new(input))
                .map_err(|e| e.to_string())?;
            println!("Valid grouped authoring settings: {} fields (offline only)", schema.field_count());
            Ok(())
        }
        [command, dir] if command == "lint" => {
            let package = load_directory(Path::new(dir)).map_err(|e| e.to_string())?;
            println!("Valid offline manifest: {}", package.id());
            let platforms: Vec<_> = package.platforms().iter().map(|p| p.id()).collect();
            println!("One package for: {}", platforms.join(", "));
            for note in package.portability_notes() {
                println!("Note: {note}");
            }
            Ok(())
        }
        [command, dir, output] if command == "pack" => {
            write_package(Path::new(dir), Path::new(output)).map_err(|e| e.to_string())?;
            println!("Created unsigned developer bundle; not installable or trusted.");
            Ok(())
        }
        [command, input] if command == "verify" => {
            let package = verify_file(Path::new(input)).map_err(|e| e.to_string())?;
            println!("Valid unsigned developer bundle: {} (no signature or activation authority)", package.id());
            Ok(())
        }
        [command, input] if command == "inspect" => {
            let (package, sha256) = inspect_file(Path::new(input)).map_err(|e| e.to_string())?;
            println!("{}", serde_json::json!({
                "schema_version": 1,
                "id": package.id(),
                "version": package.version().to_string(),
                "sha256": sha256,
                "platforms": package.platforms(),
                "signature_verified": false,
                "activation_authorized": false,
            }));
            Ok(())
        }
        [command, flag, host, dir, scenario, fixture]
            if command == "test" && flag == "--host" && host == "mock" && scenario == "--scenario" =>
        {
            let package = load_directory(Path::new(dir)).map_err(|e| e.to_string())?;
            let steps = replay_file(&package, Path::new(fixture)).map_err(|e| e.to_string())?;
            println!("Replayed {steps} mock steps; stock state restored.");
            Ok(())
        }
        [command, flag, host, dirs @ ..]
            if command == "test" && flag == "--host" && host == "mock" && !dirs.is_empty() =>
        {
            test_mock(dirs)
        }
        _ => Err(
            "Usage: bms init <template> <new-directory> <repository-url|owner/repo> <name> <license> | bms repository-id <repository-url|owner/repo> | bms lint <directory> | bms settings-lint <schema.json> | bms test --host mock <directory> [directory ...] | bms test --host mock <directory> --scenario <fixture.json> | bms pack <directory> <new-output.bmsdev> | bms verify <bundle.bmsdev> | bms inspect <bundle.bmsdev> | bms <chooser-policy|toolbar-policy|theme-policy|commands-policy|sidebar-policy|gestures-policy|tab-actions-policy|auto-hide-policy|split-view-policy> <bundle.bmsdev>".into(),
        ),
    }
}

fn resolve_repository(
    input: &std::ffi::OsStr,
) -> Result<bms_sdk::github_repository::ResolvedRepository, String> {
    let input = input.to_str().ok_or("expected UTF-8 repository")?;
    bms_sdk::github_repository::resolve(input).map_err(|e| e.to_string())
}

fn init_project(
    kind: &std::ffi::OsStr,
    dir: &std::ffi::OsStr,
    repository: &std::ffi::OsStr,
    name: &std::ffi::OsStr,
    license: &std::ffi::OsStr,
) -> Result<(), String> {
    fn text(value: &std::ffi::OsStr) -> Result<&str, String> {
        value
            .to_str()
            .ok_or_else(|| "expected UTF-8 project metadata".into())
    }
    let kind = text(kind)?
        .parse::<bms_sdk::project::ProjectKind>()
        .map_err(|e| e.to_string())?;
    let resolved = resolve_repository(repository)?;
    let spec = ProjectSpec::for_repository(
        kind,
        &resolved,
        text(name)?.into(),
        "0.1.0".into(),
        text(license)?.into(),
    );
    let root = env::current_dir()
        .map_err(|_| "cannot resolve current directory")?
        .join(dir);
    let package = create_project(&root, &spec).map_err(|e| e.to_string())?;
    println!("Created local author project: {} (unsigned)", package.id());
    Ok(())
}

fn describe(policy: &PreviewPolicy) -> String {
    match policy {
        PreviewPolicy::FileChooser(_) => "host file chooser policy only".into(),
        PreviewPolicy::Toolbar(policy) => format!(
            "toolbar gap={} padding={}",
            policy.button_gap_px, policy.horizontal_padding_px
        ),
        PreviewPolicy::Theme(_) => "host theme policy only".into(),
        PreviewPolicy::Commands(policy) => {
            format!("{} host command buttons", policy.buttons.len())
        }
        PreviewPolicy::Sidebar(policy) => {
            format!("{} sidebar blocks; panel closed", policy.blocks.len())
        }
        PreviewPolicy::Gestures(policy) => format!(
            "{} strokes; rocker={} wheel={}",
            policy.strokes.len(),
            policy.rocker.is_some(),
            policy.wheel.is_some()
        ),
        PreviewPolicy::TabActions(policy) => format!(
            "tab double-click={} wheel={}",
            policy.double_click.is_some(),
            policy.wheel.is_some()
        ),
        PreviewPolicy::AutoHide(policy) => format!(
            "{} auto-hide regions; bars start visible",
            policy.regions.len()
        ),
        PreviewPolicy::SplitView(policy) => {
            format!("split view for up to {} tabs", policy.max_tabs)
        }
    }
}

fn test_mock(dirs: &[std::ffi::OsString]) -> Result<(), String> {
    let mut mock = MockHost::default();
    let mut active = None;
    for dir in dirs {
        let package = load_directory(Path::new(dir)).map_err(|e| e.to_string())?;
        let id = package.id().to_owned();
        let layout = package.layout();
        let policy = package.default_policy();
        mock.enable(package).map_err(|e| e.to_string())?;
        if mock.layout() != layout
            || mock.preview_policy(false, false) != policy
            || mock.preview_policy(true, false).is_some()
            || mock.visible_sidebar(false).is_some()
        {
            return Err("mock policy mismatch".into());
        }
        let summary = policy.as_ref().map_or_else(
            || format!("height={} gap={}", layout.tab_height_px, layout.tab_gap_px),
            describe,
        );
        println!("Mock enabled {id}: {summary}");
        active = Some(id);
    }
    mock.disable(&active.ok_or("no mod")?)
        .map_err(|e| e.to_string())?;
    if !mock.is_stock() {
        return Err("mock stock fallback mismatch".into());
    }
    println!("Mock stock fallback restored; no browser launched.");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
