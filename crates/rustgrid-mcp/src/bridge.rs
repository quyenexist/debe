//! Local RPC between stdio clients and RustGrid. A GUI host takes precedence.
//! Without a GUI, one stdio peer owns the pool until it exits. No TCP listener.
use super::*;
use std::io;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::{mpsc, oneshot},
};

pub struct Prompt {
    pub id: String,
    pub database: Option<String>,
    pub tool: Tool,
    pub input: String,
    pub reply: oneshot::Sender<Reply<String>>,
}

const GUI: &str = "mcp-desktop-v1";
const POOL: &str = "mcp-pool-v1";

fn owner(stream: &UnixStream) -> bool {
    stream
        .peer_cred()
        .is_ok_and(|p| p.uid() == rustix::process::geteuid().as_raw())
}

async fn frame(s: &mut UnixStream, max: usize) -> io::Result<Vec<u8>> {
    let len = s.read_u32().await? as usize;
    if len > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; len];
    s.read_exact(&mut bytes).await?;
    Ok(bytes)
}
async fn send(s: &mut UnixStream, v: &impl Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec(v)?;
    s.write_u32(bytes.len() as u32).await?;
    s.write_all(&bytes).await
}
async fn connect(store: &ConfigStore, name: &str) -> Option<UnixStream> {
    let path = std::fs::read_to_string(store.root().join(name)).ok()?;
    let stream = UnixStream::connect(path).await.ok()?;
    owner(&stream).then_some(stream)
}

struct Host {
    _dir: tempfile::TempDir,
    _lock: std::fs::File,
    listener: UnixListener,
    pointer: std::path::PathBuf,
}
impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.pointer);
    }
}
impl Host {
    fn start(store: &ConfigStore, name: &str) -> io::Result<Self> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::create_dir_all(store.root())?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(store.root().join(format!("{name}.lock")))?;
        lock.try_lock()?;
        let dir = tempfile::Builder::new()
            .prefix("rustgrid-")
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir_in("/tmp")?;
        let path = dir.path().join("rpc");
        let listener = UnixListener::bind(&path)?;
        let pointer = store.root().join(name);
        let mut f = tempfile::NamedTempFile::new_in(store.root())?;
        f.write_all(path.as_os_str().as_encoded_bytes())?;
        f.persist(&pointer).map_err(|e| e.error)?;
        Ok(Self {
            _dir: dir,
            _lock: lock,
            listener,
            pointer,
        })
    }

    async fn serve(
        self,
        store: ConfigStore,
        backend: Arc<Backend>,
        gui: Option<mpsc::Sender<Prompt>>,
    ) -> io::Result<()> {
        let capacity = Arc::new(Semaphore::new(12));
        let mut timer = tokio::time::interval(Duration::from_secs(15));
        loop {
            let (mut stream, _) = tokio::select! {
                conn=self.listener.accept()=>conn?,
                _=timer.tick()=>{
                    if !ConfigStore::new().is_ok_and(|c|c.root()==store.root()){return Ok(());}
                    let allowed=store.mcp_allowed().unwrap_or_default();
                    backend.cache.lock().await.retain(|e|e.last.elapsed()<Duration::from_secs(60)&&allowed.contains(&e.id));
                    continue;
                }
            };
            if !owner(&stream) {
                continue;
            }
            let Ok(permit) = capacity.clone().try_acquire_owned() else {
                continue;
            };
            let engine = backend.clone();
            let gui = gui.clone();
            let root = store.root().to_owned();
            tokio::spawn(async move {
                let _permit = permit;
                let Ok(Ok(bytes)) =
                    tokio::time::timeout(Duration::from_secs(3), frame(&mut stream, 128 * 1024))
                        .await
                else {
                    return;
                };
                let Ok(req) = serde_json::from_slice::<Request>(&bytes) else {
                    return;
                };
                if !ConfigStore::new().is_ok_and(|c| c.root() == root) {
                    return;
                }
                let response = if req.is_gui() {
                    let start = Instant::now();
                    let result = prompt(&req, gui).await;
                    audit(&req, result.is_ok(), start.elapsed()).and(result)
                } else {
                    engine.handle(req).await
                };
                let _ = tokio::time::timeout(Duration::from_secs(3), send(&mut stream, &response))
                    .await;
            });
        }
    }
}

async fn prompt(req: &Request, gui: Option<mpsc::Sender<Prompt>>) -> Reply<String> {
    let gui = gui.ok_or("Open RustGrid to use this tool")?;
    let config = profiles::resolve(&req.id, req.database.clone())?;
    if req.input.len() > 16384 || req.input.contains('\0') {
        return Err("Invalid input".into());
    }
    if let Some(db) = &req.database {
        policy::ident(db)?;
    }
    if matches!(req.tool, Tool::OpenInEditor)
        && (config.driver.as_str() == "redis" || req.input.trim().is_empty())
    {
        return Err("Expected a SQL draft".into());
    }
    let (tx, rx) = oneshot::channel();
    gui.try_send(Prompt {
        id: req.id.clone(),
        database: req.database.clone(),
        tool: req.tool,
        input: req.input.clone(),
        reply: tx,
    })
    .map_err(|_| "RustGrid busy")?;
    let data = tokio::time::timeout(Duration::from_secs(50), rx)
        .await
        .map_err(|_| "Approval expired")?
        .map_err(|_| "Request declined")??;
    // Re-read the policy after a person has taken time to review the prompt.
    if profiles::resolve(&req.id, req.database.clone())? != config {
        return Err("Profile changed".into());
    }
    Ok(data)
}

pub async fn desktop(store: ConfigStore, gui: mpsc::Sender<Prompt>) -> io::Result<()> {
    let host = Host::start(&store, GUI)?;
    host.serve(store, Arc::new(Backend::default()), Some(gui))
        .await
}

impl Backend {
    pub async fn dispatch(self: &Arc<Self>, req: Request) -> Reply<String> {
        let store = ConfigStore::new().map_err(|_| "Configuration unavailable")?;
        let mut socket = connect(&store, GUI).await;
        if socket.is_none() && !req.is_gui() {
            socket = connect(&store, POOL).await;
            if socket.is_none() {
                if let Ok(host) = Host::start(&store, POOL) {
                    tokio::spawn(host.serve(store.clone(), self.clone(), None));
                } else {
                    // A concurrent process may still be publishing its endpoint.
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    socket = connect(&store, POOL).await;
                }
            }
        }
        let Some(mut stream) = socket else {
            return self.handle(req).await;
        };
        let rpc = async {
            send(&mut stream, &req).await?;
            let bytes = frame(&mut stream, 2_100_000).await?;
            Ok::<Reply<String>, io::Error>(serde_json::from_slice(&bytes)?)
        };
        tokio::time::timeout(Duration::from_secs(55), rpc)
            .await
            .map_err(|_| "Local host timed out")?
            .map_err(|_| "Local host disconnected. Check RustGrid before retrying.")?
    }
}
