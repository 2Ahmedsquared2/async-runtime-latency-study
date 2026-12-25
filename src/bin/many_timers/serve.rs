//! Not written yet.
macro_rules! program {
    ($p:expr, $($rest:tt)*) => {{
        let _ = $p;
    }};
}
pub(crate) use program;

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}
