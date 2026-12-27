mod app_settings;
mod audio;
mod audio_output_devices;
mod avatar_layer;
mod avatar_physics;
mod avatar_render;
mod avatar_split;
mod avatars;
mod chat;
mod commands;
mod config;
mod cursor_integration;
mod db;
mod editor_quick_gen;
mod elevenlabs;
mod ephemeral;
mod fast_work;
mod fast_work_export;
mod global_shortcuts;
mod google;
mod http_api;
mod job_queue;
mod local_storage;
mod menu;
mod minimax;
mod minimax_options;
mod minimax_subtitles;
mod paradee;
mod paths;
mod playback_toast_window;
mod plugins;
mod portable_paths;
mod quick_hotkeys;
mod quick_setup_window;
mod roleplay;
mod selection_capture;
mod skins;
mod state;
mod text_filters;
mod toast_window;
mod updater;
mod usage;
mod video_commands;
mod video_export;
mod video_library;
mod video_template;
mod voice_pack;
mod voice_profiles;
mod voice_samples;
mod voicebox;
mod voicebox_server;
mod webview_media_permissions;

use std::sync::Arc;

use tauri::Emitter;
use tauri::Manager;
use tauri::RunEvent;

pub fn run() {
    #[cfg(feature = "fast-work")]
    {
        fast_work::run(tauri::generate_context!("tauri.fast-work.conf.json"));
    }

    #[cfg(not(feature = "fast-work"))]
    run_full();
}

#[cfg(not(feature = "fast-work"))]
fn run_full() {
    let app_state = match state::AppState::initialize() {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("FATAL: failed to initialize app state: {e:#}");
            std::process::exit(1);
        }
    };

    let app_state_for_exit = app_state.clone();

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init());

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }

    builder
        .manage(app_state.clone())
        .invoke_handler(tauri::generate_handler![
            commands::generate,
            commands::get_token_usage,
            commands::list_history,
            commands::list_generations_for_origin,
            commands::list_folders,
            commands::list_tags,
            commands::create_tag,
            commands::rename_tag,
            commands::delete_tag,
            commands::set_generation_tags,
            commands::create_folder,
            commands::rename_folder,
            commands::delete_folder,
            commands::move_to_folder,
            commands::list_folder_rules,
            commands::upsert_folder_rule,
            commands::delete_folder_rule,
            commands::list_jobs,
            commands::set_safe_mode,
            commands::set_privacy_mode,
            commands::cycle_privacy_mode,
            commands::approve_generations,
            commands::reject_generations,
            commands::cancel_job,
            commands::resume_job,
            commands::discard_job,
            commands::resume_all_interrupted,
            commands::discard_all_interrupted,
            commands::update_generation_title,
            commands::update_generation_ui_color,
            commands::archive_generation,
            commands::delete_generation,
            commands::read_text_file,
            commands::write_text_file,
            commands::export_generation_to_path,
            commands::export_generation_mp4_to_path,
            commands::cancel_generation_mp4_export,
            commands::get_generation_subtitles,
            commands::export_generation_subtitles,
            commands::copy_generation_mp4_to_clipboard,
            video_commands::list_video_templates,
            video_commands::get_video_template,
            video_commands::save_video_template,
            video_commands::delete_video_template,
            video_commands::duplicate_video_template,
            video_commands::new_video_template_from_preset,
            video_commands::preview_video_template_frame,
            video_commands::list_video_exports,
            video_commands::get_video_export_by_id,
            video_commands::delete_video_export_by_id,
            video_commands::copy_video_export_to_clipboard,
            commands::copy_generation_audio_to_clipboard,
            commands::reveal_in_explorer,
            commands::open_archive_folder,
            commands::pick_archive_folder,
            commands::pick_archive_folder_save,
            commands::pick_temp_folder,
            commands::get_app_settings,
            commands::set_app_settings,
            commands::probe_google,
            commands::probe_voicebox,
            commands::probe_minimax,
            commands::probe_elevenlabs,
            commands::open_quick_setup_window,
            commands::close_quick_setup_window,
            commands::test_quick_hotkey_preset,
            commands::hide_quick_hotkey_toast,
            commands::show_playback_toast,
            commands::hide_playback_toast,
            commands::playback_toast_control,
            commands::list_voices,
            commands::list_models,
            commands::voicebox_health,
            commands::voicebox_server_status,
            commands::voicebox_server_start,
            commands::voicebox_server_install,
            commands::voicebox_server_stop,
            commands::voicebox_server_log_snapshot,
            commands::voicebox_server_log_clear,
            commands::list_voicebox_profiles,
            commands::list_voicebox_models,
            commands::voicebox_list_pl_model_status,
            commands::voicebox_download_model,
            commands::voicebox_cancel_model_download,
            commands::voicebox_unload_model,
            commands::voicebox_get_profile,
            commands::voicebox_create_profile,
            commands::voicebox_update_profile,
            commands::voicebox_delete_profile,
            commands::voicebox_list_profile_samples,
            commands::voicebox_add_profile_sample,
            commands::voicebox_delete_profile_sample,
            commands::voicebox_fetch_sample_audio,
            commands::voicebox_list_history,
            commands::voicebox_get_history_item,
            commands::voicebox_delete_history_item,
            commands::voicebox_fetch_history_audio,
            commands::sync_voicebox_profile_avatar,
            commands::sync_voicebox_profile_avatars,
            commands::minimax_health,
            commands::list_minimax_models,
            commands::list_elevenlabs_models,
            commands::list_elevenlabs_voices,
            commands::list_minimax_languages,
            commands::list_minimax_preset_voices,
            commands::list_minimax_cloned_voices,
            commands::set_minimax_cloned_voice_output_vol,
            commands::sync_minimax_voices,
            commands::minimax_clone_voice,
            commands::minimax_design_voice,
            commands::minimax_delete_voice,
            commands::minimax_upload_text_file,
            commands::list_voice_samples,
            commands::ensure_voice_sample,
            commands::generate_all_voice_samples,
            commands::get_session_id,
            commands::get_cursor_integration_status,
            commands::get_app_build_info,
            updater::check_for_updates,
            commands::get_mcp_integration_status,
            commands::install_cursor_hooks,
            commands::uninstall_cursor_hooks,
            commands::export_cursor_hook_config,
            commands::set_cursor_integration,
            commands::set_cursor_dnd,
            commands::list_custom_skins,
            commands::read_custom_skin,
            commands::install_skin_archive,
            commands::export_skin,
            commands::open_skins_folder,
            commands::pick_skin_archive,
            commands::pick_skin_export_path,
            commands::export_voice_profile_pack,
            commands::import_voice_profile_pack,
            commands::export_fast_work_portable,
            commands::pick_fast_work_export_folder,
            commands::pick_voice_pack_archive,
            commands::pick_voice_pack_export_path,
            commands::import_voice_profile_pack_from_url,
            commands::get_clear_local_data_confirmation_word,
            commands::get_local_storage_stats,
            commands::clear_local_app_data,
            commands::app_restart,
            commands::app_exit,
            commands::prepare_audio_device_enumeration,
            commands::list_native_audio_output_devices,
            commands::read_image_file_base64,
            commands::list_source_avatars,
            commands::get_source_avatar,
            commands::list_origin_avatars,
            commands::get_origin_avatar,
            commands::save_origin_avatar,
            commands::get_voice_avatar,
            commands::save_source_avatar,
            commands::save_voice_avatar,
            commands::delete_source_avatar,
            commands::delete_voice_avatar,
            commands::pick_avatar_image,
            commands::open_avatars_folder,
            commands::preview_avatar_split,
            commands::set_voice_avatar_mouth,
            commands::render_avatar_mp4,
            commands::get_plugins,
            commands::install_plugin,
            commands::uninstall_plugin,
            commands::set_plugin_enabled,
            commands::get_soundboard,
            commands::set_soundboard_enabled,
            commands::set_soundboard_slot,
            commands::update_soundboard_slot,
            commands::clear_soundboard_slot,
            commands::play_soundboard_slot,
            // === local per-provider usage counter (2026-06-07) ===
            commands::get_provider_usage,
            commands::get_all_usage,
            roleplay::commands::roleplay_list_projects,
            roleplay::commands::roleplay_create_project,
            roleplay::commands::roleplay_load_project,
            roleplay::commands::roleplay_save_project,
            roleplay::commands::roleplay_delete_project,
            roleplay::commands::roleplay_rebuild_timeline,
            roleplay::commands::roleplay_update_timeline,
            roleplay::commands::roleplay_start_queue,
            roleplay::commands::roleplay_pause_queue,
            roleplay::commands::roleplay_resume_queue,
            roleplay::commands::roleplay_cancel_queue,
            roleplay::commands::roleplay_get_queue_progress,
            roleplay::commands::roleplay_regenerate_segment,
            roleplay::commands::roleplay_delete_clip,
            roleplay::commands::roleplay_import_audio,
            roleplay::commands::roleplay_write_mix_wav,
            roleplay::commands::roleplay_export_mix,
            roleplay::commands::roleplay_export_mp4,
            chat::commands::chat_create_session,
            chat::commands::chat_list_sessions,
            chat::commands::chat_get_session,
            chat::commands::chat_update_session,
            chat::commands::chat_delete_session,
            chat::commands::chat_list_messages,
            chat::commands::chat_add_message,
            chat::commands::chat_replay_message,
            chat::commands::chat_list_recent_sources,
        ])
        .on_menu_event(|app, event| menu::handle_event(app, event))
        .setup(move |app| {
            menu::attach(app)?;
            let handle = app.handle().clone();
            let _ = app_state.app_handle.set(handle.clone());
            let max_concurrent = app_state
                .settings
                .read()
                .map(|s| s.max_concurrent_jobs)
                .unwrap_or(3);
            let queue =
                job_queue::JobQueue::start(app_state.clone(), handle.clone(), max_concurrent);
            let _ = app_state.job_queue.set(queue);
            let roleplay_q = roleplay::queue::RoleplayQueue::start(handle.clone());
            let _ = app_state.roleplay_queue.set(roleplay_q);
            let http_state = app_state.clone();
            let http_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = http_api::serve(http_state, http_handle).await {
                    eprintln!("HTTP API server error: {e:#}");
                }
            });
            if let Some(import_url) = voice_pack::startup_import_url_from_args() {
                let import_state = app_state.clone();
                let import_handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                    match voice_pack::import_and_persist_profile_from_url(
                        &import_state,
                        &import_url,
                    )
                    .await
                    {
                        Ok(profile) => {
                            let _ = import_handle.emit("voice-pack:imported", &profile);
                        }
                        Err(e) => eprintln!("startup voice pack import failed: {e:#}"),
                    }
                });
            }
            // === chat-window: cleanup unsaved sessions older than 7 days on startup ===
            // (Hourly cron is overkill for first version; cleanup-at-start covers
            // the "user closed app and came back" case which is the main scenario.)
            {
                let conn = app_state.db.conn();
                let max_age_ms = 7 * 24 * 3600 * 1000_i64;
                match chat::db::cleanup_unsaved_older_than(&conn, max_age_ms) {
                    Ok(n) if n > 0 => {
                        log::info!("chat cleanup on startup: deleted {n} unsaved sessions")
                    }
                    Ok(_) => {}
                    Err(e) => log::warn!("chat cleanup on startup error: {e:#}"),
                }
            }
            selection_capture::ensure_foreground_tracker(handle.clone());
            if let Err(e) = global_shortcuts::reload_all(&handle, &app_state) {
                eprintln!("global shortcuts registration: {e:#}");
            }
            let voicebox_boot = app_state.clone();
            tauri::async_runtime::spawn(async move {
                let mode = voicebox_boot
                    .settings
                    .read()
                    .ok()
                    .map(|s| {
                        crate::voicebox_server::VoiceboxServerMode::parse(&s.voicebox_server_mode)
                    })
                    .unwrap_or(crate::voicebox_server::VoiceboxServerMode::External);
                if mode == crate::voicebox_server::VoiceboxServerMode::Bundled {
                    let data_dir = voicebox_boot
                        .paths
                        .read()
                        .ok()
                        .map(|p| p.voicebox_data.clone())
                        .unwrap_or_default();
                    let app = voicebox_boot.app_handle.get();
                    let _ = crate::voicebox_server::ensure_running(
                        &voicebox_boot.voicebox,
                        &voicebox_boot.voicebox_server_child,
                        app,
                        &data_dir,
                        mode,
                        crate::voicebox_server::default_port(),
                        &voicebox_boot.voicebox_server_log,
                    )
                    .await;
                }
            });
            webview_media_permissions::grant_microphone_for_playback_webviews(&handle);
            if let Some(main) = handle.get_webview_window("main") {
                let _ = main.show();
                let _ = main.set_focus();
                let script = r#"
                  (() => {
                    if (window.__ttsHubAudioUnlockStarted) return;
                    window.__ttsHubAudioUnlockStarted = true;
                    (async () => {
                      try {
                        const s = await navigator.mediaDevices.getUserMedia({ audio: true });
                        s.getTracks().forEach((t) => t.stop());
                        window.dispatchEvent(new Event("tts-hub-audio-unlock"));
                      } catch (e) {
                        console.warn("[tts-hub] audio unlock:", e);
                      }
                    })();
                  })();
                "#;
                let _ = main.eval(script);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(move |_app, event| {
            if matches!(event, RunEvent::Exit) {
                crate::voicebox_server::stop_child(
                    &app_state_for_exit.voicebox_server_child,
                    Some(&app_state_for_exit.voicebox_server_log),
                    None,
                );
                let _ = app_state_for_exit.purge_ephemeral_generations();
            }
        });
}
