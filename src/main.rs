mod app;
mod banks;
mod icons;
mod model;
mod storage;
mod textures;
mod ui_widgets;
mod visual_diff;

use app::{handle_key, poll_app, view, AppState};
use rune::{App, AppSpec, Titlebar};

fn main() {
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
        min_size: Some((960.0, 660.0)),
        poll: Some(poll_app),
        ..AppSpec::new(
            "Raven's Progressive Matrices Trainer",
            (1260.0, 840.0),
            AppState::init,
            view,
        )
    };

    App::new(spec)
        .titlebar(Titlebar::new(48.0))
        .on_key_capture(handle_key)
        .run();
}
