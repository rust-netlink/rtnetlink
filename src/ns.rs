// SPDX-License-Identifier: MIT

use std::{
    fs::File,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

use futures_channel::oneshot;
use nix::{
    errno::Errno,
    fcntl::{Flock, FlockArg, OFlag},
    sched::CloneFlags,
    sys::stat::Mode,
    unistd::gettid,
};

use crate::Error;

// if "only" smol or smol+tokio were enabled, we use smol because
// it doesn't require an active tokio runtime - just to be sure.
#[cfg(feature = "smol_socket")]
async fn try_spawn_blocking<F, R>(fut: F) -> R
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    async_global_executor::spawn_blocking(fut).await
}

// only tokio enabled, so use tokio
#[cfg(all(not(feature = "smol_socket"), feature = "tokio_socket"))]
async fn try_spawn_blocking<F, R>(fut: F) -> R
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    match tokio::task::spawn_blocking(fut).await {
        Ok(v) => v,
        Err(err) => {
            std::panic::resume_unwind(err.into_panic());
        }
    }
}

// neither smol nor tokio - just run blocking op directly.
// hopefully not too blocking...
#[cfg(all(not(feature = "smol_socket"), not(feature = "tokio_socket")))]
async fn try_spawn_blocking<F, R>(fut: F) -> R
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    fut()
}

pub const NETNS_PATH: &str = "/run/netns/";
pub const SELF_NS_PATH: &str = "/proc/self/ns/net";
pub const NONE_FS: &str = "none";

const THREAD_SELF_NS_PATH: &str = "/proc/thread-self/ns/net";
const NETNS_NAME_MAX: usize = 255;

pub(crate) fn validate_netns_name(name: &str) -> Result<(), Error> {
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

#[non_exhaustive]
pub struct NetworkNamespace();

impl NetworkNamespace {
    /// Add a new network namespace.
    ///
    /// This is equivalent to `ip netns add NS_NAME`. It requires
    /// `CAP_SYS_ADMIN` in the relevant user namespace.
    ///
    /// The namespace is created by a one-shot dedicated OS thread, so this
    /// method is safe to call from a multithreaded async runtime. The
    /// namespace is bind-mounted at `/run/netns/<name>` and persists until
    /// [`NetworkNamespace::del()`] is called.
    ///
    /// Dropping the returned future does not cancel namespace creation. The
    /// operation may still complete, and the namespace must then be deleted.
    pub async fn add(ns_name: impl AsRef<str>) -> Result<(), Error> {
        let ns_name = ns_name.as_ref();
        validate_netns_name(ns_name)?;
        let ns_name = ns_name.to_owned();
        let (tx, rx) = oneshot::channel();

        std::thread::Builder::new()
            .name("rtnetlink-netns".to_string())
            .spawn(move || {
                let result = NetworkNamespace::create_namespace(ns_name);
                let _ = tx.send(result);
            })
            .map_err(|e| {
                Error::NamespaceError(format!(
                    "Failed to spawn namespace creation thread: {e}"
                ))
            })?;

        rx.await.map_err(|e| {
            Error::NamespaceError(format!(
                "Namespace creation thread exited without reporting a result: {e}"
            ))
        })?
    }

    /// Remove a network namespace
    /// This is equivalent to `ip netns del NS_NAME`.
    pub async fn del(ns_name: impl AsRef<str>) -> Result<(), Error> {
        let ns_name = ns_name.as_ref();
        validate_netns_name(ns_name)?;
        let netns_path = Path::new(NETNS_PATH).join(ns_name);

        try_spawn_blocking(move || {
            if nix::mount::umount2(
                &netns_path,
                nix::mount::MntFlags::MNT_DETACH,
            )
            .is_err()
            {
                let err_msg = String::from(
                    "Namespace unmount failed (are you running as root?)",
                );
                return Err(Error::NamespaceError(err_msg));
            }

            if nix::unistd::unlink(&netns_path).is_err() {
                let err_msg = String::from(
                    "Namespace file remove failed (are you running as root?)",
                );
                return Err(Error::NamespaceError(err_msg));
            }

            Ok(())
        })
        .await
    }

    fn create_namespace(ns_name: String) -> Result<(), Error> {
        validate_netns_name(&ns_name)?;
        let netns_path = Path::new(NETNS_PATH).join(ns_name);

        NetworkNamespace::prepare_netns_dir()?;

        let open_flags =
            OFlag::O_RDONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_CLOEXEC;
        let _netns_file =
            nix::fcntl::open(&netns_path, open_flags, Mode::empty()).map_err(
                |e| {
                    Error::NamespaceError(format!(
                        "Failed to create namespace file {}: {e}",
                        netns_path.display()
                    ))
                },
            )?;
        let mut cleanup = NamespaceFileCleanup::new(netns_path.clone());

        if let Err(e) = nix::sched::unshare(CloneFlags::CLONE_NEWNET) {
            return Err(Error::NamespaceError(format!(
                "Failed to create network namespace: {e}"
            )));
        }

        let (_thread_netns, thread_netns_path) =
            NetworkNamespace::open_thread_netns()?;

        if let Err(e) = nix::mount::mount(
            Some(&thread_netns_path),
            &netns_path,
            Some(Path::new(NONE_FS)),
            nix::mount::MsFlags::MS_BIND,
            None::<&Path>,
        ) {
            return Err(Error::NamespaceError(format!(
                "Failed to bind thread network namespace to {}: {e}",
                netns_path.display()
            )));
        }

        cleanup.mark_mounted();
        cleanup.persist();
        Ok(())
    }

    fn prepare_netns_dir() -> Result<(), Error> {
        let dir_path = Path::new(NETNS_PATH);
        let mut mkdir_mode = Mode::empty();

        mkdir_mode.insert(Mode::S_IRWXU);
        mkdir_mode.insert(Mode::S_IRGRP);
        mkdir_mode.insert(Mode::S_IXGRP);
        mkdir_mode.insert(Mode::S_IROTH);
        mkdir_mode.insert(Mode::S_IXOTH);

        if let Err(e) = nix::unistd::mkdir(dir_path, mkdir_mode) {
            if e != Errno::EEXIST {
                log::error!("mkdir error: {}", e);
                return Err(Error::NamespaceError(format!(
                    "Failed to create {}: {e}",
                    dir_path.display()
                )));
            }
        }

        let lock_file = File::open(dir_path).map_err(|e| {
            Error::NamespaceError(format!(
                "Failed to open {} for locking: {e}",
                dir_path.display()
            ))
        })?;
        let _lock = match Flock::lock(lock_file, FlockArg::LockExclusive) {
            Ok(lock) => Some(lock),
            Err(e) => {
                log::warn!(
                    "Could not lock {}; continuing without serialized mount \
                     setup: {}",
                    dir_path.display(),
                    e.1
                );
                None
            }
        };

        NetworkNamespace::prepare_mount_propagation(dir_path)
    }

    fn prepare_mount_propagation(dir_path: &Path) -> Result<(), Error> {
        let none_fs = Path::new(&NONE_FS);
        let empty_path = Path::new("");
        let mut made_netns_run_dir_mount = false;

        loop {
            match nix::mount::mount(
                Some(empty_path),
                dir_path,
                Some(none_fs),
                nix::mount::MsFlags::MS_SHARED | nix::mount::MsFlags::MS_REC,
                None::<&Path>,
            ) {
                Ok(()) => return Ok(()),
                Err(Errno::EINVAL) if !made_netns_run_dir_mount => {
                    if let Err(e) = nix::mount::mount(
                        Some(dir_path),
                        dir_path,
                        Some(none_fs),
                        nix::mount::MsFlags::MS_BIND
                            | nix::mount::MsFlags::MS_REC,
                        None::<&Path>,
                    ) {
                        return Err(Error::NamespaceError(format!(
                            "Failed to bind mount {}: {e}",
                            dir_path.display()
                        )));
                    }

                    if let Err(e) = nix::mount::mount(
                        Some(dir_path),
                        dir_path,
                        Some(none_fs),
                        nix::mount::MsFlags::MS_PRIVATE
                            | nix::mount::MsFlags::MS_REC,
                        None::<&Path>,
                    ) {
                        return Err(Error::NamespaceError(format!(
                            "Failed to make {} private: {e}",
                            dir_path.display()
                        )));
                    }

                    made_netns_run_dir_mount = true;
                }
                Err(e) => {
                    return Err(Error::NamespaceError(format!(
                        "Failed to make {} shared: {e}",
                        dir_path.display()
                    )));
                }
            }
        }
    }

    fn open_thread_netns() -> Result<(OwnedFd, PathBuf), Error> {
        let open_flags = OFlag::O_RDONLY | OFlag::O_CLOEXEC;
        let thread_self_path = PathBuf::from(THREAD_SELF_NS_PATH);

        match nix::fcntl::open(&thread_self_path, open_flags, Mode::empty()) {
            Ok(fd) => Ok((fd, thread_self_path)),
            Err(thread_self_error) => {
                let fallback_path = PathBuf::from(format!(
                    "/proc/self/task/{}/ns/net",
                    gettid()
                ));
                match nix::fcntl::open(
                    &fallback_path,
                    open_flags,
                    Mode::empty(),
                ) {
                    Ok(fd) => Ok((fd, fallback_path)),
                    Err(fallback_error) => Err(Error::NamespaceError(format!(
                        "Failed to open current thread's network \
                             namespace: {thread_self_path:?}: \
                             {thread_self_error}; {fallback_path:?}: \
                             {fallback_error}"
                    ))),
                }
            }
        }
    }
}

struct NamespaceFileCleanup {
    path: PathBuf,
    mounted: bool,
    active: bool,
}

impl NamespaceFileCleanup {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            mounted: false,
            active: true,
        }
    }

    fn mark_mounted(&mut self) {
        self.mounted = true;
    }

    fn persist(mut self) {
        self.active = false;
    }
}

impl Drop for NamespaceFileCleanup {
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        if self.mounted {
            if let Err(e) = nix::mount::umount2(
                &self.path,
                nix::mount::MntFlags::MNT_DETACH,
            ) {
                log::error!(
                    "Failed to unmount namespace file {} during cleanup: {}",
                    self.path.display(),
                    e
                );
            }
        }

        if let Err(e) = nix::unistd::unlink(&self.path) {
            log::error!(
                "Failed to remove namespace file {} during cleanup: {}",
                self.path.display(),
                e
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs::metadata,
        os::unix::fs::MetadataExt,
        path::{Path, PathBuf},
    };

    use super::{
        validate_netns_name, NetworkNamespace, NETNS_PATH, THREAD_SELF_NS_PATH,
    };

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

    fn namespace_id(path: &Path) -> (u64, u64) {
        let metadata = metadata(path).unwrap();
        (metadata.dev(), metadata.ino())
    }

    struct TestNamespace {
        path: PathBuf,
    }

    impl Drop for TestNamespace {
        fn drop(&mut self) {
            let _ = nix::mount::umount2(
                &self.path,
                nix::mount::MntFlags::MNT_DETACH,
            );
            let _ = nix::unistd::unlink(&self.path);
        }
    }

    #[cfg_attr(not(feature = "test_as_root"), ignore)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn add_is_safe_in_multithreaded_runtime() {
        let ns_name = format!("rtnetlink-ns-test-{}", std::process::id());
        let netns_path = Path::new(NETNS_PATH).join(&ns_name);
        let _cleanup = TestNamespace {
            path: netns_path.clone(),
        };
        let caller_namespace = namespace_id(Path::new(THREAD_SELF_NS_PATH));

        NetworkNamespace::add(&ns_name).await.unwrap();

        assert_eq!(
            caller_namespace,
            namespace_id(Path::new(THREAD_SELF_NS_PATH))
        );
        assert_ne!(caller_namespace, namespace_id(&netns_path));

        assert!(NetworkNamespace::add(&ns_name).await.is_err());
        assert_ne!(caller_namespace, namespace_id(&netns_path));

        NetworkNamespace::del(&ns_name).await.unwrap();
        assert!(!netns_path.exists());
    }

    #[cfg_attr(not(feature = "test_as_root"), ignore)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_namespace_add_is_safe() {
        let suffix = std::process::id();
        let first_name = format!("rtnetlink-ns-concurrent-{suffix}-1");
        let second_name = format!("rtnetlink-ns-concurrent-{suffix}-2");
        let first_path = Path::new(NETNS_PATH).join(&first_name);
        let second_path = Path::new(NETNS_PATH).join(&second_name);
        let _first_cleanup = TestNamespace {
            path: first_path.clone(),
        };
        let _second_cleanup = TestNamespace {
            path: second_path.clone(),
        };
        let caller_namespace = namespace_id(Path::new(THREAD_SELF_NS_PATH));

        let (first_result, second_result) = tokio::join!(
            NetworkNamespace::add(&first_name),
            NetworkNamespace::add(&second_name)
        );
        first_result.unwrap();
        second_result.unwrap();

        assert_eq!(
            caller_namespace,
            namespace_id(Path::new(THREAD_SELF_NS_PATH))
        );
        let first_namespace = namespace_id(&first_path);
        let second_namespace = namespace_id(&second_path);
        assert_ne!(caller_namespace, first_namespace);
        assert_ne!(caller_namespace, second_namespace);
        assert_ne!(first_namespace, second_namespace);
    }
}
