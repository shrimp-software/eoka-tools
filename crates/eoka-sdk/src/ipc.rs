use std::io;

use crate::session;

#[cfg(unix)]
pub type ClientStream = tokio::net::UnixStream;
#[cfg(unix)]
pub type ServerStream = tokio::net::UnixStream;

#[cfg(windows)]
pub type ClientStream = tokio::net::windows::named_pipe::NamedPipeClient;
#[cfg(windows)]
pub type ServerStream = tokio::net::windows::named_pipe::NamedPipeServer;

#[cfg(unix)]
pub async fn connect(session_name: &str) -> io::Result<ClientStream> {
    tokio::net::UnixStream::connect(session::trusted_socket_path(session_name)?).await
}

#[cfg(unix)]
pub fn is_listening(session_name: &str) -> bool {
    session::trusted_socket_path(session_name)
        .is_ok_and(|path| std::os::unix::net::UnixStream::connect(path).is_ok())
}

#[cfg(unix)]
pub struct Listener {
    inner: tokio::net::UnixListener,
}

#[cfg(unix)]
impl Listener {
    pub fn bind(session_name: &str) -> io::Result<Self> {
        let path = session::trusted_socket_path(session_name)?;
        let _ = std::fs::remove_file(&path);
        Ok(Self {
            inner: tokio::net::UnixListener::bind(path)?,
        })
    }

    pub async fn accept(&mut self) -> io::Result<ServerStream> {
        self.inner.accept().await.map(|(stream, _)| stream)
    }
}

#[cfg(windows)]
pub async fn connect(session_name: &str) -> io::Result<ClientStream> {
    let name = session::trusted_socket_path(session_name)?;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
    let client = loop {
        match tokio::net::windows::named_pipe::ClientOptions::new().open(&name) {
            Err(error)
                if error.raw_os_error() == Some(windows::PIPE_BUSY)
                    && tokio::time::Instant::now() < deadline =>
            {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            result => break result?,
        }
    };
    windows::verify_server(&client, session_name)?;
    Ok(client)
}

#[cfg(windows)]
pub fn is_listening(session_name: &str) -> bool {
    session::trusted_socket_path(session_name).is_ok_and(|name| windows::exists(&name))
}

#[cfg(windows)]
pub struct Listener {
    name: std::path::PathBuf,
    next: ServerStream,
}

#[cfg(windows)]
impl Listener {
    pub fn bind(session_name: &str) -> io::Result<Self> {
        let name = session::trusted_socket_path(session_name)?;
        let next = windows::create(&name, true)?;
        Ok(Self { name, next })
    }

    pub async fn accept(&mut self) -> io::Result<ServerStream> {
        self.next.connect().await?;
        let following = windows::create(&self.name, false)?;
        Ok(std::mem::replace(&mut self.next, following))
    }
}

#[cfg(windows)]
mod windows {
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_PIPE_BUSY, ERROR_SEM_TIMEOUT, HANDLE};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows_sys::Win32::System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW};

    const OWNER_ONLY: &str = "D:P(A;;GA;;;OW)(A;;GA;;;SY)";

    struct Descriptor(PSECURITY_DESCRIPTOR);

    impl Drop for Descriptor {
        #[expect(unsafe_code, reason = "frees the descriptor the conversion allocated")]
        fn drop(&mut self) {
            unsafe {
                LocalFree(self.0.cast());
            }
        }
    }

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        text.encode_wide().chain(Some(0)).collect()
    }

    #[expect(
        unsafe_code,
        reason = "builds the pipe's owner-only security descriptor and passes it to CreateNamedPipeW"
    )]
    pub(super) fn create(name: &Path, first: bool) -> io::Result<NamedPipeServer> {
        let sddl = wide(std::ffi::OsStr::new(OWNER_ONLY));
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let converted = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &raw mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if converted == 0 {
            return Err(io::Error::last_os_error());
        }
        let descriptor = Descriptor(descriptor);
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>())
                .map_err(io::Error::other)?,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first)
            .reject_remote_clients(true);
        unsafe { options.create_with_security_attributes_raw(name, (&raw mut attributes).cast()) }
    }

    #[expect(
        unsafe_code,
        reason = "asks Windows which process serves a pipe handle this function borrows"
    )]
    pub(super) fn verify_server(client: &NamedPipeClient, session_name: &str) -> io::Result<()> {
        let mut server = 0u32;
        let found = unsafe {
            GetNamedPipeServerProcessId(client.as_raw_handle() as HANDLE, &raw mut server)
        };
        if found == 0 {
            return Err(io::Error::last_os_error());
        }
        let recorded = std::fs::read_to_string(super::session::pid_path(session_name))
            .ok()
            .and_then(|pid| pid.trim().parse::<u32>().ok());
        if recorded == Some(server) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Session {session_name} pipe is served by process {server}, not its daemon"
                ),
            ))
        }
    }

    pub(super) const PIPE_BUSY: i32 = ERROR_PIPE_BUSY as i32;

    #[expect(unsafe_code, reason = "waits on a pipe name this function owns")]
    pub(super) fn exists(name: &Path) -> bool {
        let name = wide(name.as_os_str());
        if unsafe { WaitNamedPipeW(name.as_ptr(), 1) } != 0 {
            return true;
        }
        io::Error::last_os_error().raw_os_error() == Some(ERROR_SEM_TIMEOUT as i32)
    }
}
