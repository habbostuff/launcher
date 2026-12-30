//! The way to the launcher and back: queues with an end, and threads that are the only ones to touch the socket.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use super::heard::Heard;

/// Some minutes of a loud room. Past that the lines are lost, never the frames.
const QUEUE: usize = 512;
const HEARD: usize = 32;
const PORTRAITS: &str = "retratos";

enum Line {
    /// Which room this is: the last one is told again whenever the launcher comes back.
    Room(String),
    Said(String),
}

pub struct Channel {
    lines: SyncSender<Line>,
    heard: Receiver<Heard>,
}

impl Channel {
    #[cfg(any(unix, windows))]
    pub fn open(place: PathBuf) -> Option<Self> {
        let (lines, told) = sync_channel(QUEUE);
        let (hears, heard) = sync_channel(HEARD);
        let portraits = place.parent().map(|folder| folder.join(PORTRAITS)).unwrap_or_default();
        let ears = wire::Ears { portraits, hears };
        let spawned = std::thread::Builder::new().name("launcher".into()).spawn(move || wire::follow(&place, &told, &ears));
        spawned.map_err(|e| log::warn!("the launcher does not hear about the room: {e}")).ok()?;
        Some(Self { lines, heard })
    }

    #[cfg(not(any(unix, windows)))]
    pub fn open(_: PathBuf) -> Option<Self> {
        None
    }

    pub fn say(&self, line: String) {
        let _ = self.lines.try_send(Line::Said(line));
    }

    pub fn heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }

    pub fn place(&self, line: String) -> bool {
        self.lines.try_send(Line::Room(line)).is_ok()
    }
}

#[cfg(any(unix, windows))]
mod wire {
    use std::io::{BufRead, BufReader, Write};
    #[cfg(windows)]
    use std::net::{Ipv4Addr, TcpStream as Stream};
    #[cfg(unix)]
    use std::os::unix::net::UnixStream as Stream;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
    use std::time::Duration;

    use super::{Heard, Line};
    use crate::modules::client_launcher::heard;

    /// How often a silent room tries a lost launcher again, or makes sure that it is still there.
    const TRY_AGAIN: Duration = Duration::from_secs(1);
    const PATIENCE: Duration = Duration::from_secs(2);

    #[derive(Clone)]
    pub struct Ears {
        pub portraits: PathBuf,
        pub hears: SyncSender<Heard>,
    }

    impl Ears {
        /// Portraits are read and decoded here, never where the frames are drawn.
        fn listen(self, stream: Stream) {
            let _ = self.hears.send(Heard::Here);
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if let Some(heard) = heard::read(&line, &self.portraits)
                    && self.hears.send(heard).is_err()
                {
                    return;
                }
            }
            let _ = self.hears.send(Heard::Gone);
        }
    }

    #[cfg(unix)]
    fn reach(place: &Path) -> Option<Stream> {
        Stream::connect(place).ok()
    }

    /// The file holds the port and the word that opens it.
    #[cfg(windows)]
    fn reach(place: &Path) -> Option<Stream> {
        let told = std::fs::read_to_string(place).ok()?;
        let (port, word) = told.trim().split_once(' ')?;
        let mut stream = Stream::connect_timeout(&(Ipv4Addr::LOCALHOST, port.parse().ok()?).into(), PATIENCE).ok()?;
        stream.set_nodelay(true).ok()?;
        stream.write_all(format!("{word}\n").as_bytes()).ok()?;
        Some(stream)
    }

    fn call(place: &Path, ears: &Ears) -> Option<Stream> {
        let stream = reach(place)?;
        stream.set_write_timeout(Some(PATIENCE)).ok()?;
        let (back, ears) = (stream.try_clone().ok()?, ears.clone());
        std::thread::Builder::new().name("launcher_ears".into()).spawn(move || ears.listen(back)).ok()?;
        Some(stream)
    }

    /// Lives until the game closes. Without the launcher the lines are thrown away, so nothing piles up.
    pub fn follow(place: &Path, lines: &Receiver<Line>, ears: &Ears) {
        let mut stream = None::<Stream>;
        let mut room = None::<String>;
        loop {
            let line = lines.recv_timeout(TRY_AGAIN);
            if matches!(line, Err(RecvTimeoutError::Disconnected)) {
                return;
            }
            let is_new = stream.is_none();
            if is_new {
                stream = call(place, ears);
            }
            let text = match line {
                Ok(Line::Room(text)) => Some(room.insert(text).clone()),
                Ok(Line::Said(text)) => {
                    if is_new && let (Some(open), Some(room)) = (stream.as_mut(), &room) {
                        let _ = writeln!(open, "{room}");
                    }
                    Some(text)
                }
                Err(_) if is_new => room.clone(),
                Err(_) => Some(String::new()),
            };
            if let Some(text) = text
                && let Some(open) = stream.as_mut()
                && writeln!(open, "{text}").is_err()
            {
                stream = None;
            }
        }
    }
}

#[cfg(all(test, any(unix, windows)))]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};

    use super::*;

    #[cfg(unix)]
    mod door {
        use std::os::unix::net::{UnixListener, UnixStream};
        use std::path::Path;

        pub struct Door(UnixListener);

        impl Door {
            pub fn open(place: &Path) -> Self {
                Self(UnixListener::bind(place).expect("a door"))
            }

            pub fn next(&self) -> UnixStream {
                self.0.accept().expect("the game").0
            }
        }
    }

    #[cfg(windows)]
    mod door {
        use std::io::Read;
        use std::net::{TcpListener, TcpStream};
        use std::path::Path;

        pub struct Door(TcpListener);

        impl Door {
            pub fn open(place: &Path) -> Self {
                let door = TcpListener::bind("127.0.0.1:0").expect("a door");
                std::fs::write(place, format!("{} word", door.local_addr().expect("a port").port())).expect("written");
                Self(door)
            }

            pub fn next(&self) -> TcpStream {
                let (mut stream, _) = self.0.accept().expect("the game");
                let mut word = [0; 5];
                stream.read_exact(&mut word).expect("a word");
                assert_eq!(&word, b"word\n");
                stream
            }
        }
    }

    use door::Door;

    #[test]
    fn a_launcher_that_comes_back_hears_the_room_again() {
        let place = std::env::temp_dir().join(format!("habbostuff-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&place);
        let channel = Channel::open(place.clone()).expect("a channel");
        assert!(channel.place("room".into()), "nobody listens yet and the game goes on");
        for _ in 0..2 {
            let door = Door::open(&place);
            let stream = door.next();
            let mut lines = BufReader::new(stream).lines().filter(|line| line.as_ref().is_ok_and(|line| !line.is_empty()));
            assert_eq!(lines.next().expect("a line").expect("a line"), "room");
            channel.say("said".into());
            assert_eq!(lines.next().expect("a line").expect("a line"), "said");
            std::fs::remove_file(&place).expect("removed");
            drop((lines, door));
        }
    }

    fn next(channel: &Channel) -> Heard {
        let begun = Instant::now();
        loop {
            if let Some(heard) = channel.heard() {
                return heard;
            }
            assert!(begun.elapsed() < Duration::from_secs(5), "nothing was heard");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_launcher_answers_and_its_leaving_is_noticed() {
        let place = std::env::temp_dir().join(format!("habbostuff-back-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&place);
        let door = Door::open(&place);
        let channel = Channel::open(place.clone()).expect("a channel");
        let mut stream = door.next();
        assert!(matches!(next(&channel), Heard::Here));
        writeln!(stream, "what is this\n{{\"tipo\":\"tocador\",\"aberto\":true}}").expect("written");
        assert!(matches!(next(&channel), Heard::Player { is_open: true, .. }));
        drop((stream, door));
        assert!(matches!(next(&channel), Heard::Gone));
        std::fs::remove_file(&place).expect("removed");
    }

    #[test]
    fn a_full_queue_does_not_hold_the_game() {
        let (lines, _told) = sync_channel(1);
        let (_hears, heard) = sync_channel(1);
        let channel = Channel { lines, heard };
        assert!(channel.place("one".into()));
        assert!(!channel.place("two".into()));
        channel.say("three".into());
    }
}
