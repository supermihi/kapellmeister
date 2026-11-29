fn main() -> anyhow::Result<()> {
    kapellmeister::cli::run(std::env::args_os())
}
