use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::app::preferences::Preferences;
use crate::stream_mode::streamer::Captions;
use crate::translate_mode::translate::Translation;

const ADDRESS: &str = "127.0.0.1:7878";
const PAGE: &str = include_str!("../../assets/overlay.html");

struct Feed {
    latest: Mutex<Value>,
    changed: Condvar,
}

pub struct Overlay {
    feed: Arc<Feed>,
    next_id: u64,
}

impl Overlay {
    pub fn start() -> Result<Self, String> {
        let listener = TcpListener::bind(ADDRESS).map_err(|error| {
            t!("error.overlay_port", address = ADDRESS, error = error).to_string()
        })?;

        let feed = Arc::new(Feed {
            latest: Mutex::new(json!({ "id": 0 })),
            changed: Condvar::new(),
        });
        let shared = feed.clone();

        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let _ = respond(connection, &shared);
            }
        });

        Ok(Self { feed, next_id: 1 })
    }

    pub fn url() -> String {
        format!("http://{ADDRESS}")
    }

    pub fn show(&mut self, captions: &Captions) {
        let subtitle = captions.subtitle.as_ref();
        let original = subtitle.map(|s| &s.original).or(captions.partial.as_ref());
        let translation = subtitle.and_then(|s| s.translation.as_ref().ok());
        let partial = subtitle.and(captions.partial.as_ref());
        let lines = |text: Option<&Translation>| text.map(lines_json).unwrap_or_else(|| json!([]));
        let message = json!({
            "id": self.next_id,
            "original": lines(original),
            "translation": lines(translation),
            "partial": lines(partial),
        });
        self.next_id += 1;
        if let Ok(mut latest) = self.feed.latest.lock() {
            *latest = message;
            self.feed.changed.notify_all();
        }
    }
}

fn lines_json(text: &Translation) -> Value {
    match text {
        Translation::Spanish(spanish) => spanish
            .lines()
            .map(|line| json!([{ "text": line }]))
            .collect(),

        Translation::Japanese(lines) => lines
            .iter()
            .map(|line| {
                line.iter()
                    .map(|segment| json!({ "text": segment.text, "ruby": segment.ruby }))
                    .collect::<Value>()
            })
            .collect(),
    }
}

fn stream(mut connection: TcpStream, feed: &Feed) -> std::io::Result<()> {
    connection.set_write_timeout(Some(Duration::from_secs(2)))?;
    connection.set_nodelay(true)?;
    connection.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
    )?;
    let mut shown = None;
    loop {
        let latest = feed.latest.lock().unwrap_or_else(|err| err.into_inner());
        let (latest, _) = feed
            .changed
            .wait_timeout_while(latest, Duration::from_secs(1), |msg| {
                shown.is_some() && msg["id"].as_u64() == shown
            })
            .unwrap_or_else(|err| err.into_inner());
        let mut message = latest.clone();
        drop(latest);
        shown = message["id"].as_u64();
        // Refresh styling even during silence, without restarting the subtitle timer.
        message["style"] = Preferences::load().subtitle_style.to_json();
        connection.write_all(format!("data: {message}\n\n").as_bytes())?;
    }
}

fn respond(connection: TcpStream, feed: &Arc<Feed>) -> std::io::Result<()> {
    connection.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut reader = BufReader::new(&connection);

    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;

    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }

    let path = request_line.split_whitespace().nth(1).unwrap_or("/");

    let (status, content_type, body) = match path {
        "/" => ("200 OK", "text/html; charset=utf-8", PAGE.to_string()),

        "/events" => {
            let feed = feed.clone();
            thread::Builder::new().spawn(move || {
                let _ = stream(connection, &feed);
            })?;
            return Ok(());
        }

        "/subtitle" => {
            let mut subtitle = feed
                .latest
                .lock()
                .map(|latest| latest.clone())
                .unwrap_or_default();

            // Sent with every poll so style changes in Settings reach OBS without a reload.
            subtitle["style"] = Preferences::load().subtitle_style.to_json();

            ("200 OK", "application/json", subtitle.to_string())
        }

        _ => ("404 Not Found", "text/plain", "No encontrado".to_string()),
    };

    let mut connection = connection;

    write!(
        connection,
        "HTTP/1.1 {status}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}
