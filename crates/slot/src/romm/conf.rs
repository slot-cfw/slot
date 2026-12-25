use std::fs;
use std::io;
use std::path::Path;

pub const ROMM_CONF: &str = "Config/romm.conf";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Protocol {
    #[default]
    Https,
    Http,
}

impl Protocol {
    fn name(self) -> &'static str {
        match self {
            Protocol::Https => "https",
            Protocol::Http => "http",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RommConf {
    pub protocol: Protocol,
    pub server: String,
    pub port: Option<u16>,
    pub self_signed: bool,
    pub device_id: Option<String>,
}

impl RommConf {
    pub fn load(root: &Path) -> RommConf {
        match fs::read_to_string(root.join(ROMM_CONF)) {
            Ok(text) => parse(&text),
            Err(_) => RommConf::default(),
        }
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = root.join(ROMM_CONF);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        slot_store::atomic_write(&path, render(self).as_bytes())
    }

    pub fn host(&self) -> &str {
        let typed = self.server.trim();
        let bare = ["https://", "http://"]
            .iter()
            .find_map(|scheme| {
                let head = typed.get(..scheme.len())?;
                head.eq_ignore_ascii_case(scheme)
                    .then(|| &typed[scheme.len()..])
            })
            .unwrap_or(typed);
        bare.split(['/', '?', '#']).next().unwrap_or("")
    }

    pub fn origin(&self) -> String {
        match self.port {
            Some(port) => format!("{}://{}:{}", self.protocol.name(), self.host(), port),
            None => format!("{}://{}", self.protocol.name(), self.host()),
        }
    }

    pub fn paired(&self) -> bool {
        self.device_id.is_some()
    }

    pub fn unpair(&mut self) {
        self.device_id = None;
    }
}

fn parse(text: &str) -> RommConf {
    let mut conf = RommConf::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "protocol" => {
                conf.protocol = match value {
                    "http" => Protocol::Http,
                    _ => Protocol::Https,
                }
            }
            "server" => conf.server = value.to_string(),
            "port" => conf.port = value.parse().ok(),
            "self_signed" => conf.self_signed = value == "true",
            "device_id" => conf.device_id = some(value),
            _ => {}
        }
    }
    conf
}

fn some(value: &str) -> Option<String> {
    match value.is_empty() {
        true => None,
        false => Some(value.to_string()),
    }
}

fn render(conf: &RommConf) -> String {
    let mut out = String::new();
    out.push_str(&format!("protocol={}\n", conf.protocol.name()));
    out.push_str(&format!("server={}\n", conf.server));
    if let Some(port) = conf.port {
        out.push_str(&format!("port={port}\n"));
    }
    out.push_str(&format!("self_signed={}\n", conf.self_signed));
    if let Some(id) = &conf.device_id {
        out.push_str(&format!("device_id={id}\n"));
    }
    out
}
