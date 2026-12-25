//! What Amethyst Client (a built-in mod) and the engine share. The mod sets the switches each
//! tick; the engine reads them where the mod API has no say: a server's dialogs while joining, and
//! what happens to its resource packs on leaving. Every switch is off until the mod turns it on,
//! so the game behaves as Horizon's without it.

pub mod login;
pub mod memory;

use std::sync::atomic::{AtomicBool, Ordering};

static KEEP_PACKS: AtomicBool = AtomicBool::new(false);
static AUTO_LOGIN: AtomicBool = AtomicBool::new(false);

/// Whether a server's packs stay loaded after leaving it, so joining it again reloads nothing.
pub fn keep_packs() -> bool {
    KEEP_PACKS.load(Ordering::Relaxed)
}

pub fn set_keep_packs(on: bool) {
    KEEP_PACKS.store(on, Ordering::Relaxed);
}

/// Whether the Amethyst servers' login is answered with the saved password.
pub fn auto_login() -> bool {
    AUTO_LOGIN.load(Ordering::Relaxed)
}

pub fn set_auto_login(on: bool) {
    AUTO_LOGIN.store(on, Ordering::Relaxed);
}

/// The Amethyst Community's servers: these hosts, and a domain's subdomains.
const HOSTS: [&str; 2] = ["amethystcommunity.net", "156.67.217.177"];

/// `Play.Example.com:25565` is `play.example.com`, `[::1]:25565` is `::1`.
fn host_of(address: &str) -> String {
    let address = address.trim();
    let host = if let Some(rest) = address.strip_prefix('[') {
        rest.split(']').next().unwrap_or(rest)
    } else if address.matches(':').count() == 1 {
        address.split(':').next().unwrap_or(address)
    } else {
        address
    };
    host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase()
}

/// Whether `address` is one of the Amethyst Community's servers.
pub fn is_amethyst_server(address: &str) -> bool {
    let host = host_of(address);
    HOSTS.iter().any(|known| {
        host == *known
            || host
                .strip_suffix(known)
                .is_some_and(|sub| sub.ends_with('.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_amethyst_hosts_match() {
        for ours in [
            "mc.amethystcommunity.net",
            "AmethystCommunity.net:25565",
            "play.amethystcommunity.net.",
            "156.67.217.177:25570",
        ] {
            assert!(is_amethyst_server(ours), "{ours}");
        }
        for other in [
            "",
            "evilamethystcommunity.net",
            "amethystcommunity.net.evil.com",
            "1156.67.217.177",
            "[::1]:25565",
        ] {
            assert!(!is_amethyst_server(other), "{other}");
        }
    }
}
