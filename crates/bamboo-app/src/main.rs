mod activity;
mod app;
mod appearance;
mod bar_scroll;
mod blink;
mod clipboard;
mod closing;
mod commands;
mod composing;
mod dialog;
mod directory;
mod latency;
mod links;
mod menu;
mod notices;
mod pacing;
mod paste;
mod peek;
mod placement;
mod pointer;
mod renaming;
mod searching;
mod session;
mod session_state;
mod settings;
mod shared;
mod state;
mod sync;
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

    init_logging();

    let loaded = bamboo_config::read_config();
    for warning in &loaded.warnings {
        tracing::warn!("configuration: {warning}");
    }
    let settings = settings::Settings::from_config(&loaded.config.unwrap_or_default());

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

/// Logs to stderr at the `info` level, plus what `RUST_LOG` adds in the form
/// `target=level,…` (for example `bamboo_term::unsupported=debug`). A `RUST_LOG` that does
/// not parse is reported and ignored.
fn init_logging() {
    use tracing_subscriber::filter::{LevelFilter, Targets};
    use tracing_subscriber::prelude::*;

    let mut filter = Targets::new().with_default(LevelFilter::INFO);
    let mut invalid = None;
    if let Ok(value) = std::env::var("RUST_LOG")
        && !value.is_empty()
    {
        match value.parse::<Targets>() {
            Ok(extra) => {
                if let Some(level) = extra.default_level() {
                    filter = filter.with_default(level);
                }
                filter = filter.with_targets(extra);
            }
            Err(error) => invalid = Some(error),
        }
    }
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(filter)
        .init();
    if let Some(error) = invalid {
        tracing::warn!(%error, "RUST_LOG: ignored");
    }
}
