// Opens the database and creates the window.
//
// Security: the page is treated as untrusted. It can only call the commands below and the `study:` data scheme,
// can't navigate away, can't open windows, and is granted no plugin permissions (see capabilities/default.json).
// The Content-Security-Policy is in src/renderer/index.html.

mod database;
mod fetch_text;
mod files;

use std::sync::Mutex;

use database::Database;
use tauri::http::{header, Method, Request, Response, StatusCode};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/** The origin of the app's own page on macOS. */
const PAGE_ORIGIN: &str = "tauri://localhost";

#[tauri::command]
async fn read_md(path: String) -> Result<String, String> {
    files::read_markdown(&path)
}

#[tauri::command]
async fn read_image(markdown_path: String, image_path: String) -> Result<files::Picture, String> {
    files::read_picture(&markdown_path, &image_path)
}

#[tauri::command]
async fn fetch_text(address: String) -> Result<fetch_text::FetchedText, String> {
    fetch_text::fetch_text(&address).await
}

#[tauri::command]
async fn pick_md(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let chosen = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown", "txt"])
        .blocking_pick_file();
    match chosen {
        None => Ok(None),
        Some(file) => file
            .into_path()
            .map(|path| Some(path.to_string_lossy().into_owned()))
            .map_err(|error| error.to_string()),
    }
}

/** Saves an exported exam where the user chooses: the page never says where to write. */
#[tauri::command]
async fn save_md(app: tauri::AppHandle, file_name: String, text: String) -> Result<Option<String>, String> {
    let chosen = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown", "txt"])
        .set_file_name(files::safe_file_name(&file_name))
        .blocking_save_file();
    match chosen {
        None => Ok(None),
        Some(file) => {
            let path = file.into_path().map_err(|error| error.to_string())?;
            files::write_markdown(&path, &text).map(|saved| Some(saved.to_string_lossy().into_owned()))
        }
    }
}

/** Opens a link in the user's browser, if it is an ordinary secure web address. Anything else is ignored. */
#[tauri::command]
fn open_link(app: tauri::AppHandle, url: String) -> Result<(), String> {
    match url::Url::parse(&url) {
        Ok(parsed) if parsed.scheme() == "https" => app
            .opener()
            .open_url(parsed.as_str(), None::<&str>)
            .map_err(|error| error.to_string()),
        _ => Ok(()),
    }
}

/**
 * The page reads and writes its data synchronously, which commands can't do, so these two are served on a private
 * scheme that the page calls with a synchronous request: GET study://localhost/data and POST of the same.
 */
fn answer_data(database: &Mutex<Database>, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let respond = |status: StatusCode, body: Vec<u8>| {
        Response::builder()
            .status(status)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, PAGE_ORIGIN)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(body)
            .expect("fixed headers are valid")
    };
    let origin = request.headers().get(header::ORIGIN).and_then(|value| value.to_str().ok());
    if origin.is_some_and(|origin| origin != PAGE_ORIGIN) || request.uri().path() != "/data" {
        return respond(StatusCode::FORBIDDEN, b"Untrusted sender".to_vec());
    }
    let result = database
        .lock()
        .map_err(|_| "The database is unavailable.".to_string())
        .and_then(|mut database| match *request.method() {
            Method::GET => database
                .load()
                .and_then(|data| serde_json::to_vec(&data).map_err(|error| error.to_string())),
            Method::POST => serde_json::from_slice(request.body())
                .map_err(|error| format!("That data can't be saved: {error}"))
                .and_then(|data| database.save(&data))
                .map(|()| b"null".to_vec()),
            _ => Err("Unsupported request".to_string()),
        });
    match result {
        Ok(body) => respond(StatusCode::OK, body),
        Err(message) => respond(StatusCode::INTERNAL_SERVER_ERROR, message.into_bytes()),
    }
}

fn main() {
    tauri::Builder::default()
        // Only one copy may run: each save replaces the whole database, so two copies would undo each other's changes.
        // A second launch brings the first window forward instead. Registered first, as the plugin requires.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _folder| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .invoke_handler(tauri::generate_handler![read_md, read_image, fetch_text, pick_md, save_md, open_link])
        .register_uri_scheme_protocol("study", |context, request| {
            answer_data(&context.app_handle().state::<Mutex<Database>>(), &request)
        })
        .setup(|app| {
            // The folder the Electron version used, so its exams and classes carry straight over.
            let folder = app.path().data_dir()?.join("art-history-study");
            std::fs::create_dir_all(&folder)?;
            app.manage(Mutex::new(Database::open(&folder.join("study.sqlite"))?));

            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Art History Study Buddy")
                .inner_size(560.0, 780.0)
                // The app is a single page: never let a stray link or redirect navigate the window away.
                .on_navigation(|url| url.scheme() == "tauri" && url.host_str() == Some("localhost"))
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
