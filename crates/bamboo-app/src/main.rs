mod activity;
mod app;
mod appearance;
mod bar_scroll;
mod blink;
mod clipboard;
mod closing;
mod commands;
mod composing;
mod cursor_layer;
mod dialog;
mod directory;
mod latency;
mod links;
mod logging;
mod menu;
mod notices;
mod pacing;
mod paste;
mod peek;
mod placement;
mod pointer;
mod renaming;
mod reopen;
mod searching;
mod session;
mod session_state;
mod settings;
mod shared;
mod state;
mod sync;
mod tab;
mod watcher;

use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> anyhow::Result<()> {
    // `bamboo +show-config` and the other actions print and exit: no window, no shell.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg.starts_with('+')) {
        let sources = commands::Sources {
            env: &|name| std::env::var(name).ok(),
            load: &bamboo_config::read_config,
            read: &|path| std::fs::read_to_string(path),
            families: &bamboo_font::list_families,
        };
        let code = commands::run(
            &args,
            &sources,
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        );
        std::process::exit(code);
    }

    logging::init();

    let loaded = bamboo_config::read_config();
    for warning in &loaded.warnings {
        tracing::warn!("configuration: {warning}");
    }
    let settings = settings::Settings::from_config(&loaded.config.unwrap_or_default());
    logging::set_level(&settings.log_level);

    let event_loop = EventLoop::<app::UserEvent>::with_user_event().build()?;
    // Redraw only on demand: no continuous render loop.
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = app::App::new(
        event_loop.create_proxy(),
        settings,
        loaded.warnings,
        loaded.files,
    );
    event_loop.run_app(&mut app)?;
    app.into_result()
}
