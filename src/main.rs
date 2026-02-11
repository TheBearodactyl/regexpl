mod app;
mod colors;
mod explain;
mod qref;
mod snippets;
mod ui;

fn run() -> miette::Result<()> {
    let mut app = crate::app::App::new(String::new());

    ratatui::run(|terminal| {
        app.run(terminal).expect("Failed to run app");
    });

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{:?}", e);
    }
}
