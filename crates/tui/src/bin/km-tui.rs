fn main() -> anyhow::Result<()> {
    kapellmeister_tui::run(std::env::args_os())
}
