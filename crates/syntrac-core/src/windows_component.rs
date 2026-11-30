//! Which programs are Microsoft's own, judged by EVIDENCE and never by a list of files (docs/ALERTS-PLAN.md, slice Q). Windows
//! already ships that knowledge as signatures and catalogs, and the collector reads them. All three must agree:
//!
//! - the signature is valid, the signer is one Microsoft ships Windows and its own products with, AND the certificate chain ends
//!   at a Microsoft root (the signer's NAME alone could come from any certificate this machine was told to trust);
//! - the file sits in a protected folder of the Windows drive, so putting it there needed administrator rights.
//!
//! It only ever quiets the "new program" finding. Start entries, changed files, usage and the patterns still look at these programs:
//! a genuine Windows program can be used to run something else.

use crate::exe_identity::{FileFacts, SignatureStatus};
use crate::folder_protection::is_protected_on_system_drive;

/// Compared whole and without regard to case. "Microsoft Windows Hardware Compatibility Publisher" is deliberately absent: it signs
/// other makers' drivers.
const SIGNERS: &[&str] = &[
    "microsoft windows",
    "microsoft windows publisher",
    "microsoft corporation",
    "microsoft 3rd party application component",
    "microsoft windows third party application component",
    "microsoft dynamic code publisher",
];

fn signed_in_microsofts_name(facts: &FileFacts) -> bool {
    facts.signature.status == SignatureStatus::Valid
        && facts
            .signature
            .signer
            .as_deref()
            .is_some_and(|signer| SIGNERS.iter().any(|known| signer.trim().eq_ignore_ascii_case(known)))
}

/// The file says it is Microsoft's and the root of its certificate chain has not been looked at yet (a reading made before
/// SYNTRAC recorded it): it has to be read again before anything is decided.
pub fn awaits_root_check(facts: &FileFacts) -> bool {
    signed_in_microsofts_name(facts) && facts.signature.microsoft_root.is_none()
}

/// `system_drive` is the Windows drive (`folder_protection::system_drive`).
pub fn is_windows_component(path: &str, facts: &FileFacts, system_drive: &str) -> bool {
    signed_in_microsofts_name(facts)
        && facts.signature.microsoft_root == Some(true)
        && is_protected_on_system_drive(path, system_drive)
}
