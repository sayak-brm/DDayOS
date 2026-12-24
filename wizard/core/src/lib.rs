//! Everything the DDayOS wizard does, without the window. See WIZARD-PLAN.md.
pub mod check;
pub mod disks;
pub mod exfat;
pub mod fetch;
pub mod folder;
pub mod gpt;
pub mod helper;
pub mod make;
pub mod pmtiles;
pub mod release;
pub mod seen;
pub mod target;
pub mod update;

/// Errors are plain sentences for the person at the screen.
pub type Res<T> = Result<T, String>;
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub fn random<const N: usize>() -> [u8; N] { let mut b = [0u8; N]; getrandom::fill(&mut b).expect("random numbers"); b }
pub fn text<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ { move |e| format!("{what}: {e}") }
/// Where the newest release is.
pub const BASE: &str = "https://github.com/sayak-brm/DDayOS/releases/latest/download";
