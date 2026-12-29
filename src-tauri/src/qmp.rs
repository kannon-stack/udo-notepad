use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

pub struct QmpClient {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl QmpClient {
    pub fn connect(port: u16) -> Result<Self, String> {
        let mut last_err = String::from("qmp connect failed");
        for _ in 0..40 {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(stream) => {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .map_err(|e| e.to_string())?;
                    stream
                        .set_write_timeout(Some(Duration::from_secs(5)))
                        .map_err(|e| e.to_string())?;
                    let writer = stream.try_clone().map_err(|e| e.to_string())?;
                    let mut client = Self {
                        reader: BufReader::new(stream),
                        writer,
                    };
                    client.read_value()?;
                    client.execute("qmp_capabilities", None)?;
                    return Ok(client);
                }
                Err(err) => {
                    last_err = err.to_string();
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
        }
        Err(last_err)
    }

    pub fn execute(&mut self, command: &str, arguments: Option<Value>) -> Result<Value, String> {
        let payload = if let Some(arguments) = arguments {
            json!({ "execute": command, "arguments": arguments })
        } else {
            json!({ "execute": command })
        };
        writeln!(self.writer, "{payload}").map_err(|e| e.to_string())?;
        self.writer.flush().map_err(|e| e.to_string())?;
        loop {
            let value = self.read_value()?;
            if value.get("event").is_some() {
                continue;
            }
            if let Some(error) = value.get("error") {
                return Err(error.to_string());
            }
            if value.get("return").is_some() {
                return Ok(value);
            }
        }
    }

    pub fn hmp(&mut self, command_line: &str) -> Result<String, String> {
        let value = self.execute(
            "human-monitor-command",
            Some(json!({ "command-line": command_line })),
        )?;
        Ok(value
            .get("return")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string())
    }

    fn read_value(&mut self) -> Result<Value, String> {
        let mut line = String::new();
        self.reader
            .read_line(&mut line)
            .map_err(|e| format!("qmp read failed: {e}"))?;
        serde_json::from_str(line.trim()).map_err(|e| format!("qmp json failed: {e}"))
    }
}
