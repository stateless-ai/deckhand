//! The Unix socket the reporter writes to.

use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use deckhand_protocol::{MAX_LINE, Message};

/// The reporter writes its line at once. Anyone slower is dropped, so that one
/// stuck sender cannot hold up the others.
const READ_LIMIT: Duration = Duration::from_millis(250);

/// Starts listening. Fails when another copy of the app already does.
pub fn bind(path: &Path) -> io::Result<UnixListener> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "the socket has no folder"))?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    fs::set_permissions(folder, Permissions::from_mode(0o700))?;

    match fs::symlink_metadata(path) {
        Ok(found) if !found.file_type().is_socket() => {
            let text = "something else is in the socket's place";
            return Err(io::Error::new(ErrorKind::AlreadyExists, text));
        }
        Ok(_) if UnixStream::connect(path).is_ok() => {
            let text = "another copy of the app is already listening";
            return Err(io::Error::new(ErrorKind::AddrInUse, text));
        }
        // Left behind by a copy that is gone.
        Ok(_) => fs::remove_file(path)?,
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))?;
    Ok(listener)
}

/// Hands every message to `receive`, for as long as the app runs. Problems are
/// logged without the contents of the message.
pub fn listen(listener: &UnixListener, mut receive: impl FnMut(Message)) {
    loop {
        let result = listener
            .accept()
            .and_then(|(stream, _)| read_message(stream));
        match result {
            Ok(Some(message)) => receive(message),
            Ok(None) => {}
            Err(error) => {
                eprintln!("Dropped a message: {error}");
                // Out of file handles, for example. Do not spin.
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// None when the sender only looked whether someone listens.
fn read_message(mut stream: UnixStream) -> io::Result<Option<Message>> {
    if !is_same_user(&stream)? {
        let text = "it came from another user";
        return Err(io::Error::new(ErrorKind::PermissionDenied, text));
    }
    stream.set_nonblocking(true)?;
    let deadline = Instant::now() + READ_LIMIT;
    let mut line = Vec::new();
    let mut part = [0; 8 * 1024];
    while !line.ends_with(b"\n") {
        wait_for_data(&stream, deadline)?;
        let count = match stream.read(&mut part) {
            Err(error) if error.kind() == ErrorKind::WouldBlock => continue,
            result => result?,
        };
        if count == 0 {
            break;
        }
        line.extend_from_slice(part.get(..count).unwrap_or_default());
        if line.len() > MAX_LINE {
            return Err(io::Error::new(ErrorKind::InvalidData, "it is too long"));
        }
    }
    if line.is_empty() {
        return Ok(None);
    }
    serde_json::from_slice(&line).map(Some).map_err(|error| {
        // The error's own text can quote the message.
        let text = format!("it is not readable, at column {}", error.column());
        io::Error::new(ErrorKind::InvalidData, text)
    })
}

/// A read timeout would be simpler, but macOS refuses to set one once the
/// sender has hung up, and the reporter hangs up at once.
fn wait_for_data(stream: &UnixStream, deadline: Instant) -> io::Result<()> {
    let left = deadline.saturating_duration_since(Instant::now());
    let left = libc::c_int::try_from(left.as_millis()).unwrap_or(libc::c_int::MAX);
    let mut wanted = libc::pollfd {
        fd: stream.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `wanted` is one valid entry, and its descriptor is open while
    // `stream` lives.
    match unsafe { libc::poll(&raw mut wanted, 1, left) } {
        0 => Err(io::Error::new(ErrorKind::TimedOut, "it took too long")),
        count if count > 0 => Ok(()),
        _ => match io::Error::last_os_error() {
            error if error.kind() == ErrorKind::Interrupted => Ok(()),
            error => Err(error),
        },
    }
}

fn is_same_user(stream: &UnixStream) -> io::Result<bool> {
    let (mut user, mut group) = (0, 0);
    // SAFETY: the descriptor is open while `stream` lives, and both pointers
    // are to numbers of the right type.
    let (result, me) = unsafe {
        (
            libc::getpeereid(stream.as_raw_fd(), &raw mut user, &raw mut group),
            libc::geteuid(),
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(user == me)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, channel};

    const GOOD: &str = r#"{"v":1,"at":1,"tool":"claude","event":"Stop","session_id":"good","cwd":"/p","background":false}"#;
    const SOON: Duration = Duration::from_secs(5);

    fn socket(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("dl-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder.join("s.sock")
    }

    fn start(path: &Path) -> Receiver<Message> {
        let listener = bind(path).expect("a socket");
        let (sender, receiver) = channel();
        thread::spawn(move || {
            listen(&listener, |message| {
                let _ = sender.send(message);
            });
        });
        receiver
    }

    fn send(path: &Path, text: &[u8]) {
        let mut stream = UnixStream::connect(path).expect("someone listens");
        // The listener may hang up on junk before it is all written.
        let _ = stream.write_all(text);
    }

    #[test]
    fn only_the_user_can_reach_it() {
        let path = socket("mode");
        let _listener = bind(&path).expect("a socket");
        let mode =
            |path: &Path| fs::metadata(path).expect("it exists").permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().expect("a folder")), 0o700);
    }

    #[test]
    fn a_leftover_socket_is_replaced_and_one_in_use_is_not() {
        let path = socket("left");
        drop(bind(&path).expect("a socket"));
        // A program that another test starts at the same instant can inherit
        // the socket, and holds it until it ends.
        let began = Instant::now();
        let _running = loop {
            match bind(&path) {
                Ok(listener) => break listener,
                Err(error) => assert!(began.elapsed() < SOON, "not replaced: {error}"),
            }
            thread::sleep(Duration::from_millis(20));
        };
        let second = bind(&path).expect_err("it is in use");
        assert_eq!(second.kind(), ErrorKind::AddrInUse);
    }

    #[test]
    fn another_kind_of_file_is_left_alone() {
        let path = socket("file");
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(&path, "mine").expect("a file");
        assert!(bind(&path).is_err());
        assert_eq!(fs::read_to_string(&path).expect("still there"), "mine");
    }

    #[test]
    fn junk_does_not_stop_it() {
        let path = socket("junk");
        let messages = start(&path);
        send(&path, b"");
        send(&path, b"not json\n");
        send(&path, b"{\"v\":1");
        send(&path, &[0xff; 10]);
        send(&path, &vec![b'x'; MAX_LINE * 3]);
        // Connected, and then silent.
        let _silent = UnixStream::connect(&path).expect("someone listens");
        send(&path, GOOD.as_bytes());
        let message = messages.recv_timeout(SOON).expect("the good one arrives");
        assert_eq!(message.session_id, "good");
        assert!(messages.try_recv().is_err());
    }

    #[test]
    fn many_at_once() {
        let path = socket("many");
        let messages = start(&path);
        thread::scope(|scope| {
            for _ in 0..50 {
                scope.spawn(|| send(&path, format!("{GOOD}\n").as_bytes()));
            }
        });
        for _ in 0..50 {
            messages.recv_timeout(SOON).expect("all of them arrive");
        }
    }
}
