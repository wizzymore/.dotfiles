use clap::Parser;
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::{
    fmt::{self, Debug},
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

const DEFAULT_CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/dotconfig.ron");

#[derive(Debug, Deserialize, Serialize)]
enum OsOrString {
    /// Per-platform destinations; an omitted or empty one skips that platform.
    Os {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        macos: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        linux: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        windows: String,
    },
    String(String),
}

impl fmt::Display for OsOrString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OsOrString::Os {
                macos,
                linux,
                windows,
            } => {
                write!(
                    f,
                    "macOS: {}, Linux: {}, Windows: {}",
                    macos, linux, windows
                )
            }
            OsOrString::String(val) => write!(f, "{}", val),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct Location {
    from: String,
    to: OsOrString,
}

fn yes() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

#[derive(Debug, Deserialize, Serialize)]
enum Dependency {
    Cargo {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        git: Option<String>,
        #[serde(default = "yes", skip_serializing_if = "is_true")]
        windows: bool,
    },
    Bash {
        name: String,
        command: String,
        check: Check,
    },
    /// A Windows package installed with winget; skipped on other platforms.
    Winget {
        name: String,
        /// The exact winget package identifier, such as `ZedIndustries.Zed`.
        id: String,
    },
}

/// How a shell dependency decides whether it is already installed. Exactly
/// one target is named, so a dependency cannot be skipped by accident.
#[derive(Debug, Deserialize, Serialize)]
enum Check {
    /// A program that is already on PATH.
    Binary(String),
    /// A path, with supported placeholders, that already exists.
    Directory(String),
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DotConfig {
    symlinks: Vec<Location>,
    copies: Vec<Location>,
    /// Font directories, copied like `copies` and registered for the user on Windows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fonts: Vec<Location>,
    dependencies: Vec<Dependency>,
    /// Programs run after dependencies are installed, such as `git config`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    commands: Vec<ProgramCommand>,
}

/// A program run directly with its arguments, without a shell.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename = "Command")]
struct ProgramCommand {
    program: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    args: Vec<String>,
}

/// Run each configured command in order and return how many failed.
fn run_commands(commands: Vec<ProgramCommand>, dry_run: bool) -> usize {
    let mut failures = 0;
    for command in commands {
        if let Err(e) = run_command(Command::new(&command.program).args(&command.args), dry_run) {
            error(format!("{}: {e}", command.program));
            failures += 1;
        }
    }
    failures
}

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Install configured dotfiles and dependencies",
    after_help = "Existing configurations are backed up beside their destinations."
)]
struct Args {
    /// Load configuration from this RON file (defaults to the build repository).
    #[arg(long, value_name = "PATH", default_value = DEFAULT_CONFIG)]
    config: PathBuf,

    /// Preview actions without installing dependencies or changing files.
    #[arg(long, global = true)]
    dry_run: bool,

    /// Set by the Windows self-elevation relaunch: the log the original terminal streams.
    #[arg(long, global = true, hide = true, value_name = "PATH")]
    elevated_log: Option<PathBuf>,

    /// Run a specific operation instead of installing the full configuration.
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, clap::Subcommand)]
enum Commands {
    /// Move a local directory or file into links/ and link it back to its original path.
    Link {
        /// Directory or file to move and link.
        path: PathBuf,
    },
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn format_location(loc: &Location) -> Result<String> {
    let s = match &loc.to {
        OsOrString::String(s) => s.clone(),
        #[cfg(target_os = "macos")]
        OsOrString::Os { macos, .. } => macos.clone(),
        #[cfg(target_os = "linux")]
        OsOrString::Os { linux, .. } => linux.clone(),
        #[cfg(target_os = "windows")]
        OsOrString::Os { windows, .. } => windows.clone(),
    };
    format_path(s)
}

fn format_path(mut s: String) -> Result<String> {
    type DirectoryResolver = fn() -> Option<PathBuf>;
    let tokens: [(&str, DirectoryResolver); 6] = [
        ("%HOME%", dirs::home_dir),
        ("%UNIX_CONFIG%", || {
            dirs::home_dir().map(|p| p.join(".config"))
        }),
        ("%CONFIG%", dirs::config_local_dir),
        ("%DATA%", dirs::data_dir),
        ("%DATA_LOCAL%", dirs::data_local_dir),
        ("%DOCUMENTS%", dirs::document_dir),
    ];
    for (token, resolve) in tokens {
        if s.contains(token) {
            let path = resolve().ok_or_else(|| format!("Could not resolve {token}"))?;
            s = s.replace(token, &path.to_string_lossy());
        }
    }
    if s.contains('%') {
        return Err(format!("Unresolved placeholder in {s}").into());
    }
    Ok(s)
}

fn info<T>(s: T)
where
    T: AsRef<str>,
{
    println!("{}\t{}", " INFO ".bright_green().bold(), s.as_ref())
}

fn error<T>(s: T)
where
    T: AsRef<str>,
{
    eprintln!("{}\t{}", " ERROR ".bright_red().bold(), s.as_ref())
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot inspect {}: {e}", path.display()).into()),
    }
}

fn backup_path(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().ok_or("Cannot back up a filesystem root")?;
    for index in 1.. {
        let mut backup_name = name.to_os_string();
        backup_name.push(format!(".dotconfig-backup.{index}"));
        let candidate = path.with_file_name(backup_name);
        if metadata(&candidate)?.is_none() {
            return Ok(candidate);
        }
    }
    unreachable!()
}

fn backup(path: &Path, dry_run: bool) -> Result<Option<PathBuf>> {
    if metadata(path)?.is_none() {
        return Ok(None);
    }
    let target = backup_path(path)?;
    info(format!(
        "{} {} -> {}",
        if dry_run {
            "Would back up"
        } else {
            "Backing up"
        },
        path.display(),
        target.display()
    ));
    if !dry_run {
        fs::rename(path, &target)?;
    }
    Ok(Some(target))
}

fn create_symlink(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(from, to)
    }
    #[cfg(windows)]
    {
        if fs::metadata(from)?.is_dir() {
            std::os::windows::fs::symlink_dir(from, to)
        } else {
            std::os::windows::fs::symlink_file(from, to)
        }
    }
}

fn dot_link(from: &Path, to: &Path, dry_run: bool) -> Result<()> {
    fs::metadata(from).map_err(|e| format!("Cannot read source {}: {e}", from.display()))?;
    if let Some(meta) = metadata(to)?
        && meta.is_symlink()
    {
        let target = fs::read_link(to)?;
        let resolved = if target.is_absolute() {
            target
        } else {
            to.parent().unwrap().join(target)
        };
        if fs::canonicalize(resolved).ok() == Some(fs::canonicalize(from)?) {
            info(format!("Already linked {}", to.display()));
            return Ok(());
        }
    }
    let saved = backup(to, dry_run)?;
    info(format!(
        "{} {} -> {}",
        if dry_run { "Would link" } else { "Linking" },
        to.display(),
        from.display()
    ));
    if dry_run {
        return Ok(());
    }
    let result = (|| -> std::io::Result<()> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        create_symlink(from, to)
    })();
    if let Err(e) = result {
        if let Some(saved) = saved {
            fs::rename(saved, to)?;
        }
        return Err(format!("Cannot link {}: {e}", to.display()).into());
    }
    Ok(())
}

fn portable_destination(path: &Path, home: &Path) -> Result<String> {
    destination_with_bases(
        path,
        &[
            ("%CONFIG%", dirs::config_local_dir()),
            ("%DATA%", dirs::data_dir()),
            ("%DATA_LOCAL%", dirs::data_local_dir()),
            ("%DOCUMENTS%", dirs::document_dir()),
            ("%UNIX_CONFIG%", Some(home.join(".config"))),
            ("%HOME%", Some(home.to_owned())),
        ],
    )
}

fn destination_with_bases(path: &Path, bases: &[(&str, Option<PathBuf>)]) -> Result<String> {
    let mut best: Option<(&str, PathBuf, usize)> = None;
    for (token, base) in bases {
        if let Some(base) = base {
            let resolved = fs::canonicalize(base).unwrap_or_else(|_| base.clone());
            if let Ok(relative) = path.strip_prefix(&resolved) {
                let depth = resolved.components().count();
                if best
                    .as_ref()
                    .is_none_or(|(_, _, previous)| depth > *previous)
                {
                    best = Some((token, relative.to_owned(), depth));
                }
            }
        }
    }
    let (token, relative, _) = best.ok_or("Path has no supported path placeholder")?;
    let relative = relative.to_str().ok_or("Path is not valid UTF-8")?;
    if relative.is_empty() {
        return Ok(token.to_owned());
    }
    Ok(format!("{token}/{}", relative.replace('\\', "/")))
}

fn register_link(
    config: &mut DotConfig,
    from: &str,
    destination: &Path,
    home: &Path,
) -> Result<()> {
    for location in config.symlinks.iter().chain(&config.copies) {
        let existing = format_location(location)?;
        if !existing.is_empty() && Path::new(&existing) == destination && location.from != from {
            return Err(
                format!("Destination already configured: {}", destination.display()).into(),
            );
        }
    }
    if config.copies.iter().any(|location| location.from == from) {
        return Err(format!("{from} is already configured as a copy").into());
    }
    let destination = portable_destination(destination, home)?;
    if let Some(location) = config
        .symlinks
        .iter_mut()
        .find(|location| location.from == from)
    {
        match &mut location.to {
            OsOrString::String(existing) => {
                if format_path(existing.clone())? != format_path(destination.clone())? {
                    return Err(format!("{from} already has a different destination").into());
                }
            }
            OsOrString::Os {
                macos,
                linux,
                windows,
            } => {
                let existing = if cfg!(target_os = "macos") {
                    macos
                } else if cfg!(target_os = "linux") {
                    linux
                } else {
                    windows
                };
                if !existing.is_empty()
                    && format_path(existing.clone())? != format_path(destination.clone())?
                {
                    return Err(format!("{from} already has a different destination").into());
                }
                *existing = destination;
            }
        }
    } else {
        config.symlinks.push(Location {
            from: from.to_owned(),
            to: OsOrString::Os {
                macos: if cfg!(target_os = "macos") {
                    destination.clone()
                } else {
                    String::new()
                },
                linux: if cfg!(target_os = "linux") {
                    destination.clone()
                } else {
                    String::new()
                },
                windows: if cfg!(target_os = "windows") {
                    destination
                } else {
                    String::new()
                },
            },
        });
    }
    Ok(())
}

fn link_path(path: &Path, config_path: &Path, dry_run: bool) -> Result<()> {
    let home = dirs::home_dir().ok_or("Cannot resolve home directory")?;
    link_path_in_home(path, config_path, dry_run, &home)
}

fn link_path_in_home(path: &Path, config_path: &Path, dry_run: bool, home: &Path) -> Result<()> {
    let home = fs::canonicalize(home)?;
    let root = config_path
        .parent()
        .ok_or("Config has no parent directory")?;
    let links_dir = root.join("links");
    let requested = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let requested: PathBuf = requested.components().collect();
    let parent = fs::canonicalize(requested.parent().ok_or("Cannot link a filesystem root")?)?;
    let source = parent.join(
        requested
            .file_name()
            .ok_or("Cannot link a filesystem root")?,
    );
    if source == home || !source.starts_with(&home) {
        return Err(format!(
            "Only files and directories inside your home directory may be linked: {}",
            source.display()
        )
        .into());
    }
    let input_meta = fs::symlink_metadata(&source)
        .map_err(|e| format!("Cannot inspect {}: {e}", source.display()))?;
    let name = source.file_name().ok_or("Cannot link a filesystem root")?;
    let stored = links_dir.join(name);
    if source.starts_with(&links_dir) || links_dir.starts_with(&source) {
        return Err(format!(
            "{} overlaps the repository's links/ directory",
            source.display()
        )
        .into());
    }
    // A file or directory that already resolves into links/ only needs its
    // entry registered; its contents stay where they are.
    let already_linked = input_meta.is_symlink()
        && fs::canonicalize(&source)
            .ok()
            .is_some_and(|target| target == stored);
    if !already_linked && input_meta.is_symlink() {
        return Err(format!(
            "{} is a link but does not point into {}",
            source.display(),
            stored.display()
        )
        .into());
    }
    if !already_linked && !input_meta.is_file() && !input_meta.is_dir() {
        return Err(format!(
            "{} is not a file, directory, or link to {}",
            source.display(),
            stored.display()
        )
        .into());
    }
    if !already_linked && metadata(&stored)?.is_some() {
        return Err(format!("Link destination already exists: {}", stored.display()).into());
    }
    let mut config: DotConfig = ron::from_str(&fs::read_to_string(config_path)?)?;
    let from = format!("links/{}", name.to_str().ok_or("Name is not valid UTF-8")?);
    register_link(&mut config, &from, &source, &home)?;
    let updated = ron::ser::to_string_pretty(
        &config,
        ron::ser::PrettyConfig::default().struct_names(true),
    )?;

    if already_linked {
        info(format!(
            "Already linked {} -> {}",
            source.display(),
            stored.display()
        ));
    } else {
        info(format!(
            "{} {} -> {} and link back",
            if dry_run { "Would move" } else { "Moving" },
            source.display(),
            stored.display()
        ));
    }
    info(format!(
        "{} {} for {}",
        if dry_run { "Would update" } else { "Updating" },
        config_path.display(),
        std::env::consts::OS
    ));
    if dry_run {
        return Ok(());
    }
    let staged = backup_path(config_path)?;
    let result = (|| -> Result<()> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)?;
        file.write_all(updated.as_bytes())?;
        file.set_permissions(fs::metadata(config_path)?.permissions())?;
        file.sync_all()?;
        drop(file);
        if already_linked {
            fs::rename(&staged, config_path)?;
            return Ok(());
        }
        fs::create_dir_all(&links_dir)?;
        fs::rename(&source, &stored).map_err(|e| {
            format!(
                "Cannot move {} into {}: {e}",
                source.display(),
                links_dir.display()
            )
        })?;
        if let Err(e) = create_symlink(&stored, &source) {
            let rollback = fs::rename(&stored, &source);
            return match rollback {
                Ok(()) => Err(format!(
                    "Cannot link {}: {e}; moved path restored",
                    source.display()
                )
                .into()),
                Err(rollback_error) => Err(format!(
                    "Cannot link {}: {e}; also failed to restore path from {}: {rollback_error}",
                    source.display(),
                    stored.display()
                )
                .into()),
            };
        }
        if let Err(e) = fs::rename(&staged, config_path) {
            fs::remove_file(&source)?;
            fs::rename(&stored, &source)?;
            return Err(format!("Cannot update config: {e}; moved path restored").into());
        }
        Ok(())
    })();
    if staged.exists() {
        let _ = fs::remove_file(&staged);
    }
    result
}

fn copy(from: &Path, to: &Path, dry_run: bool) -> Result<()> {
    let source = fs::symlink_metadata(from)?;
    if source.is_symlink() {
        return Err(format!(
            "Copy source {} is a symlink; use a symlink entry instead",
            from.display()
        )
        .into());
    }
    if source.is_dir() {
        let target = metadata(to)?;
        if target
            .as_ref()
            .is_some_and(|m| !m.is_dir() || m.is_symlink())
        {
            backup(to, dry_run)?;
        }
        if !dry_run {
            fs::create_dir_all(to)?;
        }
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()), dry_run)?;
        }
    } else if source.is_file() {
        // Avoid backups and writes on repeated runs when contents are unchanged.
        if metadata(to)?.is_some_and(|m| m.is_file() && !m.is_symlink())
            && fs::read(from)? == fs::read(to)?
        {
            return Ok(());
        }
        let saved = backup(to, dry_run)?;
        info(format!(
            "{} {} -> {}",
            if dry_run { "Would copy" } else { "Copying" },
            from.display(),
            to.display()
        ));
        if dry_run {
            return Ok(());
        }
        let result = (|| -> std::io::Result<()> {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(from, to)?;
            Ok(())
        })();
        if let Err(e) = result {
            if let Some(saved) = saved {
                if metadata(to)?.is_some() {
                    fs::remove_file(to)?;
                }
                fs::rename(saved, to)?;
            }
            return Err(format!("Cannot copy to {}: {e}", to.display()).into());
        }
    } else {
        return Err(format!("Unsupported copy source {}", from.display()).into());
    }
    Ok(())
}

/// Per-user font registrations for the font files copied from `from` into
/// `to`, as (registry value name, installed path) pairs. Web fonts are skipped
/// because Windows cannot install them.
fn font_registrations(from: &Path, to: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut fonts = Vec::new();
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        let kind = match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("ttf" | "ttc") => "TrueType",
            Some("otf" | "otc") => "OpenType",
            _ => continue,
        };
        let (Some(stem), Some(name)) = (path.file_stem(), path.file_name()) else {
            continue;
        };
        fonts.push((
            format!("{} ({kind})", stem.to_string_lossy()),
            to.join(name),
        ));
    }
    fonts.sort();
    Ok(fonts)
}

/// Copy fonts into place and, on Windows, register them for the current user
/// so they load without administrator rights or signing out.
fn install_fonts(from: &Path, to: &Path, dry_run: bool) -> Result<()> {
    copy(from, to, dry_run)?;
    if !cfg!(windows) || !from.is_dir() {
        return Ok(());
    }
    // Rebuild the path so placeholders like `%DATA_LOCAL%/...` use native separators.
    let to: PathBuf = to.components().collect();
    let mut changed = false;
    for (name, path) in font_registrations(from, &to)? {
        if windows_fonts::registered_path(&name).as_deref() == Some(path.as_os_str()) {
            continue;
        }
        info(format!(
            "{} font {name}",
            if dry_run {
                "Would register"
            } else {
                "Registering"
            }
        ));
        if !dry_run {
            windows_fonts::register(&name, &path)?;
            changed = true;
        }
    }
    if changed {
        windows_fonts::notify_font_change();
    }
    Ok(())
}

#[cfg(windows)]
mod windows_fonts {
    use std::{
        ffi::{OsStr, OsString},
        os::windows::ffi::{OsStrExt, OsStringExt},
        path::Path,
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_SUCCESS, LPARAM, WPARAM},
        Graphics::Gdi::AddFontResourceW,
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
        },
        UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_FONTCHANGE,
        },
    };

    const FONTS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    pub fn registered_path(name: &str) -> Option<OsString> {
        let key = wide(OsStr::new(FONTS_KEY));
        let value = wide(OsStr::new(name));
        let mut buffer = vec![0u16; 1024];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: all strings are NUL-terminated and the buffer size is in bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        buffer.truncate(size as usize / 2);
        while buffer.last() == Some(&0) {
            buffer.pop();
        }
        Some(OsString::from_wide(&buffer))
    }

    pub fn register(name: &str, path: &Path) -> super::Result<()> {
        let key = wide(OsStr::new(FONTS_KEY));
        let value = wide(OsStr::new(name));
        let data = wide(path.as_os_str());
        // SAFETY: all strings are NUL-terminated and the data size is in bytes.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("Cannot register font {name}: error {status}").into());
        }
        // Load the font into this session; the registry entry covers later sign-ins.
        // SAFETY: the path is NUL-terminated.
        if unsafe { AddFontResourceW(data.as_ptr()) } == 0 {
            return Err(format!("Cannot load font {}", path.display()).into());
        }
        Ok(())
    }

    /// Tell running applications that the installed fonts changed.
    pub fn notify_font_change() {
        let mut result = 0;
        // SAFETY: broadcasting WM_FONTCHANGE takes no pointers.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_FONTCHANGE,
                0 as WPARAM,
                0 as LPARAM,
                SMTO_ABORTIFHUNG,
                1000,
                &mut result,
            );
        }
    }
}

#[cfg(not(windows))]
mod windows_fonts {
    use std::{ffi::OsString, path::Path};

    pub fn registered_path(_name: &str) -> Option<OsString> {
        None
    }

    pub fn register(_name: &str, _path: &Path) -> super::Result<()> {
        Ok(())
    }

    pub fn notify_font_change() {}
}

/// Render a command the way it would be typed in a shell, quoting only the
/// arguments that need it.
fn format_command(command: &Command) -> String {
    let needs_quotes = |arg: &str| {
        arg.is_empty()
            || arg
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\'' | '"' | '\\'))
    };
    let mut parts = vec![command.get_program().to_string_lossy().into_owned()];
    parts.extend(
        command
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .map(|arg| {
                if needs_quotes(&arg) {
                    format!("'{}'", arg.replace('\'', r"'\''"))
                } else {
                    arg.into_owned()
                }
            }),
    );
    parts.join(" ")
}

fn run_command(command: &mut Command, dry_run: bool) -> Result<()> {
    let display = format_command(command);
    info(format!(
        "{} {display}",
        if dry_run { "Would run" } else { "Running" }
    ));
    if dry_run {
        return Ok(());
    }
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()?;
    if !status.success() {
        return Err(format!("{display} failed with {status}").into());
    }
    Ok(())
}

fn install_dependency(dep: Dependency, dry_run: bool) -> Result<()> {
    match dep {
        Dependency::Cargo { name, git, windows } => {
            if !windows && cfg!(windows) {
                return Ok(());
            }
            let mut command = Command::new("cargo");
            command.arg("install");
            if let Some(git) = git {
                command.arg("--git").arg(git);
            }
            command.arg(name);
            run_command(&mut command, dry_run)
        }
        Dependency::Bash {
            name,
            command,
            check,
        } => {
            if cfg!(windows) {
                return Ok(());
            }
            let installed = match check {
                Check::Binary(binary) => which::which(binary).is_ok(),
                Check::Directory(directory) => Path::new(&format_path(directory)?).try_exists()?,
            };
            if installed {
                info(format!("Dependency {name} already installed, skipping"));
                return Ok(());
            }
            // Propagate download failures from pipelines such as curl | bash.
            run_command(
                Command::new("bash")
                    .arg("-o")
                    .arg("pipefail")
                    .arg("-c")
                    .arg(command),
                dry_run,
            )
        }
        Dependency::Winget { name, id } => {
            if !cfg!(windows) {
                return Ok(());
            }
            // `winget list` succeeds only when the package is installed.
            let installed = Command::new("winget")
                .args(["list", "--id", &id, "--exact"])
                .args(["--accept-source-agreements", "--disable-interactivity"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| format!("Cannot run winget for {name}: {e}"))?
                .success();
            if installed {
                info(format!("Dependency {name} already installed, skipping"));
                return Ok(());
            }
            run_command(
                Command::new("winget")
                    .args(["install", "--id", &id, "--exact", "--silent"])
                    .args(["--accept-package-agreements", "--accept-source-agreements"])
                    .arg("--disable-interactivity"),
                dry_run,
            )
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Link,
    Copy,
    Fonts,
}

fn run(args: Args) -> Result<()> {
    let config_path = fs::canonicalize(args.config)?;
    let root = config_path
        .parent()
        .ok_or("Config has no parent directory")?;
    if let Some(Commands::Link { path }) = args.command {
        return link_path(&path, &config_path, args.dry_run);
    }
    let config: DotConfig = ron::from_str(&fs::read_to_string(&config_path)?)?;
    // Resolve and check all configured sources before running installers or writing files.
    let mut operations = Vec::new();
    for (locations, action) in [
        (config.symlinks, Action::Link),
        (config.copies, Action::Copy),
        (config.fonts, Action::Fonts),
    ] {
        for location in locations {
            let destination = format_location(&location)?;
            if destination.is_empty() {
                continue;
            }
            let from = fs::canonicalize(root.join(location.from))?;
            let to = PathBuf::from(destination);
            if !to.is_absolute()
                || to.file_name().is_none()
                || to
                    .components()
                    .any(|c| c == std::path::Component::ParentDir)
                || from.starts_with(&to)
                || to.starts_with(&from)
            {
                return Err(format!("Unsafe destination: {}", to.display()).into());
            }
            if operations.iter().any(|(_, existing, _)| existing == &to) {
                return Err(format!("Duplicate destination: {}", to.display()).into());
            }
            operations.push((from, to, action));
        }
    }
    let mut failures = 0;
    // Apply links and copies first so installers can read the configuration they set up.
    for (from, to, action) in operations {
        let result = match action {
            Action::Link => dot_link(&from, &to, args.dry_run),
            Action::Copy => copy(&from, &to, args.dry_run),
            Action::Fonts => install_fonts(&from, &to, args.dry_run),
        };
        if let Err(e) = result {
            error(format!("{}: {e}", to.display()));
            failures += 1;
        }
    }
    for dep in config.dependencies {
        if let Err(e) = install_dependency(dep, args.dry_run) {
            error(e.to_string());
            failures += 1;
        }
    }
    failures += run_commands(config.commands, args.dry_run);
    if failures != 0 {
        return Err(format!("Setup incomplete: {failures} operation(s) failed").into());
    }
    info(if args.dry_run {
        "Dry run complete; no changes made"
    } else {
        "Setup complete"
    });
    Ok(())
}

/// Quote one argument for a Windows command line so `CommandLineToArgvW`
/// and the Rust runtime parse it back unchanged.
#[cfg_attr(not(windows), allow(dead_code))]
fn quote_windows_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
        return arg.to_string();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(c);
                backslashes = 0;
            }
        }
    }
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(windows)]
mod elevation {
    use std::{
        ffi::OsStr,
        fs::{File, OpenOptions},
        io::{self, Write},
        mem,
        os::windows::{ffi::OsStrExt, io::IntoRawHandle},
        path::Path,
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::{
            Console::{STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle},
            Threading::{
                GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject,
            },
        },
        UI::{
            Shell::{
                SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
            },
            WindowsAndMessaging::SW_HIDE,
        },
    };

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    pub fn is_elevated() -> bool {
        let mut token: HANDLE = ptr::null_mut();
        // SAFETY: the token handle is closed below and the output buffer has the
        // size passed to GetTokenInformation.
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut size = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// In the elevated process: send stdout and stderr, including those of child
    /// commands and any panic message, to the log the original process streams.
    pub fn redirect_output(log: &Path) -> io::Result<()> {
        let file = OpenOptions::new().append(true).open(log)?;
        // The handle stays open for the life of the process.
        let handle = file.into_raw_handle() as HANDLE;
        // SAFETY: the handle is valid and never closed.
        unsafe {
            if SetStdHandle(STD_OUTPUT_HANDLE, handle) == 0
                || SetStdHandle(STD_ERROR_HANDLE, handle) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// Start this executable again as administrator through the UAC prompt, in a
    /// hidden window, print its log here as it runs, and return its exit code.
    pub fn relaunch(parameters: &str, log: &Path) -> super::Result<u32> {
        let exe = std::env::current_exe()?;
        let dir = std::env::current_dir()?;
        let mut reader = File::open(log)?;
        let verb = wide(OsStr::new("runas"));
        let file = wide(exe.as_os_str());
        let parameters = wide(OsStr::new(parameters));
        let dir = wide(dir.as_os_str());
        // SAFETY: SHELLEXECUTEINFOW is plain data; zeroed is its documented default.
        let mut info: SHELLEXECUTEINFOW = unsafe { mem::zeroed() };
        info.cbSize = mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = parameters.as_ptr();
        info.lpDirectory = dir.as_ptr();
        info.nShow = SW_HIDE;
        // SAFETY: every string outlives the call and is NUL-terminated.
        if unsafe { ShellExecuteExW(&mut info) } == 0 {
            return Err(format!("Cannot elevate dotconfig: {}", io::Error::last_os_error()).into());
        }
        if info.hProcess.is_null() {
            return Err("Elevated dotconfig did not start".into());
        }
        let mut stdout = io::stdout();
        loop {
            // SAFETY: hProcess is a valid process handle until closed below.
            let finished = unsafe { WaitForSingleObject(info.hProcess, 200) } == WAIT_OBJECT_0;
            // Reading to the current end of the log; later reads continue from there.
            io::copy(&mut reader, &mut stdout)?;
            stdout.flush()?;
            if finished {
                break;
            }
        }
        let mut code = 1;
        // SAFETY: hProcess is valid and closed exactly once.
        unsafe {
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
        }
        Ok(code)
    }
}

/// On Windows, rerun as administrator when setup will change the machine.
/// Returns the elevated run's exit code, or `None` to continue in this process.
#[cfg(windows)]
fn elevate_if_needed(args: &Args) -> Option<ExitCode> {
    if args.dry_run || args.elevated_log.is_some() || elevation::is_elevated() {
        return None;
    }
    let log = std::env::temp_dir().join(format!("dotconfig-elevated-{}.log", std::process::id()));
    let result = (|| -> Result<u32> {
        fs::File::create(&log)?;
        let mut parameters: Vec<String> = std::env::args_os()
            .skip(1)
            .map(|a| quote_windows_arg(&a.to_string_lossy()))
            .collect();
        parameters.push("--elevated-log".into());
        parameters.push(quote_windows_arg(&log.to_string_lossy()));
        info("Requesting administrator rights");
        elevation::relaunch(&parameters.join(" "), &log)
    })();
    let _ = fs::remove_file(&log);
    match result {
        Ok(0) => Some(ExitCode::SUCCESS),
        Ok(code) => {
            error(format!(
                "Elevated dotconfig failed with exit code {code:#x}"
            ));
            Some(ExitCode::FAILURE)
        }
        Err(e) => {
            error(e.to_string());
            Some(ExitCode::FAILURE)
        }
    }
}

#[cfg(not(windows))]
fn elevate_if_needed(_args: &Args) -> Option<ExitCode> {
    None
}

fn main() -> ExitCode {
    let args = Args::parse();
    if let Some(code) = elevate_if_needed(&args) {
        return code;
    }
    #[cfg(windows)]
    if let Some(log) = &args.elevated_log {
        // The original terminal shows this log, so keep its colours.
        colored::control::set_override(true);
        if let Err(e) = elevation::redirect_output(log) {
            error(format!("Cannot write to {}: {e}", log.display()));
            return ExitCode::FAILURE;
        }
    }
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            error(e.to_string());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            // The macOS temp directory is behind a symlink (/var -> /private/var),
            // while the installer compares resolved paths. Windows is left alone
            // because canonicalize returns `\\?\` paths there.
            let temp = if cfg!(windows) {
                env::temp_dir()
            } else {
                fs::canonicalize(env::temp_dir()).unwrap()
            };
            let path = temp.join(format!(
                "dotconfig-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Top-level keys of the Claude Code settings that may differ between the
    /// per-OS files; every other setting must be kept in sync.
    const CLAUDE_PLATFORM_KEYS: &[&str] = &["hooks"];

    /// The per-OS Claude Code settings files in links/private/claude.
    const CLAUDE_SETTINGS_FILES: &[&str] = &[
        "settings.linux.json",
        "settings.mac.json",
        "settings.windows.json",
    ];

    #[test]
    fn claude_settings_match_outside_platform_keys() {
        let read = |name: &str| -> serde_json::Map<String, serde_json::Value> {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("links/private/claude")
                .join(name);
            let text = fs::read_to_string(&path).unwrap();
            let mut map: serde_json::Map<_, _> = serde_json::from_str(&text).unwrap();
            map.retain(|key, _| !CLAUDE_PLATFORM_KEYS.contains(&key.as_str()));
            map
        };
        let (first, rest) = CLAUDE_SETTINGS_FILES.split_first().unwrap();
        let base = read(first);
        for name in rest {
            let other = read(name);
            let mut keys: Vec<_> = base.keys().chain(other.keys()).collect();
            keys.sort();
            keys.dedup();
            let differing: Vec<_> = keys
                .into_iter()
                .filter(|key| base.get(*key) != other.get(*key))
                .collect();
            assert!(
                differing.is_empty(),
                "links/private/claude/{first} and {name} differ in {differing:?}; \
                 sync shared settings, or add a platform-only key to CLAUDE_PLATFORM_KEYS"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn importing_directory_registers_link_and_can_repair_existing_link() {
        let s = Sandbox::new();
        let profile = s.path("profile");
        fs::create_dir(&profile).unwrap();
        let config = profile.join("dotconfig.ron");
        let original = "DotConfig(dependencies: [], symlinks: [], copies: [])";
        fs::write(&config, original).unwrap();
        let source = s.path("app");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("settings"), "keep").unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        assert_eq!(fs::read_link(&source).unwrap(), profile.join("links/app"));
        assert_eq!(fs::read_to_string(source.join("settings")).unwrap(), "keep");
        // Simulate a directory imported by an older installer without registration.
        fs::write(&config, original).unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        let saved: DotConfig = ron::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(saved.symlinks.len(), 1);
        assert_eq!(saved.symlinks[0].from, "links/app");
        assert_eq!(
            PathBuf::from(format_location(&saved.symlinks[0]).unwrap()),
            dirs::home_dir().unwrap().join("app")
        );
        if let OsOrString::Os {
            macos,
            linux,
            windows,
        } = &saved.symlinks[0].to
        {
            assert_eq!(macos.is_empty(), !cfg!(target_os = "macos"));
            assert_eq!(linux.is_empty(), !cfg!(target_os = "linux"));
            assert!(windows.is_empty());
        } else {
            panic!("Imported links must be platform-specific");
        }
    }

    #[cfg(unix)]
    #[test]
    fn importing_file_registers_link_and_can_repair_existing_link() {
        let s = Sandbox::new();
        let profile = s.path("profile");
        fs::create_dir(&profile).unwrap();
        let config = profile.join("dotconfig.ron");
        let original = "DotConfig(dependencies: [], symlinks: [], copies: [])";
        fs::write(&config, original).unwrap();
        let source = s.path(".zshrc");
        fs::write(&source, "keep").unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        assert_eq!(
            fs::read_link(&source).unwrap(),
            profile.join("links/.zshrc")
        );
        assert_eq!(fs::read_to_string(&source).unwrap(), "keep");
        // A file imported by an older installer can be registered later.
        fs::write(&config, original).unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        let saved: DotConfig = ron::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(saved.symlinks.len(), 1);
        assert_eq!(saved.symlinks[0].from, "links/.zshrc");
        assert_eq!(
            PathBuf::from(format_location(&saved.symlinks[0]).unwrap()),
            dirs::home_dir().unwrap().join(".zshrc")
        );
    }

    #[test]
    fn importing_dry_run_and_invalid_config_leave_directory_untouched() {
        let s = Sandbox::new();
        let config = s.path("dotconfig.ron");
        let original = "DotConfig(dependencies: [], symlinks: [], copies: [])";
        fs::write(&config, original).unwrap();
        let source = s.path("app");
        fs::create_dir(&source).unwrap();
        link_path_in_home(&source, &config, true, &s.0).unwrap();
        assert!(!s.path("links").exists());
        assert_eq!(fs::read_to_string(&config).unwrap(), original);
        fs::write(&config, "invalid config").unwrap();
        assert!(link_path_in_home(&source, &config, false, &s.0).is_err());
        assert!(fs::symlink_metadata(source).unwrap().is_dir());
        assert!(!s.path("links").exists());
    }

    #[test]
    fn importing_nested_file_records_full_destination_and_rejects_foreign_symlinks() {
        let s = Sandbox::new();
        let config = s.path("dotconfig.ron");
        let original = "DotConfig(dependencies: [], symlinks: [], copies: [])";
        fs::write(&config, original).unwrap();
        fs::create_dir(s.path(".config")).unwrap();
        let source = s.path(".config/starship.toml");
        fs::write(&source, "format").unwrap();
        link_path_in_home(&source, &config, false, &s.0).unwrap();
        let saved: DotConfig = ron::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(saved.symlinks[0].from, "links/starship.toml");
        assert_eq!(
            PathBuf::from(format_location(&saved.symlinks[0]).unwrap()),
            dirs::home_dir().unwrap().join(".config/starship.toml")
        );
        // A second file with the same name cannot reuse the stored entry.
        fs::create_dir(s.path("other")).unwrap();
        fs::write(s.path("other/starship.toml"), "other").unwrap();
        let error =
            link_path_in_home(&s.path("other/starship.toml"), &config, false, &s.0).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Link destination already exists")
        );
        assert_eq!(
            fs::read_to_string(s.path("other/starship.toml")).unwrap(),
            "other"
        );

        // A symlink pointing outside links/ is not imported.
        #[cfg(unix)]
        {
            let foreign = s.path("foreign");
            create_symlink(&s.path(".config"), &foreign).unwrap();
            fs::write(&config, original).unwrap();
            assert!(link_path_in_home(&foreign, &config, false, &s.0).is_err());
            assert_eq!(fs::read_to_string(&config).unwrap(), original);
            assert!(!s.path("links/foreign").exists());
        }
    }

    #[test]
    fn destinations_use_the_most_specific_directory_placeholder() {
        let s = Sandbox::new();
        let bases = [
            ("%HOME%", Some(s.0.clone())),
            ("%CONFIG%", Some(s.path(".config"))),
            ("%DATA%", Some(s.path(".local/share"))),
        ];
        for (relative, expected) in [
            ("src/test", "%HOME%/src/test"),
            (".config/test", "%CONFIG%/test"),
            (".config", "%CONFIG%"),
            (".config-other/test", "%HOME%/.config-other/test"),
            (".local/share/test", "%DATA%/test"),
        ] {
            assert_eq!(
                destination_with_bases(&s.path(relative), &bases).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn importing_rejects_home_itself_and_paths_outside_home_without_changes() {
        let s = Sandbox::new();
        let home = s.path("home");
        let outside = s.path("outside");
        fs::create_dir(&home).unwrap();
        fs::create_dir(&outside).unwrap();
        let config = home.join("dotconfig.ron");
        let original = "DotConfig(dependencies: [], symlinks: [], copies: [])";
        fs::write(&config, original).unwrap();
        for source in [&home, &outside, &home.join("../outside")] {
            assert!(link_path_in_home(source, &config, false, &home).is_err());
        }
        #[cfg(unix)]
        {
            create_symlink(&outside, &home.join("escape")).unwrap();
            fs::create_dir(outside.join("app")).unwrap();
            assert!(link_path_in_home(&home.join("escape/app"), &config, false, &home).is_err());
            assert!(outside.join("app").is_dir());
        }
        assert_eq!(fs::read_to_string(config).unwrap(), original);
        assert!(outside.is_dir());
        assert!(!home.join("links").exists());
    }

    #[test]
    fn copy_preserves_conflicts_and_is_repeatable() {
        let s = Sandbox::new();
        let source = s.path("source");
        let target = s.path("target");
        fs::create_dir_all(source.join("nested")).unwrap();
        fs::write(source.join("nested/file"), "new").unwrap();
        fs::create_dir_all(target.join("nested")).unwrap();
        fs::write(target.join("nested/file"), "old").unwrap();
        fs::write(target.join("unrelated"), "keep").unwrap();
        copy(&source, &target, false).unwrap();
        assert_eq!(
            fs::read_to_string(target.join("nested/file.dotconfig-backup.1")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(target.join("nested/file")).unwrap(),
            "new"
        );
        assert_eq!(
            fs::read_to_string(target.join("unrelated")).unwrap(),
            "keep"
        );
        copy(&source, &target, false).unwrap();
        assert!(!target.join("nested/file.dotconfig-backup.2").exists());
    }

    #[test]
    fn font_registrations_name_installable_fonts_by_their_installed_path() {
        let s = Sandbox::new();
        let source = s.path("fonts");
        let target = s.path("installed");
        fs::create_dir_all(source.join("nested")).unwrap();
        for name in ["Mono-Bold.ttf", "Sans.OTF", "Web.woff2", "README"] {
            fs::write(source.join(name), "font").unwrap();
        }
        assert_eq!(
            font_registrations(&source, &target).unwrap(),
            vec![
                (
                    "Mono-Bold (TrueType)".to_string(),
                    target.join("Mono-Bold.ttf")
                ),
                ("Sans (OpenType)".to_string(), target.join("Sans.OTF")),
            ]
        );
    }

    #[test]
    fn windows_args_are_quoted_only_when_needed() {
        assert_eq!(quote_windows_arg("--dry-run"), "--dry-run");
        assert_eq!(quote_windows_arg(r"C:\a\b"), r"C:\a\b");
        assert_eq!(quote_windows_arg(""), r#""""#);
        assert_eq!(quote_windows_arg(r"C:\My Files\"), r#""C:\My Files\\""#);
        assert_eq!(quote_windows_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_windows_arg(r#"a\"b c"#), r#""a\\\"b c""#);
    }

    #[test]
    fn winget_dependency_parses_and_is_skipped_off_windows() {
        let config: DotConfig = ron::from_str(
            r#"DotConfig(symlinks: [], copies: [], dependencies: [
                Winget(name: "zed", id: "ZedIndustries.Zed"),
            ])"#,
        )
        .unwrap();
        let [Dependency::Winget { name, id }] = config.dependencies.as_slice() else {
            panic!("expected one winget dependency");
        };
        assert_eq!((name.as_str(), id.as_str()), ("zed", "ZedIndustries.Zed"));
        if !cfg!(windows) {
            let dep = Dependency::Winget {
                name: "zed".into(),
                id: "Missing.Package".into(),
            };
            install_dependency(dep, false).unwrap();
        }
    }

    #[test]
    fn config_without_fonts_section_still_parses() {
        let config: DotConfig =
            ron::from_str("DotConfig(symlinks: [], copies: [], dependencies: [])").unwrap();
        assert!(config.fonts.is_empty());
    }

    #[test]
    fn default_options_are_omitted_and_restored() {
        let config: DotConfig = ron::from_str(
            r#"DotConfig(
                symlinks: [Location(from: "links/a", to: Os(linux: "%CONFIG%/a"))],
                copies: [],
                dependencies: [Cargo(name: "just"), Cargo(name: "eza", windows: false)],
            )"#,
        )
        .unwrap();
        let OsOrString::Os { macos, windows, .. } = &config.symlinks[0].to else {
            panic!("expected per-platform destinations");
        };
        assert!(macos.is_empty() && windows.is_empty());
        let Dependency::Cargo { git, windows, .. } = &config.dependencies[0] else {
            panic!("expected a cargo dependency");
        };
        assert!(git.is_none() && *windows);

        let saved = ron::ser::to_string_pretty(
            &config,
            ron::ser::PrettyConfig::default().struct_names(true),
        )
        .unwrap();
        for omitted in ["macos", "git", "windows: true", "fonts", "commands"] {
            assert!(!saved.contains(omitted), "{omitted} in {saved}");
        }
        assert!(saved.contains("windows: false"));
        assert!(ron::from_str::<DotConfig>(&saved).is_ok());
    }

    #[test]
    fn commands_parse_and_reject_the_old_git_aliases_section() {
        let config: DotConfig = ron::from_str(
            r#"DotConfig(symlinks: [], copies: [], dependencies: [], commands: [
                Command(program: "git", args: ["config", "--global", "alias.st", "status"]),
                Command(program: "true"),
            ])"#,
        )
        .unwrap();
        assert_eq!(config.commands[0].program, "git");
        assert_eq!(
            config.commands[0].args,
            ["config", "--global", "alias.st", "status"]
        );
        assert!(config.commands[1].args.is_empty());
        assert!(
            ron::from_str::<DotConfig>(
                r#"DotConfig(symlinks: [], copies: [], dependencies: [],
                    git_aliases: [GitAlias(name: "st", command: "status")])"#,
            )
            .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn commands_run_with_arguments_and_report_failures() {
        let s = Sandbox::new();
        let marker = s.path("has space");
        let touch = || ProgramCommand {
            program: "touch".into(),
            args: vec![marker.to_str().unwrap().into()],
        };
        assert_eq!(run_commands(vec![touch()], true), 0);
        assert!(!marker.exists());
        let missing = ProgramCommand {
            program: "dotconfig-nonexistent-command".into(),
            args: vec![],
        };
        assert_eq!(run_commands(vec![missing, touch()], false), 1);
        assert!(marker.exists());
    }

    #[test]
    fn dry_run_does_not_write_or_execute_commands() {
        let s = Sandbox::new();
        let source = s.path("source");
        let target = s.path("target");
        fs::write(&source, "new").unwrap();
        fs::write(&target, "old").unwrap();
        copy(&source, &target, true).unwrap();
        dot_link(&source, &target, true).unwrap();
        copy(&source, &s.path("missing/target"), true).unwrap();
        run_command(&mut Command::new("dotconfig-nonexistent-command"), true).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "old");
        assert!(!s.path("missing").exists());
        assert!(!s.path("target.dotconfig-backup.1").exists());
    }

    #[cfg(unix)]
    #[test]
    fn linking_backs_up_directories_and_broken_links() {
        let s = Sandbox::new();
        let source = s.path("source");
        let target = s.path("target");
        fs::write(&source, "new").unwrap();
        fs::create_dir(&target).unwrap();
        fs::write(target.join("old"), "keep").unwrap();
        dot_link(&source, &target, false).unwrap();
        assert_eq!(
            fs::read_to_string(s.path("target.dotconfig-backup.1/old")).unwrap(),
            "keep"
        );
        dot_link(&source, &target, false).unwrap();
        assert!(!s.path("target.dotconfig-backup.2").exists());
        let broken = s.path("broken");
        create_symlink(&s.path("missing"), &broken).unwrap();
        dot_link(&source, &broken, false).unwrap();
        assert_eq!(
            fs::read_link(s.path("broken.dotconfig-backup.1")).unwrap(),
            s.path("missing")
        );
        assert_eq!(fs::read_link(&broken).unwrap(), source);
    }

    #[cfg(unix)]
    #[test]
    fn child_command_failure_is_an_error() {
        assert!(run_command(Command::new("sh").arg("-c").arg("exit 7"), false).is_err());
        assert!(
            run_command(
                Command::new("bash")
                    .arg("-o")
                    .arg("pipefail")
                    .arg("-c")
                    .arg("false | true"),
                false
            )
            .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn shell_dependency_runs_only_when_its_check_target_is_missing() {
        let s = Sandbox::new();
        let target = s.path("plugin");
        let marker = s.path("ran");
        let marker_path = marker.display().to_string();
        let bash = |check: Check| Dependency::Bash {
            name: "plugin".to_owned(),
            command: format!("touch {marker_path}"),
            check,
        };

        // A directory check skips while the path exists, then runs once it is gone.
        fs::create_dir(&target).unwrap();
        install_dependency(bash(Check::Directory(target.display().to_string())), false).unwrap();
        assert!(!marker.exists());
        fs::remove_dir(&target).unwrap();
        install_dependency(bash(Check::Directory(target.display().to_string())), false).unwrap();
        assert!(marker.exists());

        // A binary check uses PATH: an absent name runs, a real one skips.
        fs::remove_file(&marker).unwrap();
        install_dependency(
            bash(Check::Binary("dotconfig-test-absent".to_owned())),
            false,
        )
        .unwrap();
        assert!(marker.exists());

        fs::remove_file(&marker).unwrap();
        install_dependency(bash(Check::Binary("sh".to_owned())), false).unwrap();
        assert!(!marker.exists());

        // Placeholders in a directory check are resolved like any other path.
        let error =
            install_dependency(bash(Check::Directory("%UNKNOWN%/plugin".to_owned())), false)
                .unwrap_err();
        assert!(error.to_string().contains("Unresolved placeholder"));
        assert!(!marker.exists());
    }

    #[test]
    fn commands_are_formatted_without_quoting_every_argument() {
        let mut cargo = Command::new("cargo");
        cargo
            .arg("install")
            .arg("--git")
            .arg("https://example.com/x")
            .arg("y");
        assert_eq!(
            format_command(&cargo),
            "cargo install --git https://example.com/x y"
        );

        let mut bash = Command::new("bash");
        bash.arg("-c").arg("curl -fsSL https://example.com | sh");
        assert_eq!(
            format_command(&bash),
            "bash -c 'curl -fsSL https://example.com | sh'"
        );

        let mut empty = Command::new("env");
        empty.arg("");
        assert_eq!(format_command(&empty), "env ''");
    }

    #[test]
    fn missing_source_does_not_move_destination() {
        let s = Sandbox::new();
        let target = s.path("target");
        fs::write(&target, "keep").unwrap();
        assert!(dot_link(&s.path("missing"), &target, false).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "keep");
        assert!(!s.path("target.dotconfig-backup.1").exists());
    }

    #[test]
    fn unknown_placeholders_are_errors() {
        assert!(format_path("%UNKNOWN%/file".into()).is_err());
        assert_eq!(format_path(String::new()).unwrap(), "");
    }

    #[test]
    fn cli_parses_config_and_dry_run_options() {
        let defaults = Args::try_parse_from(["dotconfig"]).unwrap();
        assert_eq!(defaults.config, PathBuf::from(DEFAULT_CONFIG));
        assert!(defaults.config.is_absolute());
        assert!(!defaults.dry_run);

        let args =
            Args::try_parse_from(["dotconfig", "--config", "custom.ron", "--dry-run"]).unwrap();
        assert_eq!(args.config, PathBuf::from("custom.ron"));
        assert!(args.dry_run);
        assert!(Args::try_parse_from(["dotconfig", "--unknown"]).is_err());
    }

    #[test]
    fn config_sources_resolve_relative_to_config_file() {
        let sandbox = Sandbox::new();
        let config_dir = sandbox.path("profile");
        fs::create_dir(&config_dir).unwrap();
        let source = config_dir.join("source");
        let destination = sandbox.path("destination");
        fs::write(&source, "configured").unwrap();
        let config = config_dir.join("dotconfig.ron");
        fs::write(
            &config,
            format!(
                "DotConfig(dependencies: [], symlinks: [Location(from: \"source\", to: String({:?}))], copies: [])",
                destination.to_string_lossy()
            ),
        )
        .unwrap();

        run(Args {
            config,
            dry_run: false,
            elevated_log: None,
            command: None,
        })
        .unwrap();

        assert_eq!(fs::read_to_string(destination).unwrap(), "configured");
    }

    #[test]
    fn invalid_config_is_rejected_before_dependency_commands_run() {
        let sandbox = Sandbox::new();
        let source = sandbox.path("source");
        let config = sandbox.path("dotconfig.ron");
        let marker = sandbox.path("dependency-ran");
        let destination = sandbox.path("destination");
        fs::write(&source, "content").unwrap();
        fs::write(
            &config,
            format!(
                "DotConfig(dependencies: [Bash(name: \"marker\", command: \"touch {}\", check: Binary(\"dotconfig-test-absent\"))], symlinks: [Location(from: \"source\", to: String({:?})), Location(from: \"source\", to: String({:?}))], copies: [])",
                marker.display(),
                destination.to_string_lossy(),
                destination.to_string_lossy()
            ),
        )
        .unwrap();

        let error = run(Args {
            config,
            dry_run: false,
            elevated_log: None,
            command: None,
        })
        .unwrap_err();

        assert!(error.to_string().contains("Duplicate destination"));
        assert!(!marker.exists());
    }

    #[cfg(unix)]
    #[test]
    fn failed_dependency_command_makes_setup_fail() {
        let sandbox = Sandbox::new();
        let config = sandbox.path("dotconfig.ron");
        fs::write(
            &config,
            "DotConfig(dependencies: [Bash(name: \"failure\", command: \"exit 9\", check: Binary(\"dotconfig-test-absent\"))], symlinks: [], copies: [])",
        )
        .unwrap();

        let error = run(Args {
            config,
            dry_run: false,
            elevated_log: None,
            command: None,
        })
        .unwrap_err();
        assert!(error.to_string().contains("Setup incomplete"));
    }

    #[cfg(unix)]
    #[test]
    fn links_are_applied_before_dependency_commands_run() {
        let sandbox = Sandbox::new();
        let config = sandbox.path("dotconfig.ron");
        let destination = sandbox.path("home/.app.conf");
        let marker = sandbox.path("marker");
        fs::write(sandbox.path("source"), "settings").unwrap();
        fs::write(
            &config,
            format!(
                "DotConfig(dependencies: [Bash(name: \"reader\", command: \"cat {} > {}\", check: Binary(\"dotconfig-test-absent\"))], symlinks: [Location(from: \"source\", to: String({:?}))], copies: [])",
                destination.display(),
                marker.display(),
                destination.display(),
            ),
        )
        .unwrap();

        run(Args {
            config,
            dry_run: false,
            elevated_log: None,
            command: None,
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&marker).unwrap(), "settings");
    }
}
