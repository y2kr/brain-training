mod app;
mod banks;
mod builtin_banks;
mod builtin_data;
mod domain_widgets;
mod icons;
mod model;
mod storage;
mod textures;
mod ui_widgets;
mod visual_diff;

use app::{handle_key, poll_app, view, AppState};
use rune::{App, AppSpec, Titlebar};

fn main() {
    banks::ensure_data_dir_migrated();

    std::panic::set_hook(Box::new(|info| {
        let log_path = banks::app_data_dir().join("last_crash.log");
        let _ = std::fs::create_dir_all(banks::app_data_dir());
        let msg = format!(
            "[{}] PANIC: {}\nBacktrace:\n{}\n",
            chrono::Utc::now().to_rfc3339(),
            info,
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::write(&log_path, &msg);
        eprintln!("{}", msg);
    }));

    rune::set_app_id("brain-training");

    let spec = AppSpec {
        min_size: Some((980.0, 680.0)),
        poll: Some(poll_app),
        ..AppSpec::new("Brain Training", (1280.0, 860.0), AppState::init, view)
    };

    App::new(spec)
        .titlebar(Titlebar::new(48.0))
        .on_key_capture(handle_key)
        .run();
}
