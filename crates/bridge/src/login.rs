//! The passwords the player typed on the Amethyst servers' login, by username, and what was
//! answered already on this connection. Windows keeps the file encrypted for the player's own
//! Windows account; elsewhere passwords last until the game closes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Login,
    Register,
}

/// What to do about a server that asks for the password.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// It was answered on this connection already.
    Nothing,
    Send(String),
    /// Nothing is saved: tell the player this, once.
    Tell(&'static str),
}

/// A login asked again this soon after an answer was on its way already.
const GRACE: Duration = Duration::from_secs(3);
const BUTTON_WORDS: [&str; 7] = [
    "login", "log in", "register", "sign", "submit", "confirm", "continue",
];
const CANCEL_WORDS: [&str; 7] = [
    "cancel",
    "disconnect",
    "leave",
    "quit",
    "exit",
    "back",
    "close",
];

#[derive(Default)]
struct Logins {
    user: String,
    /// None until the file was read.
    passwords: Option<BTreeMap<String, String>>,
    login_sent: Option<Instant>,
    register_sent: bool,
}

static LOGINS: Mutex<Logins> = Mutex::new(Logins {
    user: String::new(),
    passwords: None,
    login_sent: None,
    register_sent: false,
});

fn logins() -> MutexGuard<'static, Logins> {
    LOGINS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A new connection as `user`.
pub fn connecting(user: &str) {
    let mut l = logins();
    user.clone_into(&mut l.user);
    l.login_sent = None;
    l.register_sent = false;
}

/// The server asks to log in or register: with a dialog (`dialog`), or in chat, where a reminder
/// can follow a right answer and so says nothing about the password.
pub fn asked(kind: Kind, dialog: bool) -> Answer {
    let mut l = logins();
    l.load();
    let (answer, changed) = l.answer(kind, dialog, Instant::now());
    if changed {
        l.save();
    }
    answer
}

/// The player typed `password` themselves: kept for next time.
pub fn typed(password: &str) {
    let password = password.trim();
    if password.is_empty() || password.contains(char::is_whitespace) {
        return;
    }
    let mut l = logins();
    l.load();
    let user = l.user.clone();
    if user.is_empty() {
        return;
    }
    let old = l
        .passwords
        .get_or_insert_default()
        .insert(user, password.to_owned());
    if old.as_deref() != Some(password) {
        l.save();
    }
}

/// The password in a command the player sent (`login <password>`, without the slash).
pub fn command_password(command: &str) -> Option<&str> {
    let mut words = command.split_whitespace();
    let name = words.next()?.to_ascii_lowercase();
    matches!(name.as_str(), "login" | "l" | "register" | "reg")
        .then(|| words.next())
        .flatten()
}

/// What a dialog titled `title` asks for.
pub fn dialog_kind(title: &str) -> Option<Kind> {
    let title = title.to_lowercase();
    if title.contains("register") {
        Some(Kind::Register)
    } else if title.contains("login") {
        Some(Kind::Login)
    } else {
        None
    }
}

/// What a chat line asks for.
pub fn chat_kind(line: &str) -> Option<Kind> {
    let line = line.to_lowercase();
    if line.contains("/register") {
        Some(Kind::Register)
    } else if line.contains("/login") {
        Some(Kind::Login)
    } else {
        None
    }
}

/// Whether a button leaves the dialog instead of answering it.
pub fn cancels(label: &str) -> bool {
    let label = label.to_lowercase();
    CANCEL_WORDS.iter().any(|w| label.contains(w))
}

/// The button that sends the dialog: the one labelled so, else the only one that doesn't cancel.
pub fn confirm_button(labels: &[String]) -> Option<usize> {
    let usable: Vec<usize> = (0..labels.len())
        .filter(|&i| !labels[i].trim().is_empty() && !cancels(&labels[i]))
        .collect();
    usable
        .iter()
        .copied()
        .find(|&i| {
            let label = labels[i].to_lowercase();
            BUTTON_WORDS.iter().any(|w| label.contains(w))
        })
        .or_else(|| (usable.len() == 1).then(|| usable[0]))
}

impl Logins {
    /// The answer, and whether the saved passwords changed.
    fn answer(&mut self, kind: Kind, dialog: bool, now: Instant) -> (Answer, bool) {
        let passwords = self.passwords.get_or_insert_default();
        let saved = passwords.get(&self.user).cloned();
        match kind {
            Kind::Register => {
                if std::mem::replace(&mut self.register_sent, true) {
                    return (Answer::Nothing, false);
                }
                let answer = saved.map_or(
                    Answer::Tell(
                        "Register once and your password will be remembered for automatic login.",
                    ),
                    Answer::Send,
                );
                (answer, false)
            }
            Kind::Login => {
                if let Some(sent) = self.login_sent {
                    // Asked again after an answer: the saved password is wrong.
                    if dialog
                        && now.duration_since(sent) > GRACE
                        && passwords.remove(&self.user).is_some()
                    {
                        return (
                            Answer::Tell(
                                "The saved password didn't work. Enter it again and it will be remembered.",
                            ),
                            true,
                        );
                    }
                    return (Answer::Nothing, false);
                }
                self.login_sent = Some(now);
                let answer = saved.map_or(
                    Answer::Tell(
                        "Enter your password once and it will be remembered for automatic login.",
                    ),
                    Answer::Send,
                );
                (answer, false)
            }
        }
    }

    fn load(&mut self) {
        if self.passwords.is_some() {
            return;
        }
        let read = || {
            let sealed = std::fs::read(file()?).ok()?;
            serde_json::from_slice(&unseal(&sealed)?).ok()
        };
        self.passwords = Some(read().unwrap_or_default());
    }

    fn save(&self) {
        let (Some(path), Some(passwords)) = (file(), &self.passwords) else {
            return;
        };
        let write = || -> Option<std::io::Result<()>> {
            let sealed = seal(&serde_json::to_vec(passwords).ok()?)?;
            Some(
                std::fs::create_dir_all(path.parent()?)
                    .and_then(|()| std::fs::write(&path, sealed)),
            )
        };
        match write() {
            Some(Ok(())) => {}
            Some(Err(e)) => log::warn!("Amethyst Client: could not save the logins: {e}"),
            None => log::warn!(
                "Amethyst Client: logins can't be kept safely here, so they last until the game closes"
            ),
        }
    }
}

/// Beside the game's other config files; the game runs in its game folder.
fn file() -> Option<PathBuf> {
    Some(
        std::env::current_dir()
            .ok()?
            .join("config")
            .join("amethyst_client")
            .join("logins.dat"),
    )
}

#[cfg(windows)]
fn crypt(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use std::ptr::null;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).ok()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: `input` describes `data`, which both calls only read; Windows allocates `output`.
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 || output.pbData.is_null() {
        return None;
    }
    // SAFETY: on success `output` is `cbData` bytes from LocalAlloc, freed once here.
    unsafe {
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(bytes)
    }
}

#[cfg(not(windows))]
fn crypt(_: &[u8], _: bool) -> Option<Vec<u8>> {
    None
}

fn seal(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, true)
}

fn unseal(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(password: Option<&str>) -> Logins {
        Logins {
            user: "Alex".into(),
            passwords: Some(
                password
                    .map(|p| ("Alex".to_owned(), p.to_owned()))
                    .into_iter()
                    .collect(),
            ),
            ..Logins::default()
        }
    }

    #[test]
    fn a_saved_password_is_sent_once_and_forgotten_when_wrong() {
        let mut l = with(Some("secret"));
        let now = Instant::now();
        assert_eq!(
            l.answer(Kind::Login, true, now),
            (Answer::Send("secret".into()), false)
        );
        // The dialog that was on its way already.
        assert_eq!(
            l.answer(Kind::Login, true, now + Duration::from_secs(1)),
            (Answer::Nothing, false)
        );
        // A chat reminder says nothing about the password.
        assert_eq!(
            l.answer(Kind::Login, false, now + Duration::from_secs(9)),
            (Answer::Nothing, false)
        );
        let (answer, changed) = l.answer(Kind::Login, true, now + Duration::from_secs(10));
        assert!(matches!(answer, Answer::Tell(_)) && changed);
        assert_eq!(
            l.answer(Kind::Login, true, now + Duration::from_secs(20)),
            (Answer::Nothing, false)
        );
    }

    #[test]
    fn without_a_password_the_player_is_told_once() {
        let mut l = with(None);
        let now = Instant::now();
        assert!(matches!(
            l.answer(Kind::Register, true, now).0,
            Answer::Tell(_)
        ));
        assert_eq!(l.answer(Kind::Register, true, now).0, Answer::Nothing);
    }

    #[test]
    fn finds_what_is_asked_and_the_button_that_answers() {
        assert_eq!(dialog_kind("Please LOGIN"), Some(Kind::Login));
        assert_eq!(dialog_kind("Server rules"), None);
        assert_eq!(
            chat_kind("Use /register <password> <password>"),
            Some(Kind::Register)
        );
        let labels = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(confirm_button(&labels(&["Disconnect", "Login"])), Some(1));
        assert_eq!(confirm_button(&labels(&["OK", "Cancel"])), Some(0));
        assert_eq!(confirm_button(&labels(&["One", "Two"])), None);
        assert_eq!(command_password("login hunter2"), Some("hunter2"));
        assert_eq!(command_password("reg a b"), Some("a"));
        assert_eq!(command_password("msg Alex login"), None);
    }

    #[cfg(windows)]
    #[test]
    fn logins_are_sealed_on_disk() {
        let sealed = seal(b"hunter2").unwrap();
        assert!(!sealed.windows(7).any(|w| w == b"hunter2"));
        assert_eq!(unseal(&sealed).unwrap(), b"hunter2");
    }
}
