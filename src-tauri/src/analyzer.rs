//! One active editor, one LSP stream. The binary and all project paths stay in Debian.
use crate::{
    linux::{self, Linux},
    runner::{Result, err},
};
use serde_json::{Value, json};
use std::process::Stdio;
use tauri::{State, ipc::Channel};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout},
    sync::{Mutex, mpsc},
    time::{Duration, timeout},
};

const MAX_MESSAGE: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub struct Analyzer(Mutex<Option<(String, mpsc::Sender<String>)>>);

struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    config: Value,
}

async fn launch(path: &str) -> Result<Server> {
    let runtime = linux::runtime()?;
    let binary = runtime.join("rust-analyzer.gz");
    let sources = runtime.join("rust-src.tar.xz");
    let spec = json!({"path":path,"binary":binary.metadata().map_err(err)?.len(),
        "sources":sources.metadata().map_err(err)?.len()});
    let mut child = linux::python(include_str!("analyzer.py"))?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(err)?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    input
        .write_all(format!("{spec}\n").as_bytes())
        .await
        .map_err(err)?;
    let mut line = String::new();
    output.read_line(&mut line).await.map_err(err)?;
    if line.trim() == "install" {
        for path in [binary, sources] {
            let bytes = tokio::task::spawn_blocking(move || std::fs::read(path))
                .await
                .map_err(err)?
                .map_err(err)?;
            input.write_all(&bytes).await.map_err(err)?;
        }
        line.clear();
        output.read_line(&mut line).await.map_err(err)?;
    }
    let config = serde_json::from_str(&line).map_err(
        |_| "Could not prepare rust-analyzer in Debian. Check Linux disk space and retry.",
    )?;
    Ok(Server {
        child,
        input,
        output,
        config,
    })
}

async fn read_message(reader: &mut (impl AsyncBufRead + Unpin)) -> Result<String> {
    let mut size = None;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await.map_err(err)? == 0 {
            return Err("Analyzer disconnected".into());
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length:") {
            size = value.trim().parse::<usize>().ok();
        }
    }
    let n = size
        .filter(|&n| n > 0 && n <= MAX_MESSAGE)
        .ok_or("Invalid analyzer message size")?;
    let mut body = vec![0; n];
    reader.read_exact(&mut body).await.map_err(err)?;
    String::from_utf8(body).map_err(err)
}

async fn write_message(input: &mut ChildStdin, message: &str) -> Result<()> {
    let header = format!("Content-Length: {}\r\n\r\n", message.len());
    input.write_all(header.as_bytes()).await.map_err(err)?;
    input.write_all(message.as_bytes()).await.map_err(err)
}

#[tauri::command]
pub async fn analyzer_open(
    vm: State<'_, Linux>,
    analyzer: State<'_, Analyzer>,
    session: String,
    path: String,
    events: Channel<String>,
) -> Result<Value> {
    let mut active = analyzer.0.lock().await;
    active.take();
    vm.ensure().await?;
    let Server {
        mut child,
        mut input,
        mut output,
        config,
    } = timeout(Duration::from_secs(60), launch(&path))
        .await
        .map_err(|_| "Timed out preparing rust-analyzer")??;
    let (tx, mut rx) = mpsc::channel::<String>(32);
    *active = Some((session, tx));
    tauri::async_runtime::spawn(async move {
        // Keep the frame reader alive across writes, even for partial UTF-8 frames.
        let read = async {
            while let Ok(message) = read_message(&mut output).await {
                if events.send(message).is_err() {
                    break;
                }
            }
        };
        let write = async {
            while let Some(message) = rx.recv().await {
                if write_message(&mut input, &message).await.is_err() {
                    break;
                }
            }
        };
        tokio::select! {_=read=>{},_=write=>{}}
        drop(input);
        if timeout(Duration::from_secs(2), child.wait()).await.is_err() {
            let _ = child.kill().await;
        }
        let _ = events.send(String::new());
    });
    Ok(config)
}

#[tauri::command]
pub async fn analyzer_send(
    analyzer: State<'_, Analyzer>,
    session: String,
    message: String,
) -> Result<()> {
    if message.len() > MAX_MESSAGE {
        return Err("Analyzer message too large".into());
    }
    let tx = analyzer
        .0
        .lock()
        .await
        .as_ref()
        .filter(|(id, _)| id == &session)
        .map(|(_, tx)| tx.clone())
        .ok_or("Analyzer session closed")?;
    tx.send(message).await.map_err(err)
}

#[tauri::command]
pub async fn analyzer_close(analyzer: State<'_, Analyzer>, session: String) -> Result<()> {
    let mut active = analyzer.0.lock().await;
    if active.as_ref().is_some_and(|(id, _)| id == &session) {
        active.take();
    }
    Ok(())
}

#[cfg(test)]
pub async fn check(path: &str) {
    let mut server = launch(path).await.unwrap();
    assert_eq!(server.config["cargo"], !path.is_empty());
    let uri = server.config["uri"].clone();
    let mut send = async |message: Value| {
        let mut message = message;
        message["jsonrpc"] = json!("2.0");
        write_message(&mut server.input, &message.to_string())
            .await
            .unwrap();
    };
    let mut read = async || {
        let body = timeout(Duration::from_secs(30), read_message(&mut server.output))
            .await
            .unwrap()
            .unwrap();
        serde_json::from_str::<Value>(&body).unwrap()
    };
    send(json!({"id":1,"method":"initialize","params":{"processId":null,"capabilities":{},"rootUri":server.config["rootUri"],"initializationOptions":server.config["options"]}})).await;
    assert_eq!(read().await["id"], 1);
    send(json!({"method":"initialized","params":{}})).await;
    let code = "fn main() { let apple = String::new(); apple.pu }";
    send(json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"rust","version":1,"text":code}}})).await;
    loop {
        let msg = read().await;
        if msg["method"] == "textDocument/publishDiagnostics"
            && msg["params"]["uri"] == uri
            && msg["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["severity"] == 1 && d["message"].as_str().unwrap().contains("pu"))
        {
            break;
        }
    }
    send(json!({"id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":code.find("pu }").unwrap()+2}}})).await;
    loop {
        let msg = read().await;
        if msg["id"] == 2 {
            assert!(
                msg["result"].to_string().contains("push_str"),
                "Missing String completion: {}",
                msg["error"]
            );
            break;
        }
    }
    send(json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"fn main() {}"}]}})).await;
    loop {
        let msg = read().await;
        if msg["method"] == "textDocument/publishDiagnostics"
            && msg["params"]["version"] == 2
            && msg["params"]["diagnostics"] == json!([])
        {
            break;
        }
    }
    send(json!({"id":3,"method":"shutdown","params":null})).await;
    while read().await["id"] != 3 {}
    send(json!({"method":"exit","params":null})).await;
    assert!(server.child.wait().await.unwrap().success());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn framed_unicode() {
        let mut frames = "Content-Length: 4\r\n\r\n🦀Content-Length: 2\r\n\r\n{}".as_bytes();
        assert_eq!(read_message(&mut frames).await.unwrap(), "🦀");
        assert_eq!(read_message(&mut frames).await.unwrap(), "{}");
        assert!(
            read_message(&mut "Content-Length: 999999999\r\n\r\n".as_bytes())
                .await
                .is_err()
        );
    }
}
