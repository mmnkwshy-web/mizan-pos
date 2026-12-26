//! العمل على الشبكة المحلية: الحاسبة الرئيسية تخدم بقية الحاسبات. كل رسالة مشفرة بمفتاح مشتق من رمز الربط،
//! ومربوطة برقم عشوائي لكل اتصال فلا يمكن إعادة إرسال رسالة مسجلة.
use crate::db::R;
use crate::{admin, gs, set, text, App};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PORT: u16 = 47615;
const MAX: usize = 16 * 1024 * 1024;
const PROBE: &[u8] = b"MIZAN-POS?2";
const OFFLINE: &str = "لا يوجد اتصال بالحاسبة الرئيسية. تأكد أنها مشغّلة والبرنامج مفتوح عليها وأن الجهازين على نفس الشبكة.";

type Shared = Arc<Mutex<App>>;

fn lock(a: &Shared) -> std::sync::MutexGuard<'_, App> {
    a.lock().unwrap_or_else(|e| e.into_inner())
}

/// عنوان هذه الحاسبة على الشبكة (لا يُرسل شيء فعلياً)
pub fn lan_ip() -> String {
    UdpSocket::bind(("0.0.0.0", 0))
        .and_then(|s| {
            s.connect(("10.255.255.255", 1))?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

fn key(code: &str) -> [u8; 32] {
    let mut k = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(admin::plain_code(code).as_bytes(), b"mizan-pos-lan-v2", 100_000, &mut k);
    k
}
fn seal(k: &[u8; 32], aad: &[u8], msg: &[u8]) -> Result<Vec<u8>, ()> {
    let mut n = [0u8; 12];
    getrandom::getrandom(&mut n).map_err(|_| ())?;
    let c = ChaCha20Poly1305::new(Key::from_slice(k)).encrypt(Nonce::from_slice(&n), Payload { msg, aad }).map_err(|_| ())?;
    Ok([n.to_vec(), c].concat())
}
fn unseal(k: &[u8; 32], aad: &[u8], b: &[u8]) -> Result<Vec<u8>, ()> {
    if b.len() < 28 {
        return Err(());
    }
    ChaCha20Poly1305::new(Key::from_slice(k)).decrypt(Nonce::from_slice(&b[..12]), Payload { msg: &b[12..], aad }).map_err(|_| ())
}
fn put(s: &mut TcpStream, b: &[u8]) -> std::io::Result<()> {
    s.write_all(&[&(b.len() as u32).to_le_bytes()[..], b].concat())
}
fn take(s: &mut TcpStream, max: usize) -> std::io::Result<Vec<u8>> {
    let mut l = [0u8; 4];
    s.read_exact(&mut l)?;
    let n = u32::from_le_bytes(l) as usize;
    if n > max {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "too large"));
    }
    // تُقرأ تدريجياً فلا يحجز طلب كاذب ذاكرة كبيرة
    let mut v = Vec::new();
    s.take(n as u64).read_to_end(&mut v)?;
    if v.len() != n {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(v)
}

// ---- الخادم ----
pub struct Server {
    stop: Arc<AtomicBool>,
    port: u16,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(300));
    }
}

fn serve_one(mut s: TcpStream, app: &Shared, k: &[u8; 32]) -> Option<()> {
    s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(10))).ok()?;
    let _ = s.set_nodelay(true);
    let mut ch = [0u8; 16];
    getrandom::getrandom(&mut ch).ok()?;
    s.write_all(&ch).ok()?;
    let req = take(&mut s, MAX).ok()?;
    let msg = match unseal(k, &[&ch[..], b"req"].concat(), &req) {
        Ok(m) => m,
        Err(_) => {
            std::thread::sleep(Duration::from_millis(500));
            let _ = put(&mut s, b"BAD");
            return None;
        }
    };
    let v: Value = serde_json::from_slice(&msg).ok()?;
    let p = v.get("payload").cloned().unwrap_or(Value::Null);
    let res = lock(app).call(&text(&v, "token"), &text(&v, "action"), &p, true);
    let out = match res {
        Ok(v) => obj! {"ok" => v},
        Err(e) => obj! {"err" => e},
    };
    put(&mut s, &seal(k, &[&ch[..], b"res"].concat(), out.to_string().as_bytes()).ok()?).ok()
}

pub fn serve(app: Shared, port: u16) -> R<Server> {
    let (code, id, name) = {
        let a = lock(&app);
        (a.setting("pair_code")?, a.setting("server_id")?, a.setting("store_name")?)
    };
    let k = key(&code);
    let tcp = TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("تعذر تشغيل الشبكة: {e}"))?;
    let port = tcp.local_addr().map(|a| a.port()).unwrap_or(port);
    let stop = Arc::new(AtomicBool::new(false));
    let active = Arc::new(AtomicUsize::new(0));
    let st = stop.clone();
    std::thread::spawn(move || {
        for s in tcp.incoming() {
            if st.load(Ordering::SeqCst) {
                break;
            }
            let Ok(s) = s else {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            if active.load(Ordering::SeqCst) >= 64 {
                continue;
            }
            active.fetch_add(1, Ordering::SeqCst);
            let (app, active) = (app.clone(), active.clone());
            std::thread::spawn(move || {
                // حتى لو تعطل طلب واحد يبقى الخادم يعمل
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve_one(s, &app, &k)));
                active.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    // الرد على البحث التلقائي: اسم المتجر ومعرّف الجهاز فقط
    let st = stop.clone();
    std::thread::spawn(move || {
        // عند إعادة التشغيل قد يبقى المنفذ مشغولاً لحظات
        let udp = (0..20).find_map(|_| {
            UdpSocket::bind(("0.0.0.0", port)).ok().or_else(|| {
                std::thread::sleep(Duration::from_millis(250));
                None
            })
        });
        let Some(udp) = udp else { return };
        let _ = udp.set_read_timeout(Some(Duration::from_secs(1)));
        let mut b = [0u8; 64];
        let reply = obj! {"id" => id, "name" => name}.to_string();
        while !st.load(Ordering::SeqCst) {
            if let Ok((n, from)) = udp.recv_from(&mut b) {
                if &b[..n] == PROBE {
                    let _ = udp.send_to(reply.as_bytes(), from);
                }
            }
        }
    });
    Ok(Server { stop, port })
}

/// يبحث عن الحاسبات الرئيسية على الشبكة
pub fn discover(port: u16) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Ok(s) = UdpSocket::bind(("0.0.0.0", 0)) else { return out };
    let _ = s.set_broadcast(true);
    let _ = s.set_read_timeout(Some(Duration::from_millis(250)));
    let ip = lan_ip();
    let subnet = ip.rsplit_once('.').map(|(a, _)| format!("{a}.255")).unwrap_or_default();
    for _ in 0..2 {
        for to in ["255.255.255.255", subnet.as_str(), "127.0.0.1"] {
            if !to.is_empty() {
                let _ = s.send_to(PROBE, (to, port));
            }
        }
        let mut b = [0u8; 1024];
        let end = std::time::Instant::now() + Duration::from_millis(400);
        while std::time::Instant::now() < end {
            // ويندوز يعيد خطأ ConnectionReset إن رفض أحد العناوين؛ نتابع الاستماع
            let (n, from) = match s.recv_from(&mut b) {
                Ok(x) => x,
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                Err(_) => break,
            };
            if let Ok(mut v) = serde_json::from_slice::<Value>(&b[..n]) {
                if !gs(&v, "id").is_empty() && !out.iter().any(|x| gs(x, "id") == gs(&v, "id")) {
                    set(&mut v, "addr", from.ip().to_string());
                    out.push(v);
                }
            }
        }
    }
    out
}

// ---- الجهاز المتصل ----
#[derive(Clone)]
struct Remote {
    addr: String,
    id: String,
    code: String,
    key: [u8; 32],
}

enum Fail {
    Net,
    Code,
}

impl Remote {
    fn request(&self, port: u16, token: &str, action: &str, p: &Value) -> Result<R<Value>, Fail> {
        let ip: std::net::IpAddr = self.addr.trim().parse().map_err(|_| Fail::Net)?;
        let mut s = TcpStream::connect_timeout(&SocketAddr::from((ip, port)), Duration::from_secs(3)).map_err(|_| Fail::Net)?;
        let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
        let _ = s.set_nodelay(true);
        let mut ch = [0u8; 16];
        s.read_exact(&mut ch).map_err(|_| Fail::Net)?;
        let msg = obj! {"token" => token, "action" => action, "payload" => p.clone()}.to_string();
        put(&mut s, &seal(&self.key, &[&ch[..], b"req"].concat(), msg.as_bytes()).map_err(|_| Fail::Net)?).map_err(|_| Fail::Net)?;
        let r = take(&mut s, MAX * 4).map_err(|_| Fail::Net)?;
        if r == b"BAD" {
            return Err(Fail::Code);
        }
        let r = unseal(&self.key, &[&ch[..], b"res"].concat(), &r).map_err(|_| Fail::Code)?;
        let v: Value = serde_json::from_slice(&r).map_err(|_| Fail::Net)?;
        Ok(match v.get("ok") {
            Some(x) => Ok(x.clone()),
            None => Err(gs(&v, "err")),
        })
    }
}

/// هذا الجهاز: إما رئيسي يملك قاعدة البيانات، أو متصل بحاسبة رئيسية
pub struct Device {
    dir: PathBuf,
    port: u16,
    state: Mutex<State>,
}
struct State {
    app: Shared,
    server: Option<Server>,
    server_error: String,
    remote: Option<Remote>,
}

impl Device {
    pub fn open(dir: &Path, backups: &Path, port: u16) -> R<Device> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let app = Arc::new(Mutex::new(App::open(&dir.join("mizan2.db"), backups)?));
        let remote = std::fs::read(dir.join("device.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| {
            let code = gs(&v, "code");
            Remote { addr: gs(&v, "addr"), id: gs(&v, "id"), key: key(&code), code }
        });
        let d = Device { dir: dir.to_path_buf(), port, state: Mutex::new(State { app, server: None, server_error: String::new(), remote }) };
        d.sync_server();
        Ok(d)
    }

    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// يشغل الخادم أو يوقفه حسب الإعدادات
    fn sync_server(&self) {
        let mut s = self.st();
        s.server = None;
        s.server_error.clear();
        let on = s.remote.is_none() && lock(&s.app).setting("lan").map(|v| v == "1").unwrap_or(false);
        if on {
            for i in 0..5 {
                match serve(s.app.clone(), self.port) {
                    Ok(x) => {
                        s.server = Some(x);
                        s.server_error.clear();
                        break;
                    }
                    Err(e) => s.server_error = e,
                }
                std::thread::sleep(Duration::from_millis(100 * (i + 1)));
            }
        }
    }

    fn save_remote(&self, r: &Remote) -> R<()> {
        let v = obj! {"addr" => r.addr.clone(), "id" => r.id.clone(), "code" => r.code.clone()};
        std::fs::write(self.dir.join("device.json"), v.to_string()).map_err(|e| format!("تعذر حفظ إعداد الاتصال: {e}"))
    }

    pub fn call(&self, token: &str, action: &str, p: &Value) -> R<Value> {
        match action {
            "device_discover" => return Ok(Value::from(discover(self.port))),
            "device_connect" => return self.connect(p),
            "device_disconnect" => {
                let _ = std::fs::remove_file(self.dir.join("device.json"));
                self.st().remote = None;
                self.sync_server();
                return Ok(Value::Null);
            }
            _ => {}
        }
        let (app, remote) = {
            let s = self.st();
            (s.app.clone(), s.remote.clone())
        };
        let Some(r) = remote else {
            let mut out = lock(&app).call(token, action, p, false)?;
            if matches!(action, "network_save" | "backup_restore") {
                self.sync_server();
            }
            if matches!(action, "network" | "network_save") {
                set(&mut out, "error", self.st().server_error.clone());
            }
            return Ok(out);
        };
        let res = match r.request(self.port, token, action, p) {
            // قد يكون عنوان الرئيسية تغير: نبحث عنها بمعرّفها عند أول تحميل للشاشة ثم نعيد المحاولة
            Err(Fail::Net) if action == "boot" => match discover(self.port).into_iter().find(|v| gs(v, "id") == r.id) {
                Some(v) => {
                    let r2 = Remote { addr: gs(&v, "addr"), ..r.clone() };
                    let _ = self.save_remote(&r2);
                    self.st().remote = Some(r2.clone());
                    r2.request(self.port, token, action, p)
                }
                None => Err(Fail::Net),
            },
            x => x,
        };
        match res {
            Ok(x) => {
                let mut x = x?;
                if action == "boot" {
                    set(&mut x, "client", r.addr);
                }
                Ok(x)
            }
            Err(Fail::Net) => Err(OFFLINE.into()),
            Err(Fail::Code) => Err("تغير رمز الربط في الحاسبة الرئيسية. أعد ربط هذا الجهاز.".into()),
        }
    }

    fn connect(&self, p: &Value) -> R<Value> {
        let code = text(p, "code");
        if admin::plain_code(&code).len() != 16 {
            return Err("رمز الربط 16 حرفاً ورقماً. انسخه كما يظهر في الحاسبة الرئيسية.".into());
        }
        let mut r = Remote { addr: text(p, "addr"), id: String::new(), key: key(&code), code };
        match r.request(self.port, "", "boot", &Value::Null) {
            Ok(Ok(v)) => {
                r.id = discover(self.port).iter().find(|x| gs(x, "addr") == r.addr).map(|x| gs(x, "id")).unwrap_or_default();
                self.save_remote(&r)?;
                self.st().remote = Some(r);
                self.sync_server();
                Ok(v)
            }
            Ok(Err(e)) => Err(e),
            Err(Fail::Code) => Err("رمز الربط غير صحيح.".into()),
            Err(Fail::Net) => Err(OFFLINE.into()),
        }
    }
}
