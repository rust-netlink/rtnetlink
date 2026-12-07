// SPDX-License-Identifier: MIT

//! Named network namespace paths and helpers.

use std::{fs::File, path::Path};

use crate::Error;

pub(crate) const NETNS_PATH: &str = "/run/netns/";
#[cfg(test)]
pub(crate) const SELF_NS_PATH: &str = "/proc/self/ns/net";
pub(super) const NONE_FS: &str = "none";

pub(super) const THREAD_SELF_NS_PATH: &str = "/proc/thread-self/ns/net";
const NETNS_NAME_MAX: usize = 255;

pub(super) fn validate_netns_name(name: &str) -> Result<(), Error> {
    let problem = if name.is_empty() {
        Some("name is empty")
    } else if name.len() > NETNS_NAME_MAX {
        Some("name is too long")
    } else if name.contains('/') {
        Some("name contains '/'")
    } else if name == "." || name == ".." {
        Some("name is a relative path component")
    } else if name.contains('\0') {
        Some("name contains a null byte")
    } else {
        None
    };

    match problem {
        Some(problem) => Err(Error::NamespaceError(format!(
            "Invalid network namespace name {name:?}: {problem}"
        ))),
        None => Ok(()),
    }
}

pub(super) fn open_named_netns(name: &str) -> Result<File, Error> {
    validate_netns_name(name)?;
    let path = Path::new(NETNS_PATH).join(name);
    File::open(&path).map_err(|e| {
        Error::NamespaceIoError(format!(
            "failed to open network namespace {}: {e}",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{open_named_netns, validate_netns_name};
    use crate::Error;

    #[test]
    fn validates_network_namespace_names() {
        assert!(validate_netns_name("test-ns").is_ok());
        assert!(validate_netns_name(&"a".repeat(255)).is_ok());

        for name in ["", "/absolute", "../escape", "a/b", ".", ".."] {
            assert!(
                validate_netns_name(name).is_err(),
                "accepted invalid namespace name {name:?}"
            );
        }
        assert!(validate_netns_name(&"a".repeat(256)).is_err());
        assert!(validate_netns_name("nul\0byte").is_err());
    }

    #[test]
    fn invalid_names_expose_the_reason() {
        let error = validate_netns_name("/absolute").unwrap_err();
        match error {
            Error::NamespaceError(message) => {
                assert!(message.contains("\"/absolute\""));
                assert!(message.contains("contains '/'"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn opening_a_missing_namespace_reports_path_and_errno() {
        let name = format!("rtnetlink-missing-{}", std::process::id());
        let path = Path::new(super::NETNS_PATH).join(&name);

        let error = open_named_netns(&name).unwrap_err();
        match error {
            Error::NamespaceIoError(message) => {
                assert!(message.contains(&path.display().to_string()));
                assert!(message.contains("No such file or directory"));
                assert!(message.contains("os error 2"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }
}
