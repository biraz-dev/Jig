#[cfg(target_arch = "wasm32")]
#[path = "../browser_storage.rs"]
mod browser_storage;
#[cfg(target_arch = "wasm32")]
#[path = "../draft_storage.rs"]
mod draft_storage;
#[cfg(target_arch = "wasm32")]
#[path = "../settings_storage.rs"]
mod settings_storage;
#[cfg(target_arch = "wasm32")]
#[path = "../settings_ui.rs"]
mod settings_ui;
#[cfg(target_arch = "wasm32")]
#[path = "../web.rs"]
mod web;

#[cfg(target_arch = "wasm32")]
#[path = "../web_theme.rs"]
mod web_theme;

#[cfg(target_arch = "wasm32")]
#[path = "../text_input.rs"]
mod text_input;

#[cfg(target_arch = "wasm32")]
#[path = "../calendar_ui.rs"]
mod calendar_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../date_picker_ui.rs"]
mod date_picker_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../stl_ui.rs"]
mod stl_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../timeline_ui.rs"]
mod timeline_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../notes_ui.rs"]
mod notes_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../task_templates_ui.rs"]
mod task_templates_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../spreadsheet_ui.rs"]
mod spreadsheet_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../chart_ui.rs"]
mod chart_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../sheet_controls_ui.rs"]
mod sheet_controls_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../pdf_import_ui.rs"]
mod pdf_import_ui;

#[cfg(target_arch = "wasm32")]
#[path = "../weather_client.rs"]
mod weather_client;
#[cfg(target_arch = "wasm32")]
#[path = "../weather_ui.rs"]
mod weather_ui;

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::{JsCast, JsValue};
    wasm_bindgen_futures::spawn_local(async {
        let result = async {
            let document = web_sys::window()
                .ok_or("No browser window")?
                .document()
                .ok_or("No document")?;
            let canvas = document
                .get_element_by_id("jig_canvas")
                .ok_or("Missing dashboard canvas")?
                .dyn_into::<web_sys::HtmlCanvasElement>()?;
            let runner = eframe::WebRunner::new();
            runner
                .start(
                    canvas,
                    eframe::WebOptions::default(),
                    Box::new(|cc| Ok(Box::new(web::BrowserApp::new(cc)))),
                )
                .await?;
            // Keep the runner alive for the lifetime of this browser page.
            std::mem::forget(runner);
            started();
            Ok::<(), JsValue>(())
        }
        .await;
        if let Err(error) = result {
            failed(&format!("{error:?}"));
        }
    });
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = jigStarted)]
    fn started();
    #[wasm_bindgen(js_name = jigFailed)]
    fn failed(message: &str);
}
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("Build the browser preview with: trunk serve --public-url / (see docs/preview.md)");
}
