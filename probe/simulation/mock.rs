use super::{Context, Failure, Provider};
// The mock indexes only the transcript and wire response. No fallback inference.
pub struct Mock;
impl Provider for Mock {
    async fn extract(&self, transcript: &str, _: &Context) -> Result<String, Failure> {
        let raw = include_str!("mock.txt").lines().find_map(|row| {
            let (text, rest) = row.split_once('|')?;
            (text == transcript).then_some(rest)
        });
        match raw {
            Some("TIMEOUT") => std::future::pending().await,
            Some("UNAVAILABLE") | None => Err(Failure::Unavailable),
            Some(reply) => Ok(reply.to_owned()),
        }
    }
}
