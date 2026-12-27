fn main() -> std::process::ExitCode {
    emg_checks::runner::cli(
        std::env::args_os()
            .skip(1)
            .filter(|s| s != "--cli")
            .map(Into::into),
    )
}
