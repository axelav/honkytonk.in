use std::{fs, process::Command};
use tempfile::TempDir;

fn site() -> TempDir {
    let site = tempfile::tempdir().unwrap();
    let root = site.path();
    for dir in [
        "md/notes/trip",
        "md/places",
        "md/pages",
        "templates",
        "static/img/trip",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for (file, title) in [
        ("notes/index", "First note"),
        ("notes/trip/index", "Trip overview"),
        ("notes/trip/day", "Day one"),
    ] {
        let markdown = format!(
            "---\ntitle: {title}\npublished_at: 2024-01-01T00:00:00Z\n---\n\n{title} body\n"
        );
        fs::write(root.join(format!("md/{file}.md")), markdown).unwrap();
    }
    for slug in ["now", "future"] {
        fs::write(root.join(format!("md/pages/{slug}.md")), slug).unwrap();
    }
    for template in ["note", "page"] {
        fs::write(
            root.join(format!("templates/{template}.html")),
            "{{ content | safe }}",
        )
        .unwrap();
    }
    fs::write(
        root.join("templates/listing.html"),
        "{% for item in items %}{{ item.frontmatter.title }};{% endfor %}",
    )
    .unwrap();
    fs::write(root.join("static/img/trip/photo.txt"), "old asset").unwrap();
    site
}

#[test]
fn collection_index_is_a_post_unless_it_describes_a_nested_listing() {
    let site = site();
    let build = Command::new(env!("CARGO_BIN_EXE_site_build"))
        .current_dir(site.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let read = |file: &str| fs::read_to_string(site.path().join("dist").join(file)).unwrap();
    let notes = read("notes/index.html");
    assert!(notes.contains("First note;"));
    assert!(notes.contains("Trip overview;"));
    assert!(read("notes/index/index.html").contains("First note body"));
    assert!(read("notes/trip/index/index.html").contains("Trip overview body"));
    let trip = read("notes/trip/index.html");
    assert!(trip.contains("Day one;"));
    assert!(!trip.contains("Trip overview;"));
    assert_eq!(read("img/trip/photo.txt"), "old asset");
}

#[cfg(feature = "preview")]
mod live {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{SocketAddr, TcpStream},
        process::{Child, Stdio},
        sync::mpsc::{self, Receiver},
        thread,
        time::{Duration, Instant},
    };
    use tungstenite::{client, Message, WebSocket};

    const DEADLINE: Duration = Duration::from_secs(5);

    struct Server(Child);

    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn lines(pipe: impl Read + Send + 'static) -> Receiver<String> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        rx
    }

    fn connect(addr: SocketAddr) -> TcpStream {
        let stream = TcpStream::connect_timeout(&addr, DEADLINE).unwrap();
        stream.set_read_timeout(Some(DEADLINE)).unwrap();
        stream
    }

    fn get(addr: SocketAddr, path: &str) -> String {
        let mut stream = connect(addr);
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
        response.split_once("\r\n\r\n").unwrap().1.to_owned()
    }

    fn await_reload(socket: &mut WebSocket<TcpStream>, visible: impl Fn() -> bool) {
        // Backends may deliver a late second event from an earlier save.
        let deadline = Instant::now() + DEADLINE;
        loop {
            assert_eq!(socket.read().unwrap(), Message::text("reload"));
            if visible() {
                return;
            }
            assert!(Instant::now() < deadline, "edit was not published");
        }
    }

    #[test]
    fn template_and_asset_saves_reload_without_losing_the_last_good_site() {
        let site = site();
        let root = site.path();
        let mut server = Server(
            Command::new(env!("CARGO_BIN_EXE_dev"))
                .arg("0")
                .current_dir(root)
                .env("TMPDIR", root)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let stdout = lines(server.0.stdout.take().unwrap());
        let stderr = lines(server.0.stderr.take().unwrap());
        let addr = loop {
            let line = stdout
                .recv_timeout(DEADLINE)
                .expect("preview did not start");
            if let Some(addr) = line.strip_prefix("Dev server running at http://") {
                break addr.parse().unwrap();
            }
        };
        let reload = || {
            client(format!("ws://{addr}/__reload"), connect(addr))
                .unwrap()
                .0
        };
        let mut idle = reload();
        idle.close(None).unwrap();
        assert!(matches!(idle.read().unwrap(), Message::Close(_)));
        assert!(get(addr, "/now").contains("<p>now</p>"));
        let mut socket = reload();
        fs::write(
            root.join("templates/page.html"),
            "new: {{ content | safe }}",
        )
        .unwrap();
        await_reload(&mut socket, || {
            get(addr, "/now").contains("new: <p>now</p>")
        });

        fs::write(root.join("md/notes/index.md"), "invalid frontmatter").unwrap();
        // Wait for the rejected edit, not an arbitrary delay before requesting the old pages.
        while !stderr
            .recv_timeout(DEADLINE)
            .expect("invalid edit wasn't reported")
            .contains("Build error:")
        {}
        assert!(get(addr, "/notes/index").contains("First note body"));
        assert!(get(addr, "/future").contains("new: <p>future</p>"));

        // An asset edit still notifies connected browsers while Markdown is invalid.
        let mut socket = reload();
        fs::write(root.join("static/img/trip/photo.txt"), "fresh asset").unwrap();
        await_reload(&mut socket, || {
            get(addr, "/img/trip/photo.txt") == "fresh asset"
        });

        #[cfg(unix)]
        {
            // Gate a successful rebuild on a real Markdown read. An old page
            // must still be complete and available halfway through rendering.
            let fifo = root.join("next-page");
            assert!(Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success());
            let future = root.join("md/pages/future.md");
            fs::rename(fifo, &future).unwrap();
            fs::remove_file(root.join("md/notes/index.md")).unwrap();
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let _ = tx.send(fs::File::options().write(true).open(future));
            });
            let mut writer = rx
                .recv_timeout(DEADLINE)
                .expect("rebuild did not reach future.md")
                .unwrap();
            assert!(get(addr, "/notes").contains("First note;"));
            assert!(get(addr, "/future").contains("new: <p>future</p>"));
            writer.write_all(b"tomorrow").unwrap();
            drop(writer);
        }
        #[cfg(not(unix))]
        fs::remove_file(root.join("md/notes/index.md")).unwrap();
        await_reload(&mut socket, || !get(addr, "/notes").contains("First note;"));
        #[cfg(unix)]
        assert!(get(addr, "/future").contains("new: <p>tomorrow</p>"));
    }
}
