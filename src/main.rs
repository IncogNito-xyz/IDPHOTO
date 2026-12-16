#![windows_subsystem = "windows"]

mod about;
mod engine;
mod session;

use serde_json::{Value, json};
use session::{Command, Job};
use std::{collections::VecDeque, fs, path::PathBuf, sync::mpsc};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, Theme, WindowBuilder},
};
use wry::{DragDropEvent, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

enum Message {
    Action(Command),
    Files(Vec<PathBuf>),
    Data(Value),
}
fn html() -> String {
    include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("/*ICONS*/", include_str!("../ui/icons.js"))
        .replace("/*EDITOR*/", include_str!("../ui/editor.js"))
}

fn main() {
    if let Err(e) = launch() {
        rfd::MessageDialog::new()
            .set_title("IDPhoto")
            .set_description(format!(
                "No se pudo iniciar IDPhoto. Comprueba que WebView2 esté instalado.\n{e}"
            ))
            .show();
    }
}
fn launch() -> anyhow::Result<()> {
    let home = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("IDPhoto");
    fs::create_dir_all(&home)?;
    let settings = home.join("ajustes.json");
    let mut prefs: Value = fs::read(&settings)
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or(Value::Null);
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let logo = image::load_from_memory(include_bytes!("../assets/icon.png"))?.into_rgba8();
    let icon = Icon::from_rgba(logo.to_vec(), logo.width(), logo.height())?;
    let theme = |light: bool| Some(if light { Theme::Light } else { Theme::Dark });
    let window = WindowBuilder::new()
        .with_title("IDPhoto")
        .with_inner_size(LogicalSize::new(1280., 800.))
        .with_min_inner_size(LogicalSize::new(920., 580.))
        .with_theme(theme(prefs["light"] == true))
        .with_window_icon(Some(icon))
        .build(&event_loop)?;
    let ipc = event_loop.create_proxy();
    let drag = event_loop.create_proxy();
    let out = event_loop.create_proxy();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        session::run(rx, |data| {
            let _ = out.send_event(Message::Data(data));
        })
    });
    let mut context = WebContext::new(Some(home.join("WebView")));
    // NavigateToString starts with a data URI on WebView2. Only the initial
    // embedded document may navigate in this window.
    let first_navigation = std::cell::Cell::new(true);
    let web = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(html())
        .with_background_color((25, 26, 30, 255))
        .with_default_context_menus(false)
        .with_navigation_handler(move |_| first_navigation.replace(false))
        .with_ipc_handler(move |request| {
            if let Ok(cmd) = serde_json::from_str(request.body()) {
                let _ = ipc.send_event(Message::Action(cmd));
            }
        })
        .with_drag_drop_handler(move |e| {
            let msg = match e {
                DragDropEvent::Enter { .. } => Message::Data(json!({"type":"drag","over":true})),
                DragDropEvent::Leave => Message::Data(json!({"type":"drag","over":false})),
                DragDropEvent::Drop { paths, .. } => Message::Files(paths),
                _ => return true,
            };
            let _ = drag.send_event(msg);
            true
        })
        .build(&window)?;
    let proxy = event_loop.create_proxy();
    let mut queue: VecDeque<PathBuf> = VecDeque::new();
    let mut loading = false;
    let mut saving = false;
    let mut initial: Vec<_> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect();
    event_loop.run(move|event,_,flow|{
        *flow=ControlFlow::Wait;
        let send=|data:Value|{let _=web.evaluate_script(&format!("window.receive({data})"));};
        match event {
            Event::WindowEvent{event:WindowEvent::CloseRequested,..} | Event::UserEvent(Message::Action(Command::Exit))=>{
                if saving{send(json!({"type":"error","message":"Espera a que termine la exportación"}))}
                else{*flow=ControlFlow::Exit}
            }
            Event::UserEvent(Message::Action(cmd))=> match cmd{
                Command::Ready=>{
                    send(json!({"type":"ready","prefs":prefs,"credits":about::CREDITS}));
                    if !initial.is_empty(){let _=proxy.send_event(Message::Files(std::mem::take(&mut initial)));}
                }
                Command::OpenLink{url}=>{
                    if !about::open(&url) {
                        send(json!({"type":"linkError"}));
                    }
                }
                Command::Settings{size,ext,light,grid}=>{
                    if size.validate().is_ok() && matches!(ext.as_str(),"jpg"|"jpeg") {
                        prefs=json!({"size":size,"ext":ext,"light":light,"grid":grid});
                        window.set_theme(theme(light));
                        if fs::write(&settings,prefs.to_string()).is_err(){send(json!({"type":"error","message":"No se guardaron las preferencias"}))}
                    }
                }
                Command::Pick=>{
                    if let Some(files)=rfd::FileDialog::new().set_parent(&window).set_title("Importar fotos")
                        .add_filter("Fotografías",&["jpg","jpeg","png","webp","bmp","tif","tiff"]).pick_files(){
                        let _=proxy.send_event(Message::Files(files));
                    }
                }
                Command::Folder=>{
                    if let Some(folder)=rfd::FileDialog::new().set_parent(&window).set_title("Guardar fotos en…").pick_folder(){
                        send(json!({"type":"folder","folder":folder.to_string_lossy()}))
                    }
                }
                Command::Export{edits,size,ext,folder}=>{
                    if saving{return}
                    if folder.is_absolute() && folder.is_dir() {
                        saving=true;
                        let _=tx.send(Job::Save(folder,edits,size,ext));
                    }else{send(json!({"type":"badFolder"}))}
                }
                other=>{let _=tx.send(Job::Ui(other));}
            }
            Event::UserEvent(Message::Files(paths))=>{
                send(json!({"type":"loading","count":paths.len()}));
                queue.extend(paths);
            }
            Event::UserEvent(Message::Data(data))=>{
                if data["type"]=="added" || data["type"]=="failed" {loading=false}
                if data["type"]=="saved" {saving=false}
                send(data)
            }
            _=>{}
        }
        if !loading && let Some(path)=queue.pop_front(){
            loading=true;
            let _=tx.send(Job::Load(path));
        }
    })
}
