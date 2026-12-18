//! Browser shell. The document, editor widgets, picking, meshes and shaders
//! are the same ones used by the desktop application.
use crate::{extension, Document, Editor};
use eframe::{egui, egui_wgpu::WgpuSetup, web_sys::HtmlCanvasElement, WebRunner};
use std::{cell::RefCell, path::Path};
use wasm_bindgen::prelude::*;

thread_local! {
    static RUNNER: RefCell<Option<WebRunner>> = const { RefCell::new(None) };
    static CONTEXT: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    static INBOX: RefCell<Option<(String,String)>> = const { RefCell::new(None) };
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = simulationPick)]
    pub fn pick(csv: bool);
    #[wasm_bindgen(catch,js_namespace = window,js_name = simulationSave)]
    fn save(name: &str, text: &str) -> Result<(), JsValue>;
}

#[wasm_bindgen]
pub async fn start_editor(canvas: HtmlCanvasElement) -> Result<(), JsValue> {
    let runner = WebRunner::new();
    let mut options = eframe::WebOptions::default();
    // Use wgpu's WebGL 2 backend on the web, including on machines where
    // navigator.gpu exists but the adapter cannot present frames.
    if let WgpuSetup::CreateNew(config) = &mut options.wgpu_options.wgpu_setup {
        config.instance_descriptor.backends = wgpu::Backends::GL;
        let defaults = config.device_descriptor.clone();
        config.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut device = defaults(adapter);
            // Both the scene and egui use a single color target per pass.
            // WebGL devices can expose fewer than wgpu's default eight.
            device.required_limits.max_color_attachments = 1;
            device.required_limits.max_texture_dimension_2d =
                adapter.limits().max_texture_dimension_2d.min(8192);
            device
        });
    }
    runner
        .start(
            canvas,
            options,
            Box::new(|cc| {
                CONTEXT.with(|c| c.replace(Some(cc.egui_ctx.clone())));
                Ok(Box::new(Editor::new(cc)))
            }),
        )
        .await?;
    RUNNER.with(|r| r.replace(Some(runner)));
    Ok(())
}

#[wasm_bindgen]
pub fn open_file(name: String, text: String) {
    INBOX.with(|slot| slot.replace(Some((name, text))));
    request_repaint();
}

#[wasm_bindgen]
pub fn request_repaint() {
    CONTEXT.with(|ctx| {
        if let Some(c) = ctx.borrow().as_ref() {
            c.request_repaint();
        }
    });
}

impl Editor {
    pub fn receive(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let uploaded = INBOX.with(|slot| slot.take());
        let dropped = ctx.input(|i| i.raw.dropped_files.first().cloned());
        let (name, text) = if let Some(file) = uploaded {
            file
        } else if let Some(file) = dropped {
            let bytes = file.bytes.ok_or("Could not read the file")?;
            (
                file.name,
                std::str::from_utf8(&bytes)
                    .map_err(|_| "Expected UTF-8 text")?
                    .to_owned(),
            )
        } else {
            return Ok(());
        };
        let path = Path::new(&name);
        if extension(path) == "csv" {
            self.message = Some((self.doc.import_text(&text)?, false));
        } else {
            self.replace(Document::decode(path, &text)?);
        }
        Ok(())
    }

    pub fn download(&mut self, name: &str, model: bool) -> Result<(), String> {
        let text = if model {
            simulation_editor::scene::write_model(&self.doc.p.objects)?
        } else {
            self.doc.p.to_json()?
        };
        save(name, &text).map_err(|_| "Could not start download")?;
        if !model {
            self.doc.mark_saved();
        }
        self.message = Some((format!("Download requested · {name}"), false));
        Ok(())
    }
}
