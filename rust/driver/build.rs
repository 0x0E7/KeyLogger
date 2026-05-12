// Build script for the kernel driver.
//
// `configure_wdk_binary_build()` is the wdk-build 0.3 entry point: it calls
// `Config::from_env_auto()` to discover the WDK installation (via env vars
// and Cargo metadata under [package.metadata.wdk]), then `configure_binary_build()`
// to emit the link args for kernel mode (ntoskrnl.lib, hal.lib, wmilib.lib)
// and generate `target/rust-driver-makefile.toml` for the stampinf/sign tasks.
fn main() -> Result<(), wdk_build::ConfigError> {
    wdk_build::configure_wdk_binary_build()
}
