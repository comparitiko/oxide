use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::Mutex,
};
use tauri::{Manager, State, ipc::Channel};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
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
            || name
                .split('/')
                .any(|p| p.is_empty() || p.starts_with('.') || p == "target")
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

fn tool(name: &str, bin: &str) -> Result<Command> {
    let mut dirs = vec![];
    if !bin.is_empty() {
        dirs.push(PathBuf::from(bin))
    }
    if let Some(home) = env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".cargo/bin"))
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    let exe = dirs
        .iter()
        .map(|d| d.join(name))
        .find(|p| p.is_file())
        .ok_or_else(|| {
            format!("{name} was not found. Choose the Rust bin directory in Settings.")
        })?;
    let mut cmd = Command::new(exe);
    cmd.env("PATH", env::join_paths(dirs).map_err(err)?);
    Ok(cmd)
}

#[tauri::command]
pub async fn tool_info(bin: String) -> Result<String> {
    let out = tool("rustc", &bin)?
        .arg("--version")
        .output()
        .await
        .map_err(err)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    tool("cargo", &bin)?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}

#[tauri::command]
pub async fn rust_help(bin: String, code: String) -> Result<String> {
    if code.len() != 5 || !code.starts_with('E') || !code[1..].bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid diagnostic code".into());
    }
    let out = tool("rustc", &bin)?
        .args(["--explain", &code])
        .output()
        .await
        .map_err(err)?;
    Ok(String::from_utf8_lossy(&out.stdout).into())
}

#[tauri::command]
pub async fn format_source(bin: String, text: String) -> Result<String> {
    let mut child = tool("rustfmt", &bin)?
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(err)?;
    let mut stdin = child.stdin.take().unwrap();
    tokio::spawn(async move {
        let _ = stdin.write_all(text.as_bytes()).await;
    });
    let result = child.wait_with_output().await.map_err(err)?;
    if result.status.success() {
        Ok(String::from_utf8_lossy(&result.stdout).into())
    } else {
        Err(String::from_utf8_lossy(&result.stderr).into())
    }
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

// Give each stage its own process group so Stop also reaches rustc and test children.
struct Group(i32);
impl Drop for Group {
    fn drop(&mut self) {
        if self.0 > 0 {
            unsafe {
                libc::kill(-self.0, libc::SIGKILL);
            }
        }
    }
}
async fn stage(
    mut cmd: Command,
    dir: &Path,
    cargo: bool,
    rx: &mut mpsc::UnboundedReceiver<Control>,
    publish: Publish<'_>,
) -> Result<Option<PathBuf>> {
    cmd.current_dir(dir)
        .process_group(0)
        .kill_on_drop(true)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if cargo { Stdio::null() } else { Stdio::piped() });
    let mut child = cmd.spawn().map_err(err)?;
    let group = Group(child.id().unwrap_or_default() as i32);
    let (tx, mut stream) = mpsc::channel(24);
    tokio::spawn(read_pipe(child.stdout.take().unwrap(), cargo, tx.clone()));
    tokio::spawn(read_pipe(child.stderr.take().unwrap(), false, tx));
    let mut input = child.stdin.take();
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
                Some(Control::Input(line))=>if let Some(pipe)=input.as_mut(){
                    let _=tokio::time::timeout(std::time::Duration::from_secs(1),pipe.write_all(format!("{line}\n").as_bytes())).await;
                },
                Some(Control::Eof)=>{input.take();}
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
    drop(group);
    if let Some(f) = failure {
        let _ = child.wait().await;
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

#[derive(serde::Deserialize)]
pub struct Request {
    files: Files,
    operation: String,
    arguments: String,
    bin: String,
    ignore_case: bool,
}
async fn execute(
    req: Request,
    cache: PathBuf,
    mut rx: mpsc::UnboundedReceiver<Control>,
    publish: Publish<'_>,
) -> Result<()> {
    let temp = tempfile::Builder::new()
        .prefix("oxide-")
        .tempdir()
        .map_err(err)?;
    let dir = temp.path();
    write_project(dir, &req.files)?;
    let op = req.operation.as_str();
    if !matches!(op, "run" | "check" | "build" | "test") {
        return Err("Unknown Cargo operation".into());
    }
    let args = shell_words::split(&req.arguments).map_err(err)?;
    let mut cargo = tool("cargo", &req.bin)?;
    cargo
        .args([
            if op == "run" { "build" } else { op },
            "--message-format=json",
            "--color",
            "never",
        ])
        .env("CARGO_TARGET_DIR", cache)
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_INCREMENTAL", "0");
    if op == "test" && !args.is_empty() {
        cargo.arg("--").args(&args);
    }
    let binary = stage(cargo, dir, true, &mut rx, publish).await?;
    if op == "run" {
        let mut run = Command::new(binary.ok_or("This project has no binary. Try Test or Check.")?);
        run.args(args);
        if req.ignore_case {
            run.env("IGNORE_CASE", "1");
        }
        stage(run, dir, false, &mut rx, publish).await?;
    }
    Ok(())
}
#[tauri::command]
pub async fn execute_project(
    app: tauri::AppHandle,
    job: State<'_, Job>,
    req: Request,
    events: Channel<Value>,
) -> Result<()> {
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(err)?
        .join("cargo-target");
    let (tx, rx) = mpsc::unbounded_channel();
    {
        let mut active = job.0.lock().unwrap();
        if active.is_some() {
            return Err("A project is already running".into());
        }
        *active = Some(tx);
    }
    let result = execute(req, cache, rx, &|e| {
        let _ = events.send(json!(e));
    })
    .await;
    job.0.lock().unwrap().take();
    let _ = events.send(json!({"kind":"done","error":result.err()}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example(code: &str, op: &str) -> Request {
        let files = Files::from([
            (
                "Cargo.toml".into(),
                "[package]\nname=\"oxide_test\"\nversion=\"0.1.0\"\nedition=\"2024\"".into(),
            ),
            ("src/main.rs".into(), code.into()),
        ]);
        Request {
            files,
            operation: op.into(),
            arguments: String::new(),
            bin: String::new(),
            ignore_case: false,
        }
    }
    #[test]
    fn rejects_escape() {
        let dir = tempfile::tempdir().unwrap();
        for path in [
            "../other",
            "/tmp/other",
            "src/../../other",
            ".cargo/config.toml",
        ] {
            let mut r = example("", "run");
            r.files.insert(path.into(), "bad".into());
            assert!(write_project(dir.path(), &r.files).is_err());
        }
    }
    #[tokio::test]
    async fn practice() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().to_owned();
        let (tx, rx) = mpsc::unbounded_channel();
        let out = Mutex::new(String::new());
        let publish = |e: Event| {
            out.lock().unwrap().push_str(&format!("{e:?}"));
        };
        let fail = example(
            "fn main(){let x=5;println!(\"{x}\");x=6;println!(\"{x}\")}",
            "run",
        );
        assert!(execute(fail, cache.clone(), rx, &publish).await.is_err());
        assert!(out.lock().unwrap().contains("E0384"));
        drop(tx);
        let (tx, rx) = mpsc::unbounded_channel();
        let game = example(
            r#"fn main(){let mut s=String::new();std::io::stdin().read_line(&mut s).unwrap();println!("answer={s}");}"#,
            "run",
        );
        execute(game, cache.clone(), rx, &|e| {
            if matches!(e, Event::Started) {
                tx.send(Control::Input("42".into())).unwrap()
            }
            publish(e)
        })
        .await
        .unwrap();
        assert!(out.lock().unwrap().contains("answer=42"));
        let (tx, rx) = mpsc::unbounded_channel();
        let forever = example("fn main(){loop {std::thread::park()}}", "run");
        assert_eq!(
            execute(forever, cache.clone(), rx, &|e| {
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
        );
        execute(tests, cache, rx, &publish).await.unwrap();
        assert!(out.lock().unwrap().contains("1 passed"));
    }
}
