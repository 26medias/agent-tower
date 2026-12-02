//! The Tauri shell of Agent Tower. It holds no logic: `tower_core::app::Tower` does the work.
//! This crate turns Tauri commands into Tower calls (`commands`), Tower changes into Tauri
//! events (`TauriObserver`), and the types into the JSON of `docs/ipc-m1.md` (`views`).

mod commands;
mod instance;
mod mods;
#[doc(hidden)]
pub mod notifications;
mod signals;
mod views;
mod watchdog;
mod webview_env;

use commands::{Shared, WriteQueues};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime};
use tauri_plugin_notification::NotificationExt;
use tower_core::app::{
    EmployeeStarted, MessageDelivered, Observer, OperatorAsked, QuestionAsked, SessionView, Tower,
    TowerConfig,
};

/// Sends the changes of the Tower to all windows as Tauri events.
struct TauriObserver<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> Observer for TauriObserver<R> {
    fn session_changed(&self, path: &Path, session: &SessionView) {
        let payload = views::SessionChanged {
            path: path.to_string_lossy().into_owned(),
            session: session.into(),
        };
        let _ = self.app.emit("session-changed", payload);
    }

    fn employee_started(&self, path: &Path, event: &EmployeeStarted) {
        let _ = self
            .app
            .emit("employee-started", views::EmployeeStarted::new(path, event));
    }

    fn floor_changed(&self, path: &Path) {
        let payload = views::FloorChanged {
            path: path.to_string_lossy().into_owned(),
        };
        let _ = self.app.emit("floor-changed", payload);
    }

    fn tasks_changed(&self, path: &Path) {
        let payload = views::TasksChanged {
            path: path.to_string_lossy().into_owned(),
        };
        let _ = self.app.emit("tasks-changed", payload);
    }

    fn questions_changed(&self, path: &Path) {
        let payload = views::QuestionsChanged {
            path: path.to_string_lossy().into_owned(),
        };
        let _ = self.app.emit("questions-changed", payload);
    }

    fn notice(&self, path: &Path, kind: &str, text: &str) {
        let payload = views::Notice {
            path: path.to_string_lossy().into_owned(),
            kind: kind.to_owned(),
            text: text.to_owned(),
            slug: None,
        };
        let _ = self.app.emit("notice", payload);
    }

    fn notice_for(&self, path: &Path, kind: &str, text: &str, slug: &str) {
        let payload = views::Notice {
            path: path.to_string_lossy().into_owned(),
            kind: kind.to_owned(),
            text: text.to_owned(),
            slug: Some(slug.to_owned()),
        };
        let _ = self.app.emit("notice", payload);
    }

    fn operator_asked(&self, path: &Path, event: &OperatorAsked) {
        let payload = views::OperatorRequestEvent {
            path: path.to_string_lossy().into_owned(),
            request: views::OperatorRequest::from(&event.request),
        };
        let _ = self.app.emit("operator-request", payload);
        notifications::on_request(&self.app, event);
    }

    fn question_asked(&self, _path: &Path, event: &QuestionAsked) {
        notifications::on_question(&self.app, event);
    }

    fn message_delivered(&self, path: &Path, event: &MessageDelivered) {
        let _ = self.app.emit(
            "message-delivered",
            views::MessageDelivered::new(path, event),
        );
    }

    fn mods_changed(&self, items: &[tower_core::layouts::ModsChangedItem]) {
        let _ = self.app.emit("mods-changed", mods::ModsChanged::new(items));
    }
}

/// Register the commands of `docs/ipc-m1.md`, `docs/ipc-visuals-init.md`, `docs/ipc-settings.md`, `docs/ipc-m2.md`, `docs/ipc-m3.md` and `docs/ipc-mods.md` (the M1 part) on a builder. Public for the tests of the shell.
#[doc(hidden)]
pub fn register_commands<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::floor_list,
        commands::floor_open,
        commands::floor_create,
        commands::floor_forget,
        commands::employee_save,
        commands::employee_remove,
        commands::proposal_accept,
        commands::proposal_refuse,
        commands::session_start,
        commands::session_resume,
        commands::session_stop,
        commands::session_attach,
        commands::pty_write,
        commands::pty_resize,
        commands::clear_draft,
        commands::debug_paste,
        commands::programs_get,
        commands::programs_set,
        commands::program_test,
        commands::floor_logo,
        commands::logo_generate,
        commands::setup_start,
        commands::floor_manager_cli_get,
        commands::floor_manager_cli_set,
        commands::floor_manager_start,
        commands::settings_get,
        commands::settings_set,
        commands::codex_sandbox_probe,
        commands::models_get,
        commands::models_set_custom,
        commands::floor_defaults_set,
        commands::task_list,
        commands::task_get,
        commands::task_create,
        commands::task_assign,
        commands::task_update,
        commands::task_report,
        commands::task_merge,
        commands::task_diff,
        commands::task_discard,
        commands::floor_permissions_get,
        commands::floor_permissions_set,
        commands::floor_permissions_proposed,
        commands::team_resume,
        commands::operator_request_clear,
        commands::questions_list,
        commands::question_answer,
        commands::question_close,
        commands::question_talk,
        mods::ui_state_get,
        mods::ui_state_set,
        mods::layouts_list,
        mods::layout_get,
        mods::layout_save,
        mods::layout_reset,
        mods::layout_save_as,
        mods::layout_delete,
        mods::item_open,
        mods::user_folder_rescan,
        watchdog::ui_heartbeat,
        watchdog::app_version,
    ])
}

/// Put the Tower in the managed state, and send its changes as events.
#[doc(hidden)]
pub fn install_tower<R: Runtime>(app: &impl Manager<R>, tower: Arc<Tower>) {
    tower.set_observer(Arc::new(TauriObserver {
        app: app.app_handle().clone(),
    }));
    app.manage(tower);
    app.manage(WriteQueues::default());
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // First, before any thread starts: see `webview_env.rs`.
    webview_env::apply();
    // The plugins: the system folder dialog ("Browse...") and the desktop notification for a
    // question. Their permissions are in `capabilities/default.json`.
    let builder = register_commands(
        tauri::Builder::default()
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_notification::init()),
    )
    .setup(|app| {
        let config_dir = app.path().app_config_dir()?;
        // One copy of the app for each config folder (see `instance.rs`).
        match instance::take(&config_dir)? {
            Some(lock) => {
                app.manage(lock);
            }
            None => {
                let text = "Agent Tower runs already. Use the window that is open.";
                eprintln!("agent-tower: {text}");
                let _ = app
                    .notification()
                    .builder()
                    .title("Agent Tower")
                    .body(text)
                    .show();
                std::process::exit(0);
            }
        }
        let tower = Arc::new(Tower::new(TowerConfig::new(config_dir))?);
        // The user folder of the layouts (spec 11.7). A failure leaves the built-in layouts.
        if let Err(error) = tower.user_folder_start() {
            eprintln!("agent-tower: {error}");
        }
        install_tower(app, tower);
        signals::install(app.handle().clone())?;
        watchdog::install(app.handle());
        Ok(())
    });
    // A failure to build the app (no display, a bad config) is a failure of the process.
    let app = match builder.build(tauri::generate_context!()) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("agent-tower: cannot start: {error}");
            std::process::exit(1);
        }
    };
    app.run(|handle, event| {
        // The last window closed, `AppHandle::exit`, or a signal: stop the sessions and remove
        // the socket before the process ends.
        if let RunEvent::Exit = event
            && let Some(tower) = handle.try_state::<Shared>()
        {
            tower.shutdown();
        }
    });
}
