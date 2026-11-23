mod app;
mod blink;
mod pointer;

use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .init();

    let event_loop = EventLoop::<app::UserEvent>::with_user_event().build()?;
    // Redraw only on demand: no continuous render loop.
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = app::App::new(event_loop.create_proxy());
    event_loop.run_app(&mut app)?;
    app.into_result()
}
