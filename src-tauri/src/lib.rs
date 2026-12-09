//! MyIAStudio — studio de création vidéo IA : script, voix, visuels, sous-titres, montage,
//! publication programmée sur YouTube, TikTok et Instagram.

mod commands;
mod db;
mod error;
mod free;
mod media;
mod models;
mod pipeline;
mod prompts;
mod providers;
mod settings;
mod social;
mod state;
mod util;
mod vault;

use state::{Core, Paths, Shared};
use std::path::Path;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::MacosLauncher;

const FONTS: &[(&str, &[u8])] = &[
    ("Poppins-ExtraBold.ttf", include_bytes!("../fonts/Poppins-ExtraBold.ttf")),
    ("Anton-Regular.ttf", include_bytes!("../fonts/Anton-Regular.ttf")),
];

/// Copie les polices embarquées (sous-titres) dans le dossier de l'application.
fn install_fonts(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in FONTS {
        let p = dir.join(name);
        let same = std::fs::metadata(&p).map(|m| m.len() == bytes.len() as u64).unwrap_or(false);
        if !same {
            std::fs::write(&p, bytes)?;
        }
    }
    Ok(())
}

fn init_core(app: &AppHandle) -> Result<Shared, Box<dyn std::error::Error>> {
    let app_data = app.path().app_data_dir()?;
    std::fs::create_dir_all(&app_data)?;
    let default_output = app
        .path()
        .video_dir()
        .or_else(|_| app.path().document_dir())
        .map(|d| d.join("MyIAStudio"))
        .unwrap_or_else(|_| app_data.join("videos"));
    let paths = Paths {
        fonts: app_data.join("fonts"),
        bin: app_data.join("bin"),
        styles: app_data.join("styles"),
        tmp: app_data.join("tmp"),
        default_output,
        app_data: app_data.clone(),
    };
    // Les fichiers temporaires d'une session précédente ne servent plus.
    let _ = std::fs::remove_dir_all(&paths.tmp);
    for d in [&paths.bin, &paths.styles, &paths.tmp] {
        std::fs::create_dir_all(d)?;
    }
    install_fonts(&paths.fonts)?;
    let db = db::Db::open(&app_data.join("myiastudio.db"))?;
    let vault = vault::Vault::load(&app_data, &db)?;
    models::recover_interrupted_projects(&db)?;
    models::recover_interrupted_posts(&db)?;
    let s = settings::load(&db).unwrap_or_default();
    let core = Core {
        app: app.clone(),
        db,
        vault,
        http: state::build_http()?,
        paths,
        jobs: Default::default(),
        ffmpeg: Default::default(),
        pipeline_slots: tokio::sync::Semaphore::new(s.max_parallel_projects.clamp(1, 4) as usize),
        publish_lock: Default::default(),
        eleven_lock: Default::default(),
        scheduler_wake: tokio::sync::Notify::new(),
    };
    // Aperçus (vidéos, images, voix) : le dossier de sortie peut être n'importe où (autre disque...).
    let mut roots = vec![core.output_dir()];
    for p in models::list_projects(&core.db).unwrap_or_default() {
        if let Some(parent) = std::path::Path::new(&p.dir).parent() {
            if !roots.iter().any(|r| r == parent) {
                roots.push(parent.to_path_buf());
            }
        }
    }
    for r in roots {
        let _ = app.asset_protocol_scope().allow_directory(&r, true);
    }
    Ok(Arc::new(core))
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Ouvrir MyIAStudio", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter (stoppe les publications programmées)", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("MyIAStudio")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "show" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log = tauri_plugin_log::Builder::new()
        .level(log::LevelFilter::Info)
        .level_for("reqwest", log::LevelFilter::Warn)
        .level_for("hyper_util", log::LevelFilter::Warn)
        .targets([
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir { file_name: Some("myiastudio".into()) }),
        ])
        .max_file_size(5_000_000)
        .build();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(log)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .setup(|app| {
            let core = init_core(app.handle())?;
            app.manage(core.clone());
            social::scheduler::spawn(core);
            if let Err(e) = build_tray(app) {
                log::warn!("Icône de la zone de notification indisponible : {e}");
            }
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            log::info!("MyIAStudio {} démarré", env!("CARGO_PKG_VERSION"));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let keep = window.try_state::<Shared>().map(|c| c.settings().minimize_to_tray).unwrap_or(false);
                    if keep {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::detect_ffmpeg,
            commands::app::download_ffmpeg,
            commands::app::get_settings,
            commands::app::save_settings,
            commands::app::list_secrets,
            commands::app::set_secret,
            commands::app::delete_secret,
            commands::app::test_provider,
            commands::app::list_models,
            commands::app::configured_providers,
            commands::app::list_prompts,
            commands::app::save_prompt,
            commands::app::reset_prompt,
            commands::app::open_path,
            commands::app::reveal_path,
            commands::app::open_url,
            commands::app::dashboard,
            commands::projects::create_projects,
            commands::projects::list_projects,
            commands::projects::get_project_detail,
            commands::projects::start_project,
            commands::projects::cancel_project,
            commands::projects::approve_script,
            commands::projects::update_scenes,
            commands::projects::update_project_metadata,
            commands::projects::regenerate_metadata,
            commands::projects::update_project_config,
            commands::projects::regenerate_scene,
            commands::projects::regenerate_step,
            commands::projects::duplicate_project,
            commands::projects::delete_project,
            commands::projects::publishable_projects,
            commands::projects::now_ts,
            commands::studio::studio_get,
            commands::studio::studio_send,
            commands::studio::studio_generate,
            commands::studio::studio_redo,
            commands::studio::studio_new_metadata,
            commands::studio::studio_translate,
            commands::studio::studio_recent,
            commands::studio::set_video_approved,
            commands::studio::approved_videos,
            commands::styles::list_styles,
            commands::styles::save_style,
            commands::styles::delete_style,
            commands::styles::analyze_style,
            commands::styles::classify_files,
            commands::voices::list_eleven_accounts,
            commands::voices::add_eleven_account,
            commands::voices::update_eleven_account,
            commands::voices::recheck_eleven_account,
            commands::voices::delete_eleven_account,
            commands::voices::refresh_eleven_accounts,
            commands::voices::reorder_eleven_accounts,
            commands::voices::list_voices,
            commands::voices::list_voice_models,
            commands::voicestudio::voicestudio_status,
            commands::voicestudio::voicestudio_install,
            commands::voicestudio::voicestudio_install_cancel,
            commands::voicestudio::voicestudio_install_state,
            commands::voicestudio::voicestudio_open,
            commands::voicestudio::voicestudio_start,
            commands::voicestudio::voicestudio_catalog,
            commands::voicestudio::voicestudio_clone,
            commands::voicestudio::voicestudio_design,
            commands::voicestudio::voicestudio_archetypes,
            commands::voicestudio::voicestudio_use_archetype,
            commands::voicestudio::voicestudio_archetype_preview,
            commands::voicestudio::voicestudio_try,
            commands::voicestudio::voicestudio_rename,
            commands::voicestudio::voicestudio_delete,
            commands::voicestudio::voicestudio_speak,
            commands::voicestudio::voicestudio_history,
            commands::voicestudio::voicestudio_history_delete,
            commands::voicestudio::voicestudio_history_star,
            commands::voicestudio::voicestudio_history_clear,
            commands::voicestudio::voicestudio_media,
            commands::voicestudio::voicestudio_export,
            commands::voicestudio::voicestudio_voice_audio,
            commands::voicestudio::voicestudio_transcribe_file,
            commands::voicestudio::voicestudio_convert,
            commands::voicestudio::voicestudio_sfx_status,
            commands::voicestudio::voicestudio_sfx,
            commands::voicestudio::voicestudio_clean,
            commands::voicestudio::voicestudio_book_import,
            commands::voicestudio::voicestudio_book_plan,
            commands::voicestudio::voicestudio_book_start,
            commands::voicestudio::voicestudio_dub_start,
            commands::voicestudio::voicestudio_jobs,
            commands::voicestudio::voicestudio_job_cancel,
            commands::voicestudio::voicestudio_job_dismiss,
            commands::voicestudio::voicestudio_folder,
            commands::voicestudio::voicestudio_save_text,
            commands::social::list_social_accounts,
            commands::social::connect_social,
            commands::social::connect_instagram_token,
            commands::social::check_social_account,
            commands::social::disconnect_social,
            commands::social::list_posts,
            commands::social::schedule_posts,
            commands::social::update_post,
            commands::social::cancel_post,
            commands::social::publish_post_now,
            commands::social::delete_post,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer MyIAStudio");

    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            show_main(_app);
        }
    });
}
