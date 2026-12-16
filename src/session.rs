use crate::engine::{self, Crop, Size};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, path::PathBuf, sync::mpsc::Receiver, time::SystemTime};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Ready,
    OpenLink {
        url: String,
    },
    Pick,
    Folder,
    Exit,
    Settings {
        size: Size,
        ext: String,
        light: bool,
        grid: bool,
    },
    Forget {
        ids: Vec<u64>,
    },
    Show {
        id: u64,
    },
    Sample {
        edit: Crop,
        size: Size,
        token: u64,
    },
    Export {
        folder: PathBuf,
        edits: Vec<Crop>,
        size: Size,
        ext: String,
    },
}
pub enum Job {
    Load(PathBuf),
    Ui(Command),
    Save(PathBuf, Vec<Crop>, Size, String),
}
struct Source {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
}
impl Source {
    fn check(&self) -> Result<()> {
        let info = self
            .path
            .metadata()
            .context("No se encuentra el original")?;
        ensure!(
            info.modified().ok() == self.modified && self.len == info.len(),
            "El original cambió. Vuelve a importarlo"
        );
        Ok(())
    }
}
#[derive(Default)]
struct Session {
    sources: HashMap<u64, Source>,
    next: u64,
    cache: Option<(u64, image::RgbImage)>,
}
impl Session {
    fn photo(&mut self, id: u64) -> Result<&image::RgbImage> {
        let src = self.sources.get(&id).context("Foto no disponible")?;
        src.check()?;
        if self.cache.as_ref().map(|v| v.0) != Some(id) {
            self.cache = None;
            self.cache = Some((id, engine::open(&src.path)?));
        }
        Ok(&self.cache.as_ref().unwrap().1)
    }
    fn add(&mut self, path: PathBuf, det: &mut dyn rustface::Detector) -> Result<Value> {
        let info = path.metadata()?;
        ensure!(info.is_file(), "Selecciona archivos de imagen");
        let photo = engine::open(&path)?;
        let found =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine::faces(det, &photo)))
                .unwrap_or_default();
        let thumb = STANDARD.encode(engine::preview(&photo, 160)?);
        self.next += 1;
        let id = self.next;
        let msg = json!({"type":"added","id":id,"name":path.file_name().unwrap().to_string_lossy(),
            "w":photo.width(),"h":photo.height(),"bytes":info.len(),"faces":found,"thumb":thumb});
        self.sources.insert(
            id,
            Source {
                path,
                modified: info.modified().ok(),
                len: info.len(),
            },
        );
        if self.cache.is_none() {
            self.cache = Some((id, photo))
        }
        Ok(msg)
    }
    fn command(&mut self, cmd: Command) -> Result<Value> {
        Ok(match cmd {
            Command::Forget { ids } => {
                for id in ids {
                    self.sources.remove(&id);
                    if self.cache.as_ref().is_some_and(|c| c.0 == id) {
                        self.cache = None
                    }
                }
                Value::Null
            }
            Command::Show { id } => {
                let data = engine::preview(self.photo(id)?, 2000)?;
                json!({"type":"photo","id":id,"image":STANDARD.encode(data)})
            }
            Command::Sample { edit, size, token } => {
                let jpeg = engine::render(self.photo(edit.id)?, edit, size)?;
                let small = if size.width.max(size.height) <= 512 {
                    STANDARD.encode(&jpeg)
                } else {
                    STANDARD.encode(engine::preview(
                        &image::load_from_memory(&jpeg)?.into_rgb8(),
                        360,
                    )?)
                };
                json!({"type":"sample","token":token,"id":edit.id,"bytes":jpeg.len(),"image":small})
            }
            _ => Value::Null,
        })
    }
    fn save(
        &mut self,
        dir: &std::path::Path,
        edit: Crop,
        size: Size,
        ext: &str,
    ) -> Result<PathBuf> {
        let data = engine::render(self.photo(edit.id)?, edit, size)?;
        engine::save(dir, &self.sources[&edit.id].path, ext, &data)
    }
}

pub fn run(rx: Receiver<Job>, send: impl Fn(Value)) {
    let mut state = Session::default();
    let mut detector = engine::detector();
    for job in rx {
        match job {
            Job::Load(path) => {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let msg = guard(|| state.add(path, detector.as_mut()))
                    .unwrap_or_else(|e| json!({"type":"failed","message":format!("{name} · {e}")}));
                send(msg)
            }
            Job::Ui(cmd) => {
                let msg = guard(|| state.command(cmd))
                    .unwrap_or_else(|e| json!({"type":"error","message":e.to_string()}));
                if !msg.is_null() {
                    send(msg)
                }
            }
            Job::Save(dir, edits, size, ext) => {
                let mut errors = vec![];
                let mut names = vec![];
                for (index, edit) in edits.into_iter().enumerate() {
                    match guard(|| state.save(&dir, edit, size, &ext)) {
                        Ok(file) => {
                            names.push(file.file_name().unwrap().to_string_lossy().to_string())
                        }
                        Err(e) => {
                            let name = state
                                .sources
                                .get(&edit.id)
                                .and_then(|s| s.path.file_name())
                                .unwrap_or_default()
                                .to_string_lossy();
                            errors.push(format!("{name} · {e}"));
                        }
                    }
                    send(json!({"type":"progress","done":index+1}))
                }
                send(
                    json!({"type":"saved","names":names,"errors":errors,"folder":dir.to_string_lossy()}),
                )
            }
        }
    }
}
fn guard<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .map_err(|_| anyhow::anyhow!("No se pudo procesar esta imagen"))?
}
