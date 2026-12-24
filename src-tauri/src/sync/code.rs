//! The sync code and what is made from it. Only this file knows how items are encrypted.

use base64::{engine::general_purpose::STANDARD_NO_PAD as BASE64, Engine};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use ring::{hkdf, hmac};
use serde_json::Value;

/// Without letters that look like digits.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// 26 characters of 5 bits each: nobody guesses 130 bits.
const LENGTH: usize = 26;

fn random<const SIZE: usize>() -> [u8; SIZE] {
    let mut bytes = [0; SIZE];
    SystemRandom::new().fill(&mut bytes).expect("the system has random numbers");
    bytes
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A name nobody else has.
pub fn new_name() -> String {
    hex(&random::<16>())
}

pub fn new_code() -> String {
    random::<LENGTH>().iter().map(|byte| ALPHABET[(byte & 31) as usize] as char).collect()
}

/// Reads a code as people type it.
pub fn read(text: &str) -> Option<String> {
    let code: Option<String> = text
        .chars()
        .filter(|character| !character.is_whitespace() && !matches!(character, '-' | '–' | '—'))
        .map(|character| match character.to_ascii_uppercase() {
            'O' => Some('0'),
            'I' | 'L' => Some('1'),
            character => ALPHABET.contains(&u8::try_from(character).ok()?).then_some(character),
        })
        .collect();
    code.filter(|code| code.len() == LENGTH)
}

/// The code in groups, to read it aloud or type it.
pub fn show(code: &str) -> String {
    code.as_bytes().chunks(4).map(|part| String::from_utf8_lossy(part)).collect::<Vec<_>>().join("-")
}

struct Length(usize);

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

/// The server gets `room` and `password`. It cannot get back to the code or the key from them.
pub struct Keys {
    pub room: String,
    pub password: String,
    key: LessSafeKey,
    names: hmac::Key,
}

impl Keys {
    pub fn new(code: &str) -> Self {
        let secret = hkdf::Salt::new(hkdf::HKDF_SHA256, b"breaksmith sync 1").extract(code.as_bytes());
        let derive = |purpose: &str, length: usize| {
            let mut bytes = vec![0; length];
            secret
                .expand(&[purpose.as_bytes()], Length(length))
                .and_then(|key| key.fill(&mut bytes))
                .expect("the length is allowed");
            bytes
        };
        let key = UnboundKey::new(&CHACHA20_POLY1305, &derive("key", 32)).expect("the key has 32 bytes");
        Self {
            room: hex(&derive("room", 16)),
            password: hex(&derive("password", 32)),
            key: LessSafeKey::new(key),
            names: hmac::Key::new(hmac::HMAC_SHA256, &derive("names", 32)),
        }
    }

    /// What the server calls this item. It says nothing about the item.
    pub fn name(&self, item: &str) -> String {
        hex(&hmac::sign(&self.names, item.as_bytes()).as_ref()[..16])
    }

    /// `place` is where the text belongs. The server cannot pass it off as something else.
    pub fn seal(&self, place: &str, value: &Value) -> String {
        let nonce: [u8; NONCE_LEN] = random();
        let mut text = value.to_string().into_bytes();
        self.key
            .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(place.as_bytes()), &mut text)
            .expect("the text is not too long");
        BASE64.encode([&nonce[..], &text].concat())
    }

    pub fn open(&self, place: &str, sealed: &str) -> Option<Value> {
        let mut bytes = BASE64.decode(sealed).ok()?;
        let (nonce, text) = bytes.split_at_mut_checked(NONCE_LEN)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let text = self.key.open_in_place(nonce, Aad::from(place.as_bytes()), text).ok()?;
        serde_json::from_slice(text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_codes_the_way_people_type_them() {
        let code = new_code();
        assert_eq!(read(&show(&code)), Some(code.clone()));
        assert_eq!(read(&format!("  {} \n", code.to_lowercase())), Some(code.clone()));
        assert_eq!(read("oOiI-lL00-0000-0000-0000-0000-00"), Some("00111100000000000000000000".into()));
        for wrong in ["", &code[1..], &format!("{code}0"), "U0000000000000000000000000", "ğ0000000000000000000000000"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        assert_ne!(new_code(), code);
    }

    #[test]
    fn makes_the_same_keys_on_every_computer() {
        let keys = Keys::new("00000000000000000000000000");
        // Changing these would lock everybody out of what they have on the server.
        assert_eq!(keys.room.len(), 32);
        assert_eq!(keys.password.len(), 64);
        assert_eq!(keys.room, Keys::new("00000000000000000000000000").room);
        assert_ne!(keys.room, Keys::new("00000000000000000000000001").room);
        assert_ne!(keys.name("a"), keys.name("b"));
    }

    #[test]
    fn opens_only_what_was_sealed_for_the_same_place_with_the_same_code() {
        let keys = Keys::new("00000000000000000000000000");
        let value = json!({ "volume": 0.5, "text": "çay" });
        let sealed = keys.seal("a", &value);
        assert_eq!(keys.open("a", &sealed), Some(value.clone()));
        assert_ne!(keys.seal("a", &value), sealed);
        assert_eq!(keys.open("b", &sealed), None);
        assert_eq!(Keys::new("00000000000000000000000001").open("a", &sealed), None);
        assert_eq!(keys.open("a", &sealed[4..]), None);
        assert_eq!(keys.open("a", ""), None);
        assert_eq!(keys.open("a", "?"), None);
    }
}
