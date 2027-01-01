//! What the product is called, wherever that shows. `docs/ARCHITECTURE.md` lists the
//! few other places to change for a new name; a test in the app compares them.

macro_rules! id {
    () => {
        "caliper"
    };
}
macro_rules! env_prefix {
    () => {
        "CALIPER"
    };
}

/// As people see it.
pub const NAME: &str = "Caliper";
/// Lower case letters only: names the programs, the pipe, the data folder, the
/// database and the MCP server.
pub const ID: &str = id!();

pub const APP_EXE: &str = concat!(id!(), ".exe");
pub const CLI: &str = concat!(id!(), "-cli");
pub const CLI_EXE: &str = concat!(id!(), "-cli.exe");
/// In the user's profile.
pub const DATA_FOLDER: &str = concat!(".", id!());
pub const DATABASE: &str = concat!(id!(), ".db");

/// Overrides the data directory. Tests use it to run next to a real instance.
pub const DATA_DIR_ENV: &str = concat!(env_prefix!(), "_DATA_DIR");
/// For the test scripts: opens the window out of the way.
pub const TEST_WINDOW_ENV: &str = concat!(env_prefix!(), "_TEST_WINDOW");
/// With that one: a real phone may connect all the same.
pub const TEST_NETWORK_ENV: &str = concat!(env_prefix!(), "_TEST_NETWORK");
/// With the first one: where releases are, on this computer. Whose signature counts
/// is then in `release-key.bin` in the data directory.
pub const TEST_UPDATES_ENV: &str = concat!(env_prefix!(), "_TEST_UPDATES");
/// For the test scripts: seconds a closed window stays ready.
pub const WARM_SECS_ENV: &str = concat!(env_prefix!(), "_WARM_SECS");
