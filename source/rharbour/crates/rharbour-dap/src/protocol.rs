//! Messages of the protocol: a `Content-Length` header and JSON.

use crate::json::Json;
use crate::object;
use std::io::{self, BufRead, Write};
use std::sync::Mutex;

/// Longest message accepted.
const MAX_LENGTH: usize = 64 << 20;

/// Reads a message; `None` at the end of the stream.
pub fn read_message(input: &mut dyn BufRead) -> io::Result<Option<Json>> {
    let bad = |text: String| io::Error::new(io::ErrorKind::InvalidData, text);
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim();
        if line.is_empty() {
            if length.is_some() {
                break;
            }
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("Content-Length") {
                length = value.trim().parse().ok();
            }
        }
    }
    let length: usize = length.unwrap_or(0);
    if length > MAX_LENGTH {
        return Err(bad("message too long".into()));
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    let text = String::from_utf8(body).map_err(|e| bad(e.to_string()))?;
    Json::parse(&text).map(Some).map_err(bad)
}

/// The sending side of a connection, shared by threads. It numbers the
/// messages.
pub struct Sender {
    output: Mutex<(Box<dyn Write + Send>, i64)>,
}

impl Sender {
    pub fn new(output: impl Write + Send + 'static) -> Self {
        Self {
            output: Mutex::new((Box::new(output), 0)),
        }
    }

    /// Sends a message with a new number and returns the number. A lost
    /// connection is noticed by the reading side.
    pub fn send(&self, mut message: Json) -> i64 {
        let mut output = self.output.lock().unwrap_or_else(|e| e.into_inner());
        output.1 += 1;
        let seq = output.1;
        message.set("seq", seq);
        let body = message.to_string();
        let text = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = output.0.write_all(text.as_bytes());
        let _ = output.0.flush();
        seq
    }

    pub fn event(&self, name: &str, body: Json) {
        self.send(object! { "seq": 0, "type": "event", "event": name, "body": body });
    }

    pub fn request(&self, command: &str, arguments: Json) -> i64 {
        self.send(object! {
            "seq": 0, "type": "request", "command": command, "arguments": arguments,
        })
    }

    /// Answers a request; an error is a text for the user.
    pub fn respond(&self, request: &Json, result: Result<Json, String>) {
        let mut answer = object! {
            "seq": 0,
            "type": "response",
            "request_seq": request.get("seq").clone(),
            "command": request.get("command").clone(),
            "success": result.is_ok(),
        };
        match result {
            Ok(Json::Null) => {}
            Ok(body) => answer.set("body", body),
            Err(text) => {
                answer.set("message", text.as_str());
                let error = object! { "id": 1, "format": escape_format(&text), "showUser": true };
                answer.set("body", object! { "error": error });
            }
        }
        self.send(answer);
    }

    /// Text for the debug console.
    pub fn output(&self, category: &str, text: &str) {
        self.event("output", object! { "category": category, "output": text });
    }
}

/// `{name}` in the format of an error stands for a variable.
fn escape_format(text: &str) -> String {
    text.replace(['{', '}'], "|")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_framed() {
        let mut input = &b"Content-Length: 7\r\nX: y\r\n\r\n{\"a\":1}Content-Length: 2\r\n\r\n[]"[..];
        let first = read_message(&mut input).unwrap().unwrap();
        assert_eq!(first.get("a").int(), Some(1));
        assert_eq!(read_message(&mut input).unwrap(), Some(Json::Array(vec![])));
        assert_eq!(read_message(&mut input).unwrap(), None);
        assert!(read_message(&mut &b"Content-Length: 9\r\n\r\n{}"[..]).is_err());
    }
}
