//! Author-only public GitHub lookup. Validation and the mock host stay offline.
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const PREFIX: &str = "github.repository.";
const MAX_ID: u64 = (1 << 53) - 1;
const MAX_RESPONSE: usize = 128 * 1024;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    InvalidUrl,
    HttpUnavailable,
    NotPublic,
    RequestLimited,
    LookupFailed,
}

impl RepositoryError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidUrl => "studio.repositoryInvalid",
            Self::HttpUnavailable => "studio.repositoryHttpUnavailable",
            Self::NotPublic => "studio.repositoryNotPublic",
            Self::RequestLimited => "studio.repositoryRequestLimited",
            Self::LookupFailed => "studio.repositoryLookupFailed",
        }
    }
}

impl fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidUrl => {
                "Enter a GitHub repository: https://github.com/owner/repo or owner/repo"
            }
            Self::HttpUnavailable => "The operating system's curl HTTPS client is unavailable",
            Self::NotPublic => "Use an existing public GitHub repository",
            Self::RequestLimited => "GitHub refused or rate-limited the request; try again later",
            Self::LookupFailed => "Cannot resolve repository; check its current URL and connection",
        })
    }
}

impl std::error::Error for RepositoryError {}

#[derive(Debug, Deserialize)]
pub struct ResolvedRepository {
    id: u64,
    full_name: String,
    private: bool,
}

/// Public repository metadata for author tooling, not a catalog review or grant.
#[derive(Debug, Serialize)]
pub struct RepositoryIdentity<'a> {
    repository_full_name: &'a str,
    repository_id: u64,
    package_id: String,
}

impl ResolvedRepository {
    pub fn package_id(&self) -> String {
        format!("{PREFIX}r{}", self.id)
    }

    pub fn identity(&self) -> RepositoryIdentity<'_> {
        RepositoryIdentity {
            repository_full_name: &self.full_name,
            repository_id: self.id,
            package_id: self.package_id(),
        }
    }

    /// Prefix avoids Windows device names, even for a repository named CON.
    pub fn folder_name(&self) -> String {
        let (_, name) = self
            .full_name
            .split_once('/')
            .expect("validated repository");
        format!("mod-{name}")
    }
}

/// Existing package IDs remain unchanged. The reserved GitHub namespace
/// must agree with the independently verified repository ID at catalog review.
pub fn matches_repository_id(package_id: &str, repository_id: u64) -> bool {
    !package_id.starts_with(PREFIX)
        || ((1..=MAX_ID).contains(&repository_id)
            && package_id == format!("{PREFIX}r{repository_id}"))
}

/// New starter projects require the canonical numeric repository identity.
/// This checks syntax only; catalog review independently verifies the binding.
pub(crate) fn is_canonical_package_id(package_id: &str) -> bool {
    package_id
        .strip_prefix("github.repository.r")
        .and_then(|digits| digits.parse::<u64>().ok())
        .is_some_and(|id| matches_repository_id(package_id, id))
}

fn parse_repository(input: &str) -> Result<&str, RepositoryError> {
    let value = input.strip_prefix("https://github.com/").unwrap_or(input);
    let value = value.strip_suffix('/').unwrap_or(value);
    let value = value.strip_suffix(".git").unwrap_or(value);
    let (owner, name) = value.split_once('/').ok_or(RepositoryError::InvalidUrl)?;
    let owner_valid = (1..=39).contains(&owner.len())
        && owner.as_bytes()[0].is_ascii_alphanumeric()
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !owner.ends_with('-')
        && !owner.contains("--");
    let name_valid = (1..=100).contains(&name.len())
        && (name.as_bytes()[0].is_ascii_alphanumeric() || name.starts_with('_'))
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        && !name.ends_with('.');
    if !owner_valid || !name_valid {
        return Err(RepositoryError::InvalidUrl);
    }
    Ok(value)
}

fn parse_response(requested: &str, bytes: &[u8]) -> Result<ResolvedRepository, RepositoryError> {
    if bytes.len() > MAX_RESPONSE {
        return Err(RepositoryError::LookupFailed);
    }
    let repo: ResolvedRepository =
        serde_json::from_slice(bytes).map_err(|_| RepositoryError::LookupFailed)?;
    if repo.private {
        return Err(RepositoryError::NotPublic);
    }
    if !(1..=MAX_ID).contains(&repo.id) || !repo.full_name.eq_ignore_ascii_case(requested) {
        return Err(RepositoryError::LookupFailed);
    }
    Ok(repo)
}

fn parse_http_output(
    requested: &str,
    output: &[u8],
) -> Result<ResolvedRepository, RepositoryError> {
    // curl appends a newline and exactly three status digits after the body.
    let Some(body_end) = output.len().checked_sub(4) else {
        return Err(RepositoryError::LookupFailed);
    };
    let (body, status) = output.split_at(body_end);
    if body.len() > MAX_RESPONSE {
        return Err(RepositoryError::LookupFailed);
    }
    match status {
        b"\n200" => parse_response(requested, body),
        b"\n404" => Err(RepositoryError::NotPublic),
        b"\n403" | b"\n429" => Err(RepositoryError::RequestLimited),
        _ => Err(RepositoryError::LookupFailed),
    }
}

fn system_http_client() -> Result<PathBuf, RepositoryError> {
    // Use the OS-provided executable, never the project directory or PATH.
    #[cfg(windows)]
    let path = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .map(|root| root.join("System32").join("curl.exe"));
    #[cfg(not(windows))]
    let path = ["/usr/bin/curl", "/bin/curl"]
        .into_iter()
        .map(PathBuf::from)
        .find(|path| path.is_file());

    path.filter(|path| path.is_absolute() && path.is_file())
        .ok_or(RepositoryError::HttpUnavailable)
}

fn lookup_command(path: &std::path::Path, repository: &str) -> Command {
    let mut command = Command::new(path);
    // No shell, curl configuration file, credentials, netrc, redirect following,
    // or caller-selected origin. Keep normal HTTPS certificate verification.
    command
        .current_dir(path.parent().expect("absolute system executable"))
        .args([
            "--disable",
            "--silent",
            "--globoff",
            "--proto",
            "=https",
            "--no-location",
            "--no-netrc",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
        ])
        .arg(MAX_RESPONSE.to_string())
        .args([
            "--user-agent",
            "BraveModworks-SDK/0.1",
            "--header",
            "Accept: application/vnd.github+json",
            "--header",
            "X-GitHub-Api-Version: 2022-11-28",
            "--write-out",
            r"\n%{http_code}",
            "--url",
        ])
        .arg(format!("https://api.github.com/repos/{repository}"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Do not flash a console window when invoked by Developer Studio.
        command.creation_flags(0x0800_0000);
    }
    command
}

fn run_lookup(path: PathBuf, repository: &str) -> Result<Vec<u8>, RepositoryError> {
    let mut child = lookup_command(&path, repository)
        .spawn()
        .map_err(|_| RepositoryError::HttpUnavailable)?;
    let stdout = child.stdout.take().expect("piped output");
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        // Enforce the cap even when the peer omits Content-Length or the system
        // curl version does not limit streaming responses itself.
        stdout
            .take((MAX_RESPONSE + 5) as u64)
            .read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    });
    let deadline = Instant::now() + LOOKUP_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return reader
                    .join()
                    .map_err(|_| RepositoryError::LookupFailed)?
                    .map_err(|_| RepositoryError::LookupFailed);
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(RepositoryError::LookupFailed);
            }
        }
    }
}

/// Explicit developer operation only. Public HTTPS metadata; no GitHub
/// account, token, CLI login or browser-profile access is required.
pub fn resolve(input: &str) -> Result<ResolvedRepository, RepositoryError> {
    let repository = parse_repository(input)?;
    let output = run_lookup(system_http_client()?, repository)?;
    parse_http_output(repository, &output)
}

#[cfg(test)]
mod tests;
