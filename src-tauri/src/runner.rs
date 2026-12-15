use crate::linux::{self, Linux};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::Mutex,
};
use tauri::{State, ipc::Channel};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    sync::mpsc,
};

pub type Files = BTreeMap<String, String>;
pub type Result<T> = std::result::Result<T, String>;
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn write_project(root: &Path, files: &Files) -> Result<()> {
    if !files.contains_key("Cargo.toml") {
        return Err("Missing Cargo.toml".into());
    }
    for (name, content) in files {
        if name.is_empty()
            || name.len() > 512
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-/".contains(&c))
            || name.split('/').any(|p| {
                p.is_empty() || (p.starts_with('.') && p != ".rustfmt.toml") || p == "target"
            })
            || !Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(format!("Invalid project path: {name}"));
        }
        let dest = root.join(name);
        fs::create_dir_all(dest.parent().unwrap()).map_err(err)?;
        fs::write(dest, content).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn tool_info(vm: State<'_, Linux>) -> Result<String> {
    vm.ensure().await?;
    linux::output(linux::ssh("rustc --version")?, vec![]).await
}

#[tauri::command]
pub async fn rust_help(vm: State<'_, Linux>, code: String) -> Result<String> {
    if code.len() != 5 || !code.starts_with('E') || !code[1..].bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid diagnostic code".into());
    }
    vm.ensure().await?;
    linux::output(linux::ssh(&format!("rustc --explain {code}"))?, vec![]).await
}

#[tauri::command]
pub async fn format_source(vm: State<'_, Linux>, text: String) -> Result<String> {
    vm.ensure().await?;
    linux::output(
        linux::ssh("rustfmt --edition 2024 --emit stdout")?,
        text.into_bytes(),
    )
    .await
}

pub enum Control {
    Stop,
    Input(String),
    Eof,
}
#[derive(Default)]
pub struct Job(Mutex<Option<mpsc::UnboundedSender<Control>>>);
impl Job {
    fn send(&self, msg: Control) -> Result<()> {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .ok_or("No process running")?
            .send(msg)
            .map_err(err)
    }
    pub fn stop(&self) {
        let _ = self.send(Control::Stop);
    }
}
#[tauri::command]
pub fn control(job: State<Job>, action: String, text: String) -> Result<()> {
    job.send(match action.as_str() {
        "stop" => Control::Stop,
        "input" => Control::Input(text),
        "eof" => Control::Eof,
        _ => return Err("Unknown action".into()),
    })
}

#[derive(Clone, Serialize, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Event {
    Text { text: String },
    Diagnostic { message: Value },
    Started,
}
type Publish<'a> = &'a (dyn Fn(Event) + Sync);

async fn read_pipe(
    mut stream: impl AsyncRead + Unpin,
    json_lines: bool,
    tx: mpsc::Sender<(bool, String)>,
) {
    let mut buf = [0u8; 8192];
    let mut pending = Vec::new();
    while let Ok(n) = stream.read(&mut buf).await {
        if n == 0 {
            break;
        }
        pending.extend_from_slice(&buf[..n]);
        let upto = if json_lines && pending.len() < 1024 * 1024 {
            pending
                .iter()
                .rposition(|c| *c == b'\n')
                .map_or(0, |p| p + 1)
        } else {
            match std::str::from_utf8(&pending) {
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                _ => pending.len(),
            }
        };
        if upto > 0 {
            let s = String::from_utf8_lossy(&pending[..upto]).into_owned();
            pending.drain(..upto);
            if tx.send((json_lines, s)).await.is_err() {
                return;
            }
        }
    }
    if !pending.is_empty() {
        let _ = tx
            .send((json_lines, String::from_utf8_lossy(&pending).into_owned()))
            .await;
    }
}

async fn stage(
    spec: Value,
    cargo: bool,
    rx: &mut mpsc::UnboundedReceiver<Control>,
    publish: Publish<'_>,
) -> Result<Option<PathBuf>> {
    let mut cmd = linux::python(include_str!("process.py"))?;
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::piped());
    let mut child = cmd.spawn().map_err(err)?;
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(format!("{spec}\n").as_bytes())
        .await
        .map_err(err)?;
    let (tx, mut stream) = mpsc::channel(24);
    tokio::spawn(read_pipe(child.stdout.take().unwrap(), cargo, tx.clone()));
    tokio::spawn(read_pipe(child.stderr.take().unwrap(), false, tx));

    if !cargo {
        publish(Event::Started)
    }
    let mut executable = None;
    let mut bytes = 0;
    let mut status = None;
    let mut drained = false;
    let mut failure = None;
    while !drained || status.is_none() {
        tokio::select! {
            action=rx.recv()=>match action{
                None|Some(Control::Stop)=>{failure=Some("Stopped".to_string());break},
                Some(Control::Input(line))=>{
                    let _=tokio::time::timeout(std::time::Duration::from_secs(1),input.write_all(format!("{}\n",json!(format!("{line}\n"))).as_bytes())).await;
                },
                Some(Control::Eof)=>{let _=input.write_all(b"null\n").await;}
            },
            result=child.wait(),if status.is_none()=>{status=Some(result.map_err(err)?);},
            chunk=stream.recv(),if !drained=>{
                let Some((json_lines,s))=chunk else{drained=true;continue};
                for line in s.split_inclusive('\n'){
                    let mut event=None;
                    if json_lines && let Ok(v)=serde_json::from_str::<Value>(line){
                        match v["reason"].as_str(){
                            Some("compiler-artifact")=>{
                                if v["target"]["kind"][0]=="bin" && let Some(file)=v["executable"].as_str(){executable=Some(PathBuf::from(file))}
                                continue
                            }
                            Some("compiler-message")=>{
                                let m=&v["message"];
                                let span=m["spans"].as_array().and_then(|a|a.iter().find(|x|x["is_primary"]==true));
                                let rendered=m["rendered"].as_str().unwrap_or("");
                                bytes+=rendered.len();
                                event=Some(Event::Diagnostic{message:json!({"text":rendered,"level":m["level"],"code":m["code"]["code"],"summary":m["message"],"span":span})})
                            },
                            Some("build-finished"|"build-script-executed")=>continue,
                            _=>()
                        }
                    }
                    if event.is_none(){bytes+=line.len()}
                    if bytes>512*1024{failure=Some("Output exceeded 512 KiB. Process stopped.".into());break}
                    if let Some(e)=event{publish(e)}
                    else if json_lines{publish(Event::Text{text:line.to_string()})}
                }
                if failure.is_some(){break}
                if !json_lines{publish(Event::Text{text:s})}
            }
        }
    }
    drop(input);
    if let Some(f) = failure {
        if tokio::time::timeout(std::time::Duration::from_secs(3), child.wait())
            .await
            .is_err()
        {
            let _ = child.kill().await;
        }
        return Err(f);
    }
    let status = status.unwrap();
    if !status.success() {
        return Err(format!(
            "{} exited with {}",
            if cargo { "Cargo" } else { "Program" },
            status
                .code()
                .map(|n| n.to_string())
                .unwrap_or("a signal".into())
        ));
    }
    Ok(executable)
}

// A save must never take ownership of the interactive Run/Stop channel.
#[derive(Default)]
pub struct BackgroundCheck(Mutex<Option<(u32, mpsc::UnboundedSender<Control>)>>);

impl BackgroundCheck {
    pub fn cancel(&self) {
        if let Some((_, tx)) = self.0.lock().unwrap().take() {
            let _ = tx.send(Control::Stop);
        }
    }
}

#[tauri::command]
pub fn cancel_check(check: State<BackgroundCheck>) {
    check.cancel();
}

async fn check_saved(
    file: String,
    trusted: bool,
    mut rx: mpsc::UnboundedReceiver<Control>,
) -> Result<Value> {
    let context = linux::files(json!({"op":"check_context","path":file})).await?;
    if context.is_null() {
        return Ok(Value::Null);
    }
    if context["dependencies"] == true && !trusted {
        return Ok(json!({"root":context["root"],"needsTrust":true,"issues":[]}));
    }
    if rx.try_recv().is_ok() {
        return Err("Stopped".into());
    }
    let diagnostics = Mutex::new(Vec::new());
    let log = Mutex::new(String::new());
    let result=stage(json!({"cwd":context["cwd"],"ignore_case":false,
        "argv":["cargo","check","--all-targets","--keep-going","--message-format=json","--color","never"]}),
        true,&mut rx,&|event|match event{
            Event::Diagnostic{message}=>{
                if matches!(message["level"].as_str(),Some("error"|"warning")){
                    diagnostics.lock().unwrap().push(message);
                }
            },
            Event::Text{text}=>log.lock().unwrap().push_str(&text),
            Event::Started=>{}
        }).await;
    let issues = diagnostics.into_inner().unwrap();
    let mut failure = None;
    if let Err(reason) = result {
        if reason == "Stopped" {
            return Err(reason);
        }
        if !issues.iter().any(|issue| issue["level"] == "error")
            || !reason.starts_with("Cargo exited")
        {
            let text = log.into_inner().unwrap();
            failure = Some(format!("{reason}\n{}", text.trim()));
        }
    }
    Ok(json!({"root":context["root"],"issues":issues,"failure":failure}))
}

#[tauri::command]
pub async fn check_on_save(
    check: State<'_, BackgroundCheck>,
    file: String,
    token: u32,
    trusted: bool,
) -> Result<Value> {
    let (tx, rx) = mpsc::unbounded_channel();
    if let Some((_, previous)) = check.0.lock().unwrap().replace((token, tx)) {
        let _ = previous.send(Control::Stop);
    }
    let result = check_saved(file, trusted, rx).await;
    let mut current = check.0.lock().unwrap();
    if current.as_ref().is_some_and(|(id, _)| *id == token) {
        current.take();
    }
    result
}

#[derive(serde::Deserialize)]
pub struct Request {
    file: String,
    operation: String,
    arguments: String,
    ignore_case: bool,
}
async fn execute(
    req: Request,
    mut rx: mpsc::UnboundedReceiver<Control>,
    publish: Publish<'_>,
) -> Result<()> {
    let op = req.operation.as_str();
    if !matches!(op, "run" | "check" | "build" | "test") {
        return Err("Unknown Cargo operation".into());
    }
    let args = shell_words::split(&req.arguments).map_err(err)?;
    let dir = linux::files(json!({"op":"project","path":req.file})).await?;
    let mut cargo = vec![
        "cargo",
        if op == "run" { "build" } else { op },
        "--message-format=json",
        "--color",
        "never",
    ];
    if op == "test" && !args.is_empty() {
        cargo.push("--");
        cargo.extend(args.iter().map(String::as_str));
    }
    let binary = stage(
        json!({"cwd":dir,"argv":cargo,"ignore_case":false}),
        true,
        &mut rx,
        publish,
    )
    .await?;
    if op == "run" {
        let binary = binary.ok_or("This project has no binary. Try Test or Check.")?;
        let mut argv = vec![binary.to_string_lossy().into_owned()];
        argv.extend(args);
        stage(
            json!({"cwd":dir,"argv":argv,"ignore_case":req.ignore_case}),
            false,
            &mut rx,
            publish,
        )
        .await?;
    }
    Ok(())
}
#[tauri::command]
pub async fn execute_project(
    vm: State<'_, Linux>,
    job: State<'_, Job>,
    req: Request,
    events: Channel<Value>,
) -> Result<()> {
    vm.ensure().await?;
    let (tx, rx) = mpsc::unbounded_channel();
    {
        let mut active = job.0.lock().unwrap();
        if active.is_some() {
            return Err("A project is already running".into());
        }
        *active = Some(tx);
    }
    let result = execute(req, rx, &|e| {
        let _ = events.send(json!(e));
    })
    .await;
    job.0.lock().unwrap().take();
    let _ = events.send(json!({"kind":"done","error":result.err()}));
    Ok(())
}

#[cfg(test)]
pub async fn practice() {
    async fn example(code: &str, op: &str) -> Request {
        let file = "practice/src/main.rs";
        let previous = linux::files(json!({"op":"read","path":file})).await.ok();
        linux::files(json!({"op":"write","path":file,"text":code,"previous":previous}))
            .await
            .unwrap();
        Request {
            file: file.into(),
            operation: op.into(),
            arguments: String::new(),
            ignore_case: false,
        }
    }
    linux::files(json!({"op":"write","path":"practice/Cargo.toml","text":"[package]\nname='oxide_test'\nversion='0.1.0'\nedition='2024'"})).await.unwrap();
    let (tx, rx) = mpsc::unbounded_channel();
    let out = Mutex::new(String::new());
    let publish = |e: Event| {
        out.lock().unwrap().push_str(&format!("{e:?}"));
    };
    let fail = example(
        "fn main(){let x=5;println!(\"{x}\");x=6;println!(\"{x}\")}",
        "run",
    )
    .await;
    assert!(execute(fail, rx, &publish).await.is_err());
    assert!(out.lock().unwrap().contains("E0384"));
    drop(tx);
    let (_keep, rx) = mpsc::unbounded_channel();
    let report = check_saved("practice/src/main.rs".into(), false, rx)
        .await
        .unwrap();
    assert_eq!(report["root"], "practice");
    assert!(
        report["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "E0384" && d["span"]["file_name"] == "src/main.rs")
    );
    let (tx, rx) = mpsc::unbounded_channel();
    let game = example(
            r#"fn main(){let mut s=String::new();std::io::stdin().read_line(&mut s).unwrap();println!("answer={s}");}"#,
            "run",
        ).await;
    execute(game, rx, &|e| {
        if matches!(e, Event::Started) {
            tx.send(Control::Input("42".into())).unwrap()
        }
        publish(e)
    })
    .await
    .unwrap();
    assert!(out.lock().unwrap().contains("answer=42"));
    let (tx, rx) = mpsc::unbounded_channel();
    let forever = example("fn main(){loop {std::thread::park()}}", "run").await;
    assert_eq!(
        execute(forever, rx, &|e| {
            if matches!(e, Event::Started) {
                tx.send(Control::Stop).unwrap()
            }
        })
        .await
        .unwrap_err(),
        "Stopped"
    );
    let (_tx, rx) = mpsc::unbounded_channel();
    let tests = example(
        "fn main(){} #[test] fn it_works(){assert_eq!(2+2,4);}",
        "test",
    )
    .await;
    execute(tests, rx, &publish).await.unwrap();
    assert!(out.lock().unwrap().contains("1 passed"));
    let (_keep, rx) = mpsc::unbounded_channel();
    let clean = check_saved("practice/Cargo.toml".into(), false, rx)
        .await
        .unwrap();
    assert!(clean["failure"].is_null(), "{clean}");
    assert_eq!(clean["issues"], json!([]));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_escape() {
        let dir = tempfile::tempdir().unwrap();
        for path in [
            "../other",
            "/tmp/other",
            "src/../../other",
            ".cargo/config.toml",
        ] {
            let files = Files::from([
                ("Cargo.toml".into(), String::new()),
                (path.into(), "bad".into()),
            ]);
            assert!(write_project(dir.path(), &files).is_err());
        }
    }
}
