#[cfg(test)]
mod tests;
fn main() {}
#[cfg(test)]
fn fetch<T: sourcier::Transport<Error = sourcier::NetError>>(
    _: &[&str],
    _: &mut T,
) -> Result<String, u8> {
    Err(0)
}
