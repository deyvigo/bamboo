mod app;
mod blink;
mod commands;
mod pointer;
mod settings;
mod watcher;

use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> anyhow::Result<()> {
    // `utrr +show-config` and the other actions print and exit: no window, no shell.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg.starts_with('+')) {
        let sources = commands::Sources {
            load: &utrr_config::read_config,
            read: &|path| std::fs::read_to_string(path),
        };
        let code = commands::run(
            &args,
            &sources,
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        );
        std::process::exit(code);
    }

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .init();

    let (config, warnings) = utrr_config::load();
    for warning in &warnings {
        tracing::warn!("configuration: {warning}");
    }
    let settings = settings::Settings::from_config(&config);

    let event_loop = EventLoop::<app::UserEvent>::with_user_event().build()?;
    // Redraw only on demand: no continuous render loop.
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = app::App::new(event_loop.create_proxy(), settings, warnings);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
