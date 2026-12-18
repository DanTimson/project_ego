use std::io::{self, Read};
fn main() {
    let mut s = String::new();
    if io::stdin()
        .take(ego_core::LIMIT as u64 + 1)
        .read_to_string(&mut s)
        .is_ok()
        && let Ok(reply) = ego_core::run(&s)
    {
        println!("{reply}");
        return;
    }
    println!("{}", ego_core::ERROR);
    std::process::exit(1);
}
