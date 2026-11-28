//! Declarative chooser preferences and a synthetic trusted-host request lifecycle.
//! No clipboard, filesystem, browser, or guest protocol access is provided.
use super::{invalid, SdkError};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TOKEN: AtomicU64 = AtomicU64::new(0);

pub const MAX_SELECTION: u8 = 16;
pub const MAX_SUGGESTIONS: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileChooserPolicy {
    pub schema_version: u32,
    pub show_recent_downloads: bool,
    pub offer_clipboard_images: bool,
    pub offer_copied_files: bool,
    pub max_recent_suggestions: u8,
}

impl FileChooserPolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1
            || (!self.show_recent_downloads
                && !self.offer_clipboard_images
                && !self.offer_copied_files)
            || self.max_recent_suggestions > MAX_SUGGESTIONS
            || self.show_recent_downloads != (self.max_recent_suggestions != 0)
        {
            return Err(invalid("invalid file chooser policy"));
        }
        Ok(self)
    }
}

/// All identities below are trusted host inputs, not guest-controlled handles.
/// A real adapter must attest their lifetimes and the initiating user gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub profile: u64,
    pub window: u64,
    pub frame: u64,
    pub document: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    SingleFile,
    MultipleFiles,
    Directory,
    SaveAs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub scope: Scope,
    pub native_request: u64,
    pub mode: Mode,
    pub private: bool,
    pub user_gesture: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Stock {
        superseded: Option<Token>,
    },
    Existing(Token),
    Open {
        token: Token,
        superseded: Option<Token>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    BrowseStock,
    Cancel,
    Recent { count: u8 },
    ClipboardImage,
    CopiedFiles { count: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    BrowseStock,
    Cancel,
    Recent { count: u8 },
    ClipboardImage,
    CopiedFiles { count: u8 },
}

/// One host-owned controller per attested, non-private profile/window pair.
/// There is no executable guest path. Tokens are process-local, not serialized.
/// Completion returns only a source/count decision, never file names or bytes.
/// The real adapter must separately validate selected file handles, accept
/// filters, and explicit user consent and deliver the original callback once.
pub struct ChooserSession {
    policy: FileChooserPolicy,
    profile: u64,
    window: u64,
    active: Option<(Token, Request)>,
    last_native_request: u64,
    revoked: bool,
}

impl ChooserSession {
    /// A declaration is not consent. This constructor is for trusted synthetic
    /// host use only; the caller must provide an independently reviewed grant.
    pub fn new(
        policy: FileChooserPolicy,
        profile: u64,
        window: u64,
        granted: bool,
    ) -> Result<Self, SdkError> {
        if !granted || profile == 0 || window == 0 {
            return Err(invalid("file chooser grant or scope missing"));
        }
        Ok(Self {
            policy: policy.validate()?,
            profile,
            window,
            active: None,
            last_native_request: 0,
            revoked: false,
        })
    }

    pub fn begin(&mut self, request: Request) -> Result<Start, SdkError> {
        if self.revoked
            || !request.user_gesture
            || request.scope.profile != self.profile
            || request.scope.window != self.window
            || request.scope.frame == 0
            || request.scope.document == 0
            || request.native_request == 0
        {
            return Ok(Start::Stock { superseded: None });
        }
        if let Some((token, active)) = self.active {
            if active == request {
                return Ok(Start::Existing(token));
            }
        }
        // Host request generations are strictly increasing for this controller,
        // even across navigation. Completed or superseded events cannot reopen.
        if request.native_request <= self.last_native_request {
            return Err(invalid("stale chooser request"));
        }
        let superseded = self.active.map(|(token, _)| token);
        if request.private || !matches!(request.mode, Mode::SingleFile | Mode::MultipleFiles) {
            self.last_native_request = request.native_request;
            self.active = None;
            return Ok(Start::Stock { superseded });
        }
        let previous = NEXT_TOKEN
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .map_err(|_| invalid("chooser token exhausted"))?;
        let token = Token(previous + 1);
        self.last_native_request = request.native_request;
        self.active = Some((token, request));
        Ok(Start::Open { token, superseded })
    }

    pub fn complete(
        &mut self,
        token: Token,
        scope: Scope,
        choice: Choice,
    ) -> Result<Decision, SdkError> {
        let (_, request) = self
            .active
            .filter(|(current, request)| *current == token && request.scope == scope)
            .ok_or_else(|| invalid("stale chooser completion"))?;
        let count_allowed = |count: u8| {
            count != 0
                && count <= MAX_SELECTION
                && (request.mode == Mode::MultipleFiles || count == 1)
        };
        let decision = match choice {
            Choice::BrowseStock => Decision::BrowseStock,
            Choice::Cancel => Decision::Cancel,
            Choice::Recent { count }
                if self.policy.show_recent_downloads
                    && count_allowed(count)
                    && count <= self.policy.max_recent_suggestions =>
            {
                Decision::Recent { count }
            }
            Choice::ClipboardImage if self.policy.offer_clipboard_images => {
                Decision::ClipboardImage
            }
            Choice::CopiedFiles { count }
                if self.policy.offer_copied_files && count_allowed(count) =>
            {
                Decision::CopiedFiles { count }
            }
            _ => return Err(invalid("file chooser source or selection refused")),
        };
        self.active = None;
        Ok(decision)
    }

    /// A host navigation, frame destruction, or cancellation invalidates only
    /// the matching scope. The returned token is the one cancellation owed.
    pub fn invalidate(&mut self, scope: Scope) -> Option<Token> {
        if self
            .active
            .is_some_and(|(_, request)| request.scope == scope)
        {
            self.active.take().map(|(token, _)| token)
        } else {
            None
        }
    }

    /// Window close, grant removal or adapter loss permanently disables this
    /// session; callers must cancel the returned request exactly once.
    pub fn revoke(&mut self) -> Option<Token> {
        self.revoked = true;
        self.active.take().map(|(token, _)| token)
    }
}
