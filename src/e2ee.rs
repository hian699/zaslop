//! Pure-Rust Zalo Signal v3 end-to-end encryption (E2EE) protocol engine.
//!
//! Verified against official Zalo PC 26.12.10 (`libsignal-protocol.static.js` and
//! `default-login-main-startup-shared-worker.*.js`). See
//! `docs/re-notes/46_e2ee_signal_protocol.md` for wire-level references.

use std::collections::BTreeMap;

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncrypt, BlockEncryptMut, KeyInit, KeyIvInit};
use aes::Aes256;
use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use anyhow::{anyhow, bail, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use curve25519_dalek::edwards::EdwardsPoint;
use curve25519_dalek::montgomery::MontgomeryPoint;
use curve25519_dalek::scalar::Scalar;
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256, Sha512};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::sync_v2_crypto::{calculate_agreement, curve25519_verify, strip_curve_type_prefix};

/// Zalo E2EE device ID for mobile clients.
pub const DEVICE_ID_MOBILE: u8 = 0;

/// Zalo E2EE device ID for web clients (`zpw_type = 30`, used by Zaslop).
pub const DEVICE_ID_WEB: u8 = 1;

/// Zalo E2EE device ID for official desktop PC clients.
pub const DEVICE_ID_PC: u8 = 2;

/// Zalo E2EE device ID for system-generated messages.
pub const DEVICE_ID_SYSTEM: u8 = 3;

/// Active E2EE device ID claimed by Zaslop (matches `zpw_type = 30`).
pub const ZASLOP_E2EE_DEVICE_ID: u8 = DEVICE_ID_WEB;

/// Signal wire type byte for `WhisperMessage`.
pub const SIGNAL_TYPE_WHISPER: u8 = 2;

/// Signal wire type byte for `PreKeyWhisperMessage`.
pub const SIGNAL_TYPE_PREKEY: u8 = 3;

/// Signal protocol version byte (`major = 3, minor = 3`).
pub const SIGNAL_VERSION_BYTE: u8 = 0x33;

/// Signal Curve25519 public key type prefix.
const SIGNAL_KEY_PREFIX: u8 = 0x05;

/// Number of MAC bytes appended to a `WhisperMessage`.
const WHISPER_MAC_LEN: usize = 8;

/// Maximum skipped message keys retained per receiving chain.
pub const MAX_MESSAGE_KEYS: usize = 2000;

/// Maximum archived sessions retained per remote address.
pub const MAX_ARCHIVED_SESSIONS: usize = 40;

/// Default batch size for one-time prekey generation.
pub const DEFAULT_PREKEY_BATCH: u32 = 20;

/// Block size for Zalo `version=2` AES-256-CTR media encryption.
pub const MEDIA_CTR_BLOCK_SIZE: usize = 4096;

/// Vietnamese fallback text for undecryptable E2EE text messages.
pub const E2EE_UNDECRYPTABLE_TEXT: &str =
    "[Tin nhắn mã hóa đầu cuối chưa thể giải mã trên thiết bị này]";

/// Vietnamese fallback text for undecryptable E2EE sticker messages.
pub const E2EE_UNDECRYPTABLE_STICKER: &str =
    "[Nhãn dán mã hóa đầu cuối chưa thể giải mã]";

/// HKDF info strings specific to Zalo's customized libsignal build.
const HKDF_INFO_TEXT: &[u8] = b"ZaloText";
const HKDF_INFO_RATCHET: &[u8] = b"ZaloRatchet";
const HKDF_INFO_MESSAGE_KEYS: &[u8] = b"ZaloMessageKeys";

/// Curve25519 keypair using Zalo/Signal `0x05`-prefixed 33-byte public key format.
#[derive(Clone)]
pub struct SignalKeyPair {
    pub public_key: [u8; 33],
    pub private_key: Zeroizing<[u8; 32]>,
}

impl std::fmt::Debug for SignalKeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignalKeyPair")
            .field("public_key_prefix", &self.public_key[0])
            .field("private_key", &"[REDACTED]")
            .finish()
    }
}

impl SignalKeyPair {
    /// Construct a keypair from raw 32-byte private key material (clamped per X25519).
    #[must_use]
    pub fn from_private_bytes(mut raw: [u8; 32]) -> Self {
        clamp_scalar(&mut raw);
        let pub_u = MontgomeryPoint::mul_base_clamped(raw).to_bytes();
        let mut public_key = [0_u8; 33];
        public_key[0] = SIGNAL_KEY_PREFIX;
        public_key[1..33].copy_from_slice(&pub_u);
        Self {
            public_key,
            private_key: Zeroizing::new(raw),
        }
    }

    /// Generate a fresh random Curve25519 keypair.
    pub fn generate() -> Result<Self> {
        let mut raw = Zeroizing::new([0_u8; 32]);
        getrandom::fill(&mut *raw).map_err(|e| anyhow!("OS RNG failed: {e}"))?;
        Ok(Self::from_private_bytes(*raw))
    }

    /// Construct a keypair from validated public and private slices.
    pub fn from_slices(pub_key: &[u8], priv_key: &[u8]) -> Result<Self> {
        let pub_u = strip_curve_type_prefix(pub_key)?;
        let priv_arr: [u8; 32] = priv_key
            .try_into()
            .map_err(|_| anyhow!("invalid private key length: {}", priv_key.len()))?;
        let mut public_key = [0_u8; 33];
        public_key[0] = SIGNAL_KEY_PREFIX;
        public_key[1..33].copy_from_slice(&pub_u);
        Ok(Self {
            public_key,
            private_key: Zeroizing::new(priv_arr),
        })
    }
}

/// Serializable Curve25519 keypair stored inside `SessionRecord` JSON.
#[derive(Clone, Serialize, Deserialize)]
pub struct StoredKeyPair {
    pub pub_key_b64: String,
    pub priv_key_b64: String,
}

impl StoredKeyPair {
    /// Convert a live [`SignalKeyPair`] into a serializable representation.
    pub fn from_live(kp: &SignalKeyPair) -> Self {
        Self {
            pub_key_b64: B64.encode(kp.public_key),
            priv_key_b64: B64.encode(&*kp.private_key),
        }
    }

    /// Convert back into a live [`SignalKeyPair`].
    pub fn to_live(&self) -> Result<SignalKeyPair> {
        let pub_bytes = B64.decode(&self.pub_key_b64)?;
        let priv_bytes = Zeroizing::new(B64.decode(&self.priv_key_b64)?);
        SignalKeyPair::from_slices(&pub_bytes, &priv_bytes)
    }
}

/// Signed prekey bundle item.
#[derive(Clone)]
pub struct SignedPreKey {
    pub key_id: u32,
    pub key_pair: SignalKeyPair,
    pub signature: [u8; 64],
}

/// One-time prekey bundle item.
#[derive(Clone)]
pub struct OneTimePreKey {
    pub key_id: u32,
    pub key_pair: SignalKeyPair,
}

/// Remote peer prekey bundle fetched via WS `cmd 541`.
#[derive(Debug, Clone)]
pub struct PreKeyBundle {
    pub registration_id: u32,
    pub device_id: u8,
    pub pre_key_id: Option<u32>,
    pub pre_key_public: Option<Vec<u8>>,
    pub signed_pre_key_id: u32,
    pub signed_pre_key_public: Vec<u8>,
    pub signed_pre_key_signature: Vec<u8>,
    pub identity_key: Vec<u8>,
}

/// Encrypted Signal envelope ready for transmission.
#[derive(Debug, Clone)]
pub struct EncryptedSignalMsg {
    pub msg_type: u8,
    pub body: Vec<u8>,
    pub registration_id: u32,
}

impl EncryptedSignalMsg {
    /// Encode as Zalo wire base64 string (`base64([type_byte] || body)`).
    pub fn to_wire_base64(&self) -> String {
        concat_type_and_msg(self.msg_type, &self.body)
    }
}

/// Apply standard X25519 scalar clamping.
fn clamp_scalar(k: &mut [u8; 32]) {
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
}

/// Sign `message` using Curve25519 XEdDSA matching [`curve25519_verify`].
pub fn curve25519_sign(private_key: &[u8; 32], message: &[u8]) -> Result<[u8; 64]> {
    let mut k = Zeroizing::new(*private_key);
    clamp_scalar(&mut k);
    let a_scalar = Zeroizing::new(Scalar::from_bytes_mod_order(*k));
    let a_point = EdwardsPoint::mul_base(&a_scalar);
    let a_bytes = a_point.compress().to_bytes();
    let sign_bit = (a_bytes[31] >> 7) & 1;

    let mut random_pad = Zeroizing::new([0_u8; 64]);
    getrandom::fill(&mut *random_pad).map_err(|e| anyhow!("OS RNG failed: {e}"))?;

    let mut prefix = [0xff_u8; 32];
    prefix[0] = 0xfe;

    let mut r_hasher = Sha512::new();
    r_hasher.update(prefix);
    r_hasher.update(a_bytes);
    r_hasher.update(message);
    r_hasher.update(&*random_pad);
    let r_digest = Zeroizing::new(<[u8; 64]>::from(r_hasher.finalize()));
    let r_scalar = Zeroizing::new(Scalar::from_bytes_mod_order_wide(&r_digest));

    let r_bytes = EdwardsPoint::mul_base(&r_scalar).compress().to_bytes();

    let mut h_hasher = Sha512::new();
    h_hasher.update(r_bytes);
    h_hasher.update(a_bytes);
    h_hasher.update(message);
    let h_digest: [u8; 64] = h_hasher.finalize().into();
    let h_scalar = Scalar::from_bytes_mod_order_wide(&h_digest);

    let s_scalar = *r_scalar + h_scalar * *a_scalar;
    let s_bytes = s_scalar.to_bytes();

    let mut sig = [0_u8; 64];
    sig[0..32].copy_from_slice(&r_bytes);
    sig[32..64].copy_from_slice(&s_bytes);
    sig[63] = (sig[63] & 0x7f) | (sign_bit << 7);
    Ok(sig)
}

/// Deterministic identity key derivation matching Zalo PC (`SHA-256("<userId>:<deviceId>")`).
pub fn generate_identity_key_pair(user_id: &str, device_id: u8) -> SignalKeyPair {
    let mut hasher = Sha256::new();
    hasher.update(format!("{user_id}:{device_id}").as_bytes());
    let digest: [u8; 32] = hasher.finalize().into();
    let raw = Zeroizing::new(digest);
    SignalKeyPair::from_private_bytes(*raw)
}

/// Generate a non-zero 14-bit Signal registration ID (`1..=16383`).
pub fn generate_registration_id() -> Result<u32> {
    let mut buf = [0_u8; 2];
    for _ in 0..16 {
        getrandom::fill(&mut buf).map_err(|e| anyhow!("OS RNG failed: {e}"))?;
        let id = u32::from(u16::from_le_bytes(buf) & 0x3fff);
        if id != 0 {
            return Ok(id);
        }
    }
    Ok(1)
}

/// Generate a signed prekey signed by `identity_key`.
pub fn generate_signed_prekey(identity_key: &SignalKeyPair, key_id: u32) -> Result<SignedPreKey> {
    let kp = SignalKeyPair::generate()?;
    let signature = curve25519_sign(&identity_key.private_key, &kp.public_key)?;
    Ok(SignedPreKey {
        key_id,
        key_pair: kp,
        signature,
    })
}

/// Generate `count` consecutive one-time prekeys starting at `start_id`.
pub fn generate_prekeys(start_id: u32, count: u32) -> Result<Vec<OneTimePreKey>> {
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let key_id = start_id.wrapping_add(i);
        let key_pair = SignalKeyPair::generate()?;
        out.push(OneTimePreKey { key_id, key_pair });
    }
    Ok(out)
}

/// Pure RFC 2104 HMAC-SHA256 using `sha2::Sha256`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = Zeroizing::new([0_u8; 64]);
    if key.len() > 64 {
        let mut h = Sha256::new();
        h.update(key);
        key_block[..32].copy_from_slice(&h.finalize());
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Zeroizing::new([0x36_u8; 64]);
    let mut opad = Zeroizing::new([0x5c_u8; 64]);
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(&*ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(&*opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

/// Signal 3-block HKDF-SHA256 expansion matching `libsignal-protocol.static.js`.
pub fn signal_hkdf(
    ikm: &[u8],
    salt: &[u8; 32],
    info: &[u8],
) -> Result<(Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>)> {
    let hk = Hkdf::<Sha256>::new(Some(salt), ikm);
    let mut okm = Zeroizing::new([0_u8; 96]);
    hk.expand(info, &mut *okm)
        .map_err(|_| anyhow!("HKDF-SHA256 expand failed"))?;
    let mut k0 = Zeroizing::new([0_u8; 32]);
    let mut k1 = Zeroizing::new([0_u8; 32]);
    let mut k2 = Zeroizing::new([0_u8; 32]);
    k0.copy_from_slice(&okm[0..32]);
    k1.copy_from_slice(&okm[32..64]);
    k2.copy_from_slice(&okm[64..96]);
    Ok((k0, k1, k2))
}

/// Decode a Zalo wire base64 Signal message into `(type_byte, payload_bytes)`.
pub fn split_type_and_msg(b64: &str) -> Result<(u8, Vec<u8>)> {
    let clean: String = b64.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        bail!("empty signal message");
    }
    let raw = B64
        .decode(clean.as_bytes())
        .map_err(|e| anyhow!("invalid signal base64: {e}"))?;
    let (&msg_type, rest) = raw
        .split_first()
        .ok_or_else(|| anyhow!("signal message too short"))?;
    Ok((msg_type, rest.to_vec()))
}

/// Encode `(type_byte, payload_bytes)` into a Zalo wire base64 Signal message.
pub fn concat_type_and_msg(msg_type: u8, payload: &[u8]) -> String {
    let mut buf = Vec::with_capacity(1 + payload.len());
    buf.push(msg_type);
    buf.extend_from_slice(payload);
    B64.encode(&buf)
}

/// Detect whether `s` looks like an undecrypted Zalo Signal base64 ciphertext blob.
pub fn looks_like_signal_ciphertext(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.len() < 48 || trimmed.contains(' ') || trimmed.contains('\t') {
        return false;
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| *c != '\n' && *c != '\r')
        .collect();
    if clean.len() < 48
        || !clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    {
        return false;
    }
    let Ok(raw) = B64.decode(clean.as_bytes()) else {
        return false;
    };
    if raw.len() < 36 {
        return false;
    }
    let msg_type = raw[0];
    let version = raw[1];
    if !matches!(msg_type, SIGNAL_TYPE_WHISPER | SIGNAL_TYPE_PREKEY)
        || version != SIGNAL_VERSION_BYTE
    {
        return false;
    }
    let proto_slice = if msg_type == SIGNAL_TYPE_WHISPER {
        if raw.len() < 2 + WHISPER_MAC_LEN + 10 {
            return false;
        }
        &raw[2..raw.len() - WHISPER_MAC_LEN]
    } else {
        &raw[2..]
    };
    if msg_type == SIGNAL_TYPE_WHISPER {
        WhisperMessage::decode(proto_slice).is_ok()
    } else {
        PreKeyWhisperMessage::decode(proto_slice).is_ok()
    }
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(((value as u8) & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64> {
    let mut result = 0_u64;
    let mut shift = 0_u32;
    while *pos < buf.len() {
        let byte = buf[*pos];
        *pos += 1;
        if shift >= 64 {
            bail!("protobuf varint overflow");
        }
        result |= u64::from(byte & 0x7f) << shift;
        if (byte & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
    bail!("truncated protobuf varint")
}

fn write_bytes_field(out: &mut Vec<u8>, field_num: u64, data: &[u8]) {
    write_varint(out, (field_num << 3) | 2);
    write_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

fn write_uint32_field(out: &mut Vec<u8>, field_num: u64, value: u32) {
    write_varint(out, field_num << 3);
    write_varint(out, u64::from(value));
}

fn skip_field(buf: &[u8], pos: &mut usize, wire_type: u64) -> Result<()> {
    match wire_type {
        0 => {
            let _ = read_varint(buf, pos)?;
        }
        1 => {
            if *pos + 8 > buf.len() {
                bail!("truncated 64-bit field");
            }
            *pos += 8;
        }
        2 => {
            let len = usize::try_from(read_varint(buf, pos)?)
                .map_err(|_| anyhow!("field length overflow"))?;
            if *pos + len > buf.len() {
                bail!("truncated length-delimited field");
            }
            *pos += len;
        }
        5 => {
            if *pos + 4 > buf.len() {
                bail!("truncated 32-bit field");
            }
            *pos += 4;
        }
        other => bail!("unsupported protobuf wire type: {other}"),
    }
    Ok(())
}

/// Decoded `textsecure.WhisperMessage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhisperMessage {
    pub ephemeral_key: Vec<u8>,
    pub counter: u32,
    pub previous_counter: u32,
    pub ciphertext: Vec<u8>,
}

impl WhisperMessage {
    /// Encode to protobuf wire bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_bytes_field(&mut out, 1, &self.ephemeral_key);
        write_uint32_field(&mut out, 2, self.counter);
        write_uint32_field(&mut out, 3, self.previous_counter);
        write_bytes_field(&mut out, 4, &self.ciphertext);
        out
    }

    /// Decode from protobuf wire bytes.
    pub fn decode(buf: &[u8]) -> Result<Self> {
        let mut pos = 0;
        let mut ephemeral_key = Vec::new();
        let mut counter = 0_u32;
        let mut previous_counter = 0_u32;
        let mut ciphertext = Vec::new();
        while pos < buf.len() {
            let tag = read_varint(buf, &mut pos)?;
            let field = tag >> 3;
            let wire = tag & 7;
            match (field, wire) {
                (1, 2) => {
                    let len = usize::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid ephemeral_key length"))?;
                    if pos + len > buf.len() {
                        bail!("truncated ephemeral_key");
                    }
                    ephemeral_key = buf[pos..pos + len].to_vec();
                    pos += len;
                }
                (2, 0) => {
                    counter = u32::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid counter"))?;
                }
                (3, 0) => {
                    previous_counter = u32::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid previous_counter"))?;
                }
                (4, 2) => {
                    let len = usize::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid ciphertext length"))?;
                    if pos + len > buf.len() {
                        bail!("truncated ciphertext");
                    }
                    ciphertext = buf[pos..pos + len].to_vec();
                    pos += len;
                }
                _ => skip_field(buf, &mut pos, wire)?,
            }
        }
        if ephemeral_key.is_empty() || ciphertext.is_empty() {
            bail!("incomplete WhisperMessage");
        }
        Ok(Self {
            ephemeral_key,
            counter,
            previous_counter,
            ciphertext,
        })
    }
}

/// Decoded `textsecure.PreKeyWhisperMessage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreKeyWhisperMessage {
    pub pre_key_id: Option<u32>,
    pub base_key: Vec<u8>,
    pub identity_key: Vec<u8>,
    pub message: Vec<u8>,
    pub registration_id: u32,
    pub signed_pre_key_id: u32,
}

impl PreKeyWhisperMessage {
    /// Encode to protobuf wire bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(id) = self.pre_key_id {
            write_uint32_field(&mut out, 1, id);
        }
        write_bytes_field(&mut out, 2, &self.base_key);
        write_bytes_field(&mut out, 3, &self.identity_key);
        write_bytes_field(&mut out, 4, &self.message);
        write_uint32_field(&mut out, 5, self.registration_id);
        write_uint32_field(&mut out, 6, self.signed_pre_key_id);
        out
    }

    /// Decode from protobuf wire bytes.
    pub fn decode(buf: &[u8]) -> Result<Self> {
        let mut pos = 0;
        let mut pre_key_id = None;
        let mut base_key = Vec::new();
        let mut identity_key = Vec::new();
        let mut message = Vec::new();
        let mut registration_id = 0_u32;
        let mut signed_pre_key_id = 0_u32;
        while pos < buf.len() {
            let tag = read_varint(buf, &mut pos)?;
            let field = tag >> 3;
            let wire = tag & 7;
            match (field, wire) {
                (1, 0) => {
                    pre_key_id = Some(
                        u32::try_from(read_varint(buf, &mut pos)?)
                            .map_err(|_| anyhow!("invalid pre_key_id"))?,
                    );
                }
                (2, 2) => {
                    let len = usize::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid base_key length"))?;
                    if pos + len > buf.len() {
                        bail!("truncated base_key");
                    }
                    base_key = buf[pos..pos + len].to_vec();
                    pos += len;
                }
                (3, 2) => {
                    let len = usize::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid identity_key length"))?;
                    if pos + len > buf.len() {
                        bail!("truncated identity_key");
                    }
                    identity_key = buf[pos..pos + len].to_vec();
                    pos += len;
                }
                (4, 2) => {
                    let len = usize::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid message length"))?;
                    if pos + len > buf.len() {
                        bail!("truncated message");
                    }
                    message = buf[pos..pos + len].to_vec();
                    pos += len;
                }
                (5, 0) => {
                    registration_id = u32::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid registration_id"))?;
                }
                (6, 0) => {
                    signed_pre_key_id = u32::try_from(read_varint(buf, &mut pos)?)
                        .map_err(|_| anyhow!("invalid signed_pre_key_id"))?;
                }
                _ => skip_field(buf, &mut pos, wire)?,
            }
        }
        if base_key.is_empty() || identity_key.is_empty() || message.is_empty() {
            bail!("incomplete PreKeyWhisperMessage");
        }
        Ok(Self {
            pre_key_id,
            base_key,
            identity_key,
            message,
            registration_id,
            signed_pre_key_id,
        })
    }
}

/// Direction of a Double Ratchet chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChainType {
    Sending,
    Receiving,
}

/// Serializable state of a single sending or receiving ratchet chain.
#[derive(Clone, Serialize, Deserialize)]
pub struct ChainState {
    pub chain_type: ChainType,
    pub counter: i64,
    pub chain_key_b64: Option<String>,
    pub message_keys_b64: BTreeMap<u32, String>,
}

/// Pending prekey metadata attached until the peer responds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingPreKey {
    pub signed_key_id: u32,
    pub base_key_b64: String,
    pub pre_key_id: Option<u32>,
}

/// Serializable state of a single Signal Double Ratchet session.
#[derive(Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub registration_id: u32,
    pub local_registration_id: u32,
    pub root_key_b64: String,
    pub remote_identity_key_b64: String,
    pub base_key_b64: String,
    pub last_remote_ephemeral_b64: String,
    pub ephemeral_key_pair: StoredKeyPair,
    pub previous_counter: u32,
    pub chains: BTreeMap<String, ChainState>,
    pub pending_pre_key: Option<PendingPreKey>,
    pub closed_ts: i64,
}

/// Persistent session record holding one active session and archived sessions.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct SessionRecord {
    pub open_session: Option<SessionState>,
    pub archived_sessions: Vec<SessionState>,
}

impl SessionRecord {
    /// Archive the currently open session and clear `open_session`.
    pub fn archive_current_state(&mut self, now_ts: i64) {
        if let Some(mut open) = self.open_session.take() {
            open.closed_ts = now_ts;
            self.archived_sessions.insert(0, open);
            self.archived_sessions.truncate(MAX_ARCHIVED_SESSIONS);
        }
    }

    /// Replace or install the open session state (archiving any previous one).
    pub fn set_open_session(&mut self, state: SessionState, now_ts: i64) {
        self.archive_current_state(now_ts);
        self.open_session = Some(state);
    }

    /// Find a session (open or archived) matching `base_key_b64`.
    pub fn has_session_with_base_key(&self, base_key_b64: &str) -> bool {
        self.open_session
            .as_ref()
            .is_some_and(|s| s.base_key_b64 == base_key_b64)
            || self
                .archived_sessions
                .iter()
                .any(|s| s.base_key_b64 == base_key_b64)
    }

    /// Serialize to compact JSON.
    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    /// Deserialize from JSON.
    pub fn from_json(s: &str) -> Result<Self> {
        Ok(serde_json::from_str(s)?)
    }
}

fn check_signal_version(byte: u8) -> Result<()> {
    let minor = byte & 0x0f;
    let major = byte >> 4;
    if minor > 3 || major < 3 {
        bail!("incompatible Signal version byte: 0x{byte:02x}");
    }
    Ok(())
}

fn aes256_cbc_encrypt(key: &[u8; 32], iv: &[u8; 16], plaintext: &[u8]) -> Result<Vec<u8>> {
    let mut buf = vec![0_u8; plaintext.len() + 16];
    buf[..plaintext.len()].copy_from_slice(plaintext);
    let enc = cbc::Encryptor::<Aes256>::new_from_slices(key, iv)
        .map_err(|_| anyhow!("AES-256-CBC encrypt init failed"))?;
    let ct = enc
        .encrypt_padded_mut::<Pkcs7>(&mut buf, plaintext.len())
        .map_err(|_| anyhow!("AES-256-CBC padding failed"))?;
    Ok(ct.to_vec())
}

fn aes256_cbc_decrypt(key: &[u8; 32], iv: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let mut buf = ciphertext.to_vec();
    let dec = cbc::Decryptor::<Aes256>::new_from_slices(key, iv)
        .map_err(|_| anyhow!("AES-256-CBC decrypt init failed"))?;
    let pt = dec
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .map_err(|_| anyhow!("AES-256-CBC unpad failed"))?;
    Ok(pt.to_vec())
}

fn compute_whisper_mac(
    mac_key: &[u8; 32],
    sender_ik_33: &[u8],
    receiver_ik_33: &[u8],
    version_byte: u8,
    proto_bytes: &[u8],
) -> [u8; WHISPER_MAC_LEN] {
    let mut input = Vec::with_capacity(66 + 1 + proto_bytes.len());
    input.extend_from_slice(sender_ik_33);
    input.extend_from_slice(receiver_ik_33);
    input.push(version_byte);
    input.extend_from_slice(proto_bytes);
    let full = hmac_sha256(mac_key, &input);
    let mut mac = [0_u8; WHISPER_MAC_LEN];
    mac.copy_from_slice(&full[..WHISPER_MAC_LEN]);
    mac
}

fn decode_32_b64(b64: &str) -> Result<Zeroizing<[u8; 32]>> {
    let raw = Zeroizing::new(B64.decode(b64)?);
    let arr: [u8; 32] = (*raw)
        .as_slice()
        .try_into()
        .map_err(|_| anyhow!("expected 32-byte base64 key, got {}", raw.len()))?;
    Ok(Zeroizing::new(arr))
}

fn fill_message_keys(chain: &mut ChainState, target_counter: u32) -> Result<()> {
    let target = i64::from(target_counter);
    if chain.counter >= target {
        return Ok(());
    }
    if target - chain.counter > MAX_MESSAGE_KEYS as i64 {
        bail!("over {MAX_MESSAGE_KEYS} messages into the future");
    }
    let ck_b64 = chain
        .chain_key_b64
        .as_deref()
        .ok_or_else(|| anyhow!("chain already closed"))?;
    let mut ck = decode_32_b64(ck_b64)?;
    while chain.counter < target {
        let mk = Zeroizing::new(hmac_sha256(&*ck, &[0x01]));
        let next_ck = Zeroizing::new(hmac_sha256(&*ck, &[0x02]));
        let next_idx = (chain.counter + 1) as u32;
        chain.message_keys_b64.insert(next_idx, B64.encode(&*mk));
        chain.counter += 1;
        *ck = *next_ck;
    }
    chain.chain_key_b64 = Some(B64.encode(&*ck));
    Ok(())
}

fn calculate_ratchet_step(
    state: &mut SessionState,
    remote_ephemeral_33: &[u8],
    is_sending: bool,
) -> Result<()> {
    let eph_kp = state.ephemeral_key_pair.to_live()?;
    let shared = Zeroizing::new(calculate_agreement(&*eph_kp.private_key, remote_ephemeral_33)?);
    let root_key = decode_32_b64(&state.root_key_b64)?;
    let (new_root, chain_key, _) = signal_hkdf(&*shared, &root_key, HKDF_INFO_RATCHET)?;
    state.root_key_b64 = B64.encode(&*new_root);

    let chain_pub_b64 = if is_sending {
        B64.encode(eph_kp.public_key)
    } else {
        B64.encode(remote_ephemeral_33)
    };
    state.chains.insert(
        chain_pub_b64,
        ChainState {
            chain_type: if is_sending {
                ChainType::Sending
            } else {
                ChainType::Receiving
            },
            counter: -1,
            chain_key_b64: Some(B64.encode(&*chain_key)),
            message_keys_b64: BTreeMap::new(),
        },
    );
    Ok(())
}

fn maybe_step_ratchet(
    state: &mut SessionState,
    remote_ephemeral_33: &[u8],
    previous_counter: u32,
) -> Result<()> {
    let remote_b64 = B64.encode(remote_ephemeral_33);
    if state.chains.contains_key(&remote_b64) {
        return Ok(());
    }
    let last_remote = state.last_remote_ephemeral_b64.clone();
    if let Some(prev_recv) = state.chains.get_mut(&last_remote) {
        if prev_recv.chain_key_b64.is_some() {
            let _ = fill_message_keys(prev_recv, previous_counter);
            prev_recv.chain_key_b64 = None;
        }
    }
    calculate_ratchet_step(state, remote_ephemeral_33, false)?;

    let old_send_pub_b64 = state.ephemeral_key_pair.pub_key_b64.clone();
    if let Some(old_send) = state.chains.remove(&old_send_pub_b64) {
        state.previous_counter = old_send.counter.max(0) as u32;
    }
    let new_eph = SignalKeyPair::generate()?;
    state.ephemeral_key_pair = StoredKeyPair::from_live(&new_eph);
    calculate_ratchet_step(state, remote_ephemeral_33, true)?;
    state.last_remote_ephemeral_b64 = remote_b64;
    Ok(())
}

fn x3dh_derive_root_and_chain(
    is_initiator: bool,
    local_ik: &SignalKeyPair,
    local_base_or_spk: &SignalKeyPair,
    local_one_time_pk: Option<&SignalKeyPair>,
    remote_ik_33: &[u8],
    remote_spk_or_base_33: &[u8],
    remote_opk_33: Option<&[u8]>,
) -> Result<(Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>)> {
    let d1 = Zeroizing::new(calculate_agreement(&*local_ik.private_key, remote_spk_or_base_33)?);
    let d2 = Zeroizing::new(calculate_agreement(&*local_base_or_spk.private_key, remote_ik_33)?);
    let d3 = Zeroizing::new(calculate_agreement(
        &*local_base_or_spk.private_key,
        remote_spk_or_base_33,
    )?);

    let mut ikm = Zeroizing::new(Vec::with_capacity(160));
    ikm.extend_from_slice(&[0xff_u8; 32]);
    if is_initiator {
        ikm.extend_from_slice(&*d1);
        ikm.extend_from_slice(&*d2);
    } else {
        ikm.extend_from_slice(&*d2);
        ikm.extend_from_slice(&*d1);
    }
    ikm.extend_from_slice(&*d3);

    if let (Some(local_opk), Some(remote_opk)) = (local_one_time_pk, remote_opk_33) {
        let d4 = Zeroizing::new(calculate_agreement(&*local_opk.private_key, remote_opk)?);
        ikm.extend_from_slice(&*d4);
    } else if !is_initiator {
        if let (Some(local_opk), Some(remote_base)) = (local_one_time_pk, Some(remote_spk_or_base_33)) {
            let d4 = Zeroizing::new(calculate_agreement(&*local_opk.private_key, remote_base)?);
            ikm.extend_from_slice(&*d4);
        }
    }

    let zero_salt = [0_u8; 32];
    let (root_key, chain_key, _) = signal_hkdf(&ikm, &zero_salt, HKDF_INFO_TEXT)?;
    Ok((root_key, chain_key))
}

/// Initialize a Signal v3 session as initiator (Alice) from a peer [`PreKeyBundle`].
pub fn init_session_alice(
    record: &mut SessionRecord,
    local_identity: &SignalKeyPair,
    local_registration_id: u32,
    bundle: &PreKeyBundle,
    now_ts: i64,
) -> Result<()> {
    curve25519_verify(
        &bundle.identity_key,
        &bundle.signed_pre_key_public,
        &bundle.signed_pre_key_signature,
    )?;
    let remote_ik_u = strip_curve_type_prefix(&bundle.identity_key)?;
    let mut remote_ik_33 = [0_u8; 33];
    remote_ik_33[0] = SIGNAL_KEY_PREFIX;
    remote_ik_33[1..33].copy_from_slice(&remote_ik_u);

    let remote_spk_u = strip_curve_type_prefix(&bundle.signed_pre_key_public)?;
    let mut remote_spk_33 = [0_u8; 33];
    remote_spk_33[0] = SIGNAL_KEY_PREFIX;
    remote_spk_33[1..33].copy_from_slice(&remote_spk_u);

    let remote_opk_33: Option<[u8; 33]> = match bundle.pre_key_public.as_deref() {
        Some(pk) => {
            let u = strip_curve_type_prefix(pk)?;
            let mut full = [0_u8; 33];
            full[0] = SIGNAL_KEY_PREFIX;
            full[1..33].copy_from_slice(&u);
            Some(full)
        }
        None => None,
    };

    let base_key = SignalKeyPair::generate()?;
    let d1 = Zeroizing::new(calculate_agreement(&*local_identity.private_key, &remote_spk_33)?);
    let d2 = Zeroizing::new(calculate_agreement(&*base_key.private_key, &remote_ik_33)?);
    let d3 = Zeroizing::new(calculate_agreement(&*base_key.private_key, &remote_spk_33)?);

    let mut ikm = Zeroizing::new(Vec::with_capacity(160));
    ikm.extend_from_slice(&[0xff_u8; 32]);
    ikm.extend_from_slice(&*d1);
    ikm.extend_from_slice(&*d2);
    ikm.extend_from_slice(&*d3);
    if let Some(opk) = remote_opk_33.as_ref() {
        let d4 = Zeroizing::new(calculate_agreement(&*base_key.private_key, opk)?);
        ikm.extend_from_slice(&*d4);
    }

    let zero_salt = [0_u8; 32];
    let (root_key, _, _) = signal_hkdf(&ikm, &zero_salt, HKDF_INFO_TEXT)?;
    let ephemeral = SignalKeyPair::generate()?;

    let mut state = SessionState {
        registration_id: bundle.registration_id,
        local_registration_id,
        root_key_b64: B64.encode(&*root_key),
        remote_identity_key_b64: B64.encode(remote_ik_33),
        base_key_b64: B64.encode(base_key.public_key),
        last_remote_ephemeral_b64: B64.encode(remote_spk_33),
        ephemeral_key_pair: StoredKeyPair::from_live(&ephemeral),
        previous_counter: 0,
        chains: BTreeMap::new(),
        pending_pre_key: Some(PendingPreKey {
            signed_key_id: bundle.signed_pre_key_id,
            base_key_b64: B64.encode(base_key.public_key),
            pre_key_id: bundle.pre_key_id,
        }),
        closed_ts: -1,
    };
    calculate_ratchet_step(&mut state, &remote_spk_33, true)?;
    record.set_open_session(state, now_ts);
    Ok(())
}

/// Initialize a Signal v3 session as responder (Bob) from an incoming `PreKeyWhisperMessage`.
fn init_session_bob(
    local_identity: &SignalKeyPair,
    local_registration_id: u32,
    signed_pre_key: &SignalKeyPair,
    one_time_pre_key: Option<&SignalKeyPair>,
    msg: &PreKeyWhisperMessage,
) -> Result<SessionState> {
    let remote_ik_u = strip_curve_type_prefix(&msg.identity_key)?;
    let mut remote_ik_33 = [0_u8; 33];
    remote_ik_33[0] = SIGNAL_KEY_PREFIX;
    remote_ik_33[1..33].copy_from_slice(&remote_ik_u);

    let remote_base_u = strip_curve_type_prefix(&msg.base_key)?;
    let mut remote_base_33 = [0_u8; 33];
    remote_base_33[0] = SIGNAL_KEY_PREFIX;
    remote_base_33[1..33].copy_from_slice(&remote_base_u);

    let (root_key, _) = x3dh_derive_root_and_chain(
        false,
        local_identity,
        signed_pre_key,
        one_time_pre_key,
        &remote_ik_33,
        &remote_base_33,
        None,
    )?;

    Ok(SessionState {
        registration_id: msg.registration_id,
        local_registration_id,
        root_key_b64: B64.encode(&*root_key),
        remote_identity_key_b64: B64.encode(remote_ik_33),
        base_key_b64: B64.encode(remote_base_33),
        last_remote_ephemeral_b64: B64.encode(remote_base_33),
        ephemeral_key_pair: StoredKeyPair::from_live(signed_pre_key),
        previous_counter: 0,
        chains: BTreeMap::new(),
        pending_pre_key: None,
        closed_ts: -1,
    })
}

/// Encrypt `plaintext` using the open session in `record`.
pub fn encrypt_message(
    record: &mut SessionRecord,
    local_identity: &SignalKeyPair,
    plaintext: &[u8],
) -> Result<EncryptedSignalMsg> {
    let state = record
        .open_session
        .as_mut()
        .ok_or_else(|| anyhow!("no open Signal session"))?;
    let eph_pub_b64 = state.ephemeral_key_pair.pub_key_b64.clone();
    let eph_pub = B64.decode(&eph_pub_b64)?;
    let remote_ik = B64.decode(&state.remote_identity_key_b64)?;
    let prev_counter = state.previous_counter;
    let reg_id = state.registration_id;
    let local_reg_id = state.local_registration_id;

    let chain = state
        .chains
        .get_mut(&eph_pub_b64)
        .ok_or_else(|| anyhow!("missing sending chain"))?;
    if chain.chain_type == ChainType::Receiving {
        bail!("attempted to encrypt on a receiving chain");
    }
    let next_counter = (chain.counter + 1) as u32;
    fill_message_keys(chain, next_counter)?;
    let mk_b64 = chain
        .message_keys_b64
        .remove(&next_counter)
        .ok_or_else(|| anyhow!("message key missing after fill"))?;
    let mk = decode_32_b64(&mk_b64)?;

    let zero_salt = [0_u8; 32];
    let (cipher_key, mac_key, iv32) = signal_hkdf(&*mk, &zero_salt, HKDF_INFO_MESSAGE_KEYS)?;
    let mut iv = [0_u8; 16];
    iv.copy_from_slice(&iv32[..16]);

    let ct = aes256_cbc_encrypt(&cipher_key, &iv, plaintext)?;
    let whisper = WhisperMessage {
        ephemeral_key: eph_pub,
        counter: next_counter,
        previous_counter: prev_counter,
        ciphertext: ct,
    };
    let proto_bytes = whisper.encode();
    let mac = compute_whisper_mac(
        &mac_key,
        &local_identity.public_key,
        &remote_ik,
        SIGNAL_VERSION_BYTE,
        &proto_bytes,
    );

    let mut whisper_body = Vec::with_capacity(1 + proto_bytes.len() + WHISPER_MAC_LEN);
    whisper_body.push(SIGNAL_VERSION_BYTE);
    whisper_body.extend_from_slice(&proto_bytes);
    whisper_body.extend_from_slice(&mac);

    if let Some(pending) = state.pending_pre_key.as_ref() {
        let base_key = B64.decode(&pending.base_key_b64)?;
        let prekey_msg = PreKeyWhisperMessage {
            pre_key_id: pending.pre_key_id,
            base_key,
            identity_key: local_identity.public_key.to_vec(),
            message: whisper_body,
            registration_id: local_reg_id,
            signed_pre_key_id: pending.signed_key_id,
        };
        let pk_proto = prekey_msg.encode();
        let mut pk_body = Vec::with_capacity(1 + pk_proto.len());
        pk_body.push(SIGNAL_VERSION_BYTE);
        pk_body.extend_from_slice(&pk_proto);
        Ok(EncryptedSignalMsg {
            msg_type: SIGNAL_TYPE_PREKEY,
            body: pk_body,
            registration_id: reg_id,
        })
    } else {
        Ok(EncryptedSignalMsg {
            msg_type: SIGNAL_TYPE_WHISPER,
            body: whisper_body,
            registration_id: reg_id,
        })
    }
}

fn do_decrypt_whisper_message(
    state: &mut SessionState,
    local_identity: &SignalKeyPair,
    message_bytes: &[u8],
) -> Result<Vec<u8>> {
    if message_bytes.len() < 1 + WHISPER_MAC_LEN + 2 {
        bail!("WhisperMessage too short");
    }
    check_signal_version(message_bytes[0])?;
    let proto_end = message_bytes.len() - WHISPER_MAC_LEN;
    let proto_bytes = &message_bytes[1..proto_end];
    let recv_mac = &message_bytes[proto_end..];
    let whisper = WhisperMessage::decode(proto_bytes)?;

    let remote_eph_u = strip_curve_type_prefix(&whisper.ephemeral_key)?;
    let mut remote_eph_33 = [0_u8; 33];
    remote_eph_33[0] = SIGNAL_KEY_PREFIX;
    remote_eph_33[1..33].copy_from_slice(&remote_eph_u);

    maybe_step_ratchet(state, &remote_eph_33, whisper.previous_counter)?;

    let eph_b64 = B64.encode(remote_eph_33);
    let chain = state
        .chains
        .get_mut(&eph_b64)
        .ok_or_else(|| anyhow!("missing receiving chain"))?;
    if chain.chain_type == ChainType::Sending {
        bail!("attempted to decrypt on a sending chain");
    }
    fill_message_keys(chain, whisper.counter)?;
    let mk_b64 = chain
        .message_keys_b64
        .get(&whisper.counter)
        .cloned()
        .ok_or_else(|| anyhow!("duplicate or expired message key for counter {}", whisper.counter))?;
    let mk = decode_32_b64(&mk_b64)?;

    let zero_salt = [0_u8; 32];
    let (cipher_key, mac_key, iv32) = signal_hkdf(&*mk, &zero_salt, HKDF_INFO_MESSAGE_KEYS)?;
    let remote_ik = B64.decode(&state.remote_identity_key_b64)?;
    let expected_mac = compute_whisper_mac(
        &mac_key,
        &remote_ik,
        &local_identity.public_key,
        message_bytes[0],
        proto_bytes,
    );
    if !bool::from(expected_mac.ct_eq(recv_mac)) {
        bail!("Bad MAC");
    }

    let mut iv = [0_u8; 16];
    iv.copy_from_slice(&iv32[..16]);
    let plaintext = aes256_cbc_decrypt(&cipher_key, &iv, &whisper.ciphertext)?;

    if let Some(chain) = state.chains.get_mut(&eph_b64) {
        chain.message_keys_b64.remove(&whisper.counter);
    }
    state.pending_pre_key = None;
    Ok(plaintext)
}

/// Decrypt a `WhisperMessage` (wire type `2`) using open or archived sessions in `record`.
pub fn decrypt_whisper_message(
    record: &mut SessionRecord,
    local_identity: &SignalKeyPair,
    message_bytes: &[u8],
    now_ts: i64,
) -> Result<Vec<u8>> {
    if let Some(open) = record.open_session.as_ref() {
        let mut candidate = open.clone();
        if let Ok(pt) = do_decrypt_whisper_message(&mut candidate, local_identity, message_bytes) {
            record.open_session = Some(candidate);
            return Ok(pt);
        }
    }
    let mut matched: Option<(usize, SessionState, Vec<u8>)> = None;
    for (idx, archived) in record.archived_sessions.iter().enumerate() {
        let mut candidate = archived.clone();
        if let Ok(pt) = do_decrypt_whisper_message(&mut candidate, local_identity, message_bytes) {
            matched = Some((idx, candidate, pt));
            break;
        }
    }
    if let Some((idx, promoted, pt)) = matched {
        record.archived_sessions.remove(idx);
        record.set_open_session(promoted, now_ts);
        return Ok(pt);
    }
    bail!("no Signal session could decrypt WhisperMessage")
}

/// Decrypt a `PreKeyWhisperMessage` (wire type `3`) and return `(plaintext, consumed_pre_key_id)`.
pub fn decrypt_prekey_whisper_message<FSpk, FOpk>(
    record: &mut SessionRecord,
    local_identity: &SignalKeyPair,
    local_registration_id: u32,
    message_bytes: &[u8],
    load_signed_prekey: FSpk,
    load_one_time_prekey: FOpk,
    now_ts: i64,
) -> Result<(Vec<u8>, Option<u32>)>
where
    FSpk: Fn(u32) -> Option<SignalKeyPair>,
    FOpk: Fn(u32) -> Option<SignalKeyPair>,
{
    let (&version, proto_bytes) = message_bytes
        .split_first()
        .ok_or_else(|| anyhow!("PreKeyWhisperMessage too short"))?;
    check_signal_version(version)?;
    let pk_msg = PreKeyWhisperMessage::decode(proto_bytes)?;

    let remote_base_u = strip_curve_type_prefix(&pk_msg.base_key)?;
    let mut remote_base_33 = [0_u8; 33];
    remote_base_33[0] = SIGNAL_KEY_PREFIX;
    remote_base_33[1..33].copy_from_slice(&remote_base_u);
    let base_key_b64 = B64.encode(remote_base_33);

    if record.has_session_with_base_key(&base_key_b64) {
        let pt = decrypt_whisper_message(record, local_identity, &pk_msg.message, now_ts)?;
        return Ok((pt, None));
    }

    let spk = load_signed_prekey(pk_msg.signed_pre_key_id)
        .ok_or_else(|| anyhow!("missing signed prekey {}", pk_msg.signed_pre_key_id))?;
    let opk = pk_msg.pre_key_id.and_then(load_one_time_prekey);

    let mut new_state = init_session_bob(
        local_identity,
        local_registration_id,
        &spk,
        opk.as_ref(),
        &pk_msg,
    )?;
    let pt = do_decrypt_whisper_message(&mut new_state, local_identity, &pk_msg.message)?;
    record.set_open_session(new_state, now_ts);
    let consumed = if opk.is_some() {
        pk_msg.pre_key_id
    } else {
        None
    };
    Ok((pt, consumed))
}

/// Parsed E2EE media encryption descriptor extracted from `?e2esession=...`.
#[derive(Clone)]
pub struct E2eeMediaKey {
    pub key: Zeroizing<[u8; 32]>,
    pub iv: Vec<u8>,
    pub tag: Option<[u8; 16]>,
    pub is_block_ctr: bool,
}

/// Decode a URL query value percent-encoding (`%2B`, `%2F`, `%3D`, etc.).
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parse `?e2esession=<b64>` and optional `&version=2` from a Zalo media URL.
pub fn parse_e2ee_media_url(url: &str) -> Option<E2eeMediaKey> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or_default();
    let mut session_b64: Option<String> = None;
    let mut is_block_ctr = false;
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k == "e2esession" && !v.is_empty() {
            session_b64 = Some(percent_decode(v));
        } else if k == "version" && v == "2" {
            is_block_ctr = true;
        }
    }
    let b64 = session_b64?;
    let raw = Zeroizing::new(B64.decode(b64.trim()).ok()?);
    if is_block_ctr {
        if raw.len() < 48 {
            return None;
        }
        let mut key = Zeroizing::new([0_u8; 32]);
        key.copy_from_slice(&raw[0..32]);
        Some(E2eeMediaKey {
            key,
            iv: raw[32..48].to_vec(),
            tag: None,
            is_block_ctr: true,
        })
    } else {
        if raw.len() < 60 {
            return None;
        }
        let mut key = Zeroizing::new([0_u8; 32]);
        key.copy_from_slice(&raw[0..32]);
        let mut tag = [0_u8; 16];
        tag.copy_from_slice(&raw[44..60]);
        Some(E2eeMediaKey {
            key,
            iv: raw[32..44].to_vec(),
            tag: Some(tag),
            is_block_ctr: false,
        })
    }
}

/// Strip `e2esession` and `version=2` query parameters before sending a CDN HTTP GET.
pub fn strip_e2ee_media_url(url: &str) -> String {
    let Some((base, rest)) = url.split_once('?') else {
        return url.to_string();
    };
    let (query, frag) = match rest.split_once('#') {
        Some((q, f)) => (q, Some(f)),
        None => (rest, None),
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split_once('=').map(|(k, _)| k).unwrap_or(pair);
            key != "e2esession" && !(*pair == "version=2")
        })
        .collect();
    let mut out = if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    };
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

/// Replace the `e2esession=<...>` value inside `url` with `new_b64_key`.
pub fn update_e2esession_key(url: &str, new_b64_key: &str) -> String {
    if url.is_empty() || new_b64_key.is_empty() {
        return String::new();
    }
    let Some((base, rest)) = url.split_once('?') else {
        return format!("{url}?e2esession={new_b64_key}");
    };
    let (query, frag) = match rest.split_once('#') {
        Some((q, f)) => (q, Some(f)),
        None => (rest, None),
    };
    let mut replaced = false;
    let parts: Vec<String> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| {
            if let Some((k, _)) = pair.split_once('=') {
                if k == "e2esession" {
                    replaced = true;
                    return format!("e2esession={new_b64_key}");
                }
            }
            pair.to_string()
        })
        .collect();
    let mut out = if replaced {
        format!("{base}?{}", parts.join("&"))
    } else if parts.is_empty() {
        format!("{base}?e2esession={new_b64_key}")
    } else {
        format!("{base}?{}&e2esession={new_b64_key}", parts.join("&"))
    };
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

/// Extract the raw value of `?e2esession=...` from `url`.
pub fn extract_e2esession_key(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or_default();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "e2esession" && !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Apply AES-256-CTR with a reset 16-byte IV to each full 4096-byte block.
fn decrypt_aes256_ctr_block_by_block(
    key: &[u8; 32],
    iv: &[u8; 16],
    data: &[u8],
) -> Result<Vec<u8>> {
    let cipher = Aes256::new_from_slice(key).map_err(|_| anyhow!("AES-256 init failed"))?;
    let mut out = data.to_vec();
    let full_blocks = out.len() / MEDIA_CTR_BLOCK_SIZE;
    let base_ctr = u128::from_be_bytes(*iv);
    for blk_idx in 0..full_blocks {
        let start = blk_idx * MEDIA_CTR_BLOCK_SIZE;
        let end = start + MEDIA_CTR_BLOCK_SIZE;
        let chunk = &mut out[start..end];
        let mut ctr_val = base_ctr;
        let mut offset = 0;
        while offset < chunk.len() {
            let mut keystream = aes::Block::from(ctr_val.to_be_bytes());
            cipher.encrypt_block(&mut keystream);
            let n = (chunk.len() - offset).min(16);
            for i in 0..n {
                chunk[offset + i] ^= keystream[i];
            }
            offset += n;
            ctr_val = ctr_val.wrapping_add(1);
        }
    }
    Ok(out)
}

/// Decrypt downloaded E2EE media bytes if `url` carries `?e2esession=<b64>`.
///
/// If `url` has no `e2esession=` parameter, returns `encrypted_bytes` unchanged.
pub fn decrypt_e2ee_media_bytes(url: &str, encrypted_bytes: &[u8]) -> Result<Vec<u8>> {
    let Some(media_key) = parse_e2ee_media_url(url) else {
        return Ok(encrypted_bytes.to_vec());
    };
    if media_key.is_block_ctr {
        let iv: [u8; 16] = media_key
            .iv
            .as_slice()
            .try_into()
            .map_err(|_| anyhow!("invalid AES-CTR IV length"))?;
        decrypt_aes256_ctr_block_by_block(&media_key.key, &iv, encrypted_bytes)
    } else {
        let nonce_bytes: [u8; 12] = media_key
            .iv
            .as_slice()
            .try_into()
            .map_err(|_| anyhow!("invalid AES-GCM nonce length"))?;
        let tag_bytes = media_key
            .tag
            .ok_or_else(|| anyhow!("missing AES-GCM tag"))?;
        let cipher = Aes256Gcm::new_from_slice(&*media_key.key)
            .map_err(|_| anyhow!("AES-256-GCM init failed"))?;
        let mut buf = encrypted_bytes.to_vec();
        cipher
            .decrypt_in_place_detached(Nonce::from_slice(&nonce_bytes), b"", &mut buf, Tag::from_slice(&tag_bytes))
            .map_err(|_| anyhow!("E2EE media AES-256-GCM authentication failed"))?;
        Ok(buf)
    }
}

/// Decode a 4-byte little-endian unsigned integer (`bufferToNumber` in Zalo PC).
pub fn decode_le_u32(bytes: &[u8]) -> Option<u32> {
    if bytes.len() >= 4 {
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    } else if !bytes.is_empty() {
        let mut padded = [0_u8; 4];
        padded[..bytes.len()].copy_from_slice(bytes);
        Some(u32::from_le_bytes(padded))
    } else {
        None
    }
}

/// Encode a `u32` as 4-byte little-endian bytes (`numberToBuffer` in Zalo PC).
pub fn encode_le_u32(val: u32) -> [u8; 4] {
    val.to_le_bytes()
}

/// Check whether a raw wire message JSON object contains E2EE Signal ciphertext.
pub fn is_e2ee_wire_message(msg: &Value) -> bool {
    let msg_type = msg.get("msgType").and_then(Value::as_str).unwrap_or("");
    let content = msg.get("content");
    match msg_type {
        "webchat" | "" => content
            .and_then(|c| {
                c.as_str()
                    .or_else(|| c.get("title").and_then(Value::as_str))
            })
            .is_some_and(looks_like_signal_ciphertext),
        "chat.sticker" | "sticker" => content
            .and_then(|c| c.get("id").and_then(Value::as_str))
            .is_some_and(looks_like_signal_ciphertext),
        "chat.photo" | "photo" | "chat.video.msg" | "chat.video" | "chat.voice" | "chat.file"
        | "share.file" | "chat.doodle" => content
            .and_then(|c| c.get("href").and_then(Value::as_str))
            .is_some_and(|h| {
                extract_e2esession_key(h).is_some_and(|k| looks_like_signal_ciphertext(&k))
                    || looks_like_signal_ciphertext(h)
            }),
        "chat.recommended" | "chat.gif" | "chat.location" | "chat.location.new" => content
            .and_then(|c| {
                c.get("title")
                    .or_else(|| c.get("href"))
                    .or_else(|| c.get("description"))
                    .and_then(Value::as_str)
            })
            .is_some_and(looks_like_signal_ciphertext),
        _ => false,
    }
}

/// Check whether a message is a self-echo from our own E2EE device (`WEB = 1`).
pub fn is_own_device_echo(msg: &Value) -> bool {
    let uid_from = msg.get("uidFrom").and_then(Value::as_str).unwrap_or("");
    let platform = msg
        .pointer("/paramsExt/platformType")
        .and_then(Value::as_u64)
        .map(|p| p as u8);
    let msg_type = msg.get("msgType").and_then(Value::as_str).unwrap_or("");
    uid_from == "0" && platform == Some(ZASLOP_E2EE_DEVICE_ID) && msg_type != "chat.undo"
}

/// Sanitize an undecryptable E2EE wire message so raw base64 never leaks to UI or sticker state.
pub fn mark_undecryptable_wire_message(msg: &Value) -> Value {
    let mut out = msg.clone();
    let msg_type = msg.get("msgType").and_then(Value::as_str).unwrap_or("");
    if matches!(msg_type, "chat.sticker" | "sticker") {
        if let Some(obj) = out.as_object_mut() {
            obj.insert("msgType".into(), json!("webchat"));
            obj.insert("content".into(), json!(E2EE_UNDECRYPTABLE_STICKER));
            obj.insert("e2eeStatus".into(), json!("failed"));
        }
    } else if let Some(obj) = out.as_object_mut() {
        obj.insert("content".into(), json!(E2EE_UNDECRYPTABLE_TEXT));
        obj.insert("e2eeStatus".into(), json!("failed"));
    }
    out
}

/// Extract ordered ciphertexts to decrypt from a Zalo E2EE wire message.
fn extract_ciphers(msg: &Value) -> Vec<String> {
    let msg_type = msg.get("msgType").and_then(Value::as_str).unwrap_or("");
    let Some(content) = msg.get("content") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let push_opt = |v: &mut Vec<String>, s: Option<&str>| {
        v.push(s.unwrap_or_default().to_string());
    };
    let push_ref = |v: &mut Vec<String>, m: &Value| {
        if let Some(r) = m.pointer("/reference/data").and_then(Value::as_str) {
            if !r.is_empty() {
                v.push(r.to_string());
            }
        }
    };

    match msg_type {
        "webchat" | "" => {
            if let Some(s) = content.as_str() {
                out.push(s.to_string());
            } else if content.get("action").and_then(Value::as_str) == Some("rtf") {
                push_opt(&mut out, content.get("title").and_then(Value::as_str));
                push_opt(&mut out, content.get("params").and_then(Value::as_str));
            }
            if let Some(q) = msg.get("quote").filter(|v| v.is_object()) {
                let qmsg = q.get("msg").and_then(|v| {
                    v.as_str().or_else(|| {
                        (v.get("action").and_then(Value::as_str) == Some("rtf"))
                            .then(|| v.get("title").and_then(Value::as_str))
                            .flatten()
                    })
                });
                push_opt(&mut out, qmsg);
                if let Some(d) = q.get("fromD").and_then(Value::as_str) {
                    if !d.is_empty() {
                        out.push(d.to_string());
                    }
                }
                if let Some(g) = q.get("gOwnerId").and_then(Value::as_str) {
                    if !g.is_empty() {
                        out.push(g.to_string());
                    }
                }
                if let Some(a) = q.get("attach").and_then(Value::as_str) {
                    if !a.is_empty() {
                        out.push(a.to_string());
                    }
                }
            }
            if let Some(mentions) = msg.get("mentions").and_then(Value::as_array) {
                for m in mentions {
                    push_opt(&mut out, m.get("gUid").and_then(Value::as_str));
                }
            }
            push_ref(&mut out, msg);
        }
        "chat.sticker" | "sticker" => {
            push_opt(&mut out, content.get("id").and_then(Value::as_str));
            push_opt(&mut out, content.get("catId").and_then(Value::as_str));
            push_opt(&mut out, content.get("type").and_then(Value::as_str));
            if let Some(ext_str) = content.get("extInfo").and_then(Value::as_str) {
                if let Ok(ext) = serde_json::from_str::<Value>(ext_str) {
                    if let Some(p) = ext.get("params").and_then(Value::as_str) {
                        out.push(p.to_string());
                    }
                }
            }
            push_ref(&mut out, msg);
        }
        "chat.photo" | "photo" => {
            let href = content.get("href").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(href).unwrap_or_else(|| href.to_string()));
            push_opt(&mut out, content.get("params").and_then(Value::as_str));
            let thumb = content.get("thumb").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(thumb).unwrap_or_else(|| thumb.to_string()));
            let title = content.get("title").and_then(Value::as_str).unwrap_or("");
            out.push(percent_decode(title));
            push_opt(&mut out, content.get("description").and_then(Value::as_str));
            if let Some(mentions) = msg.get("mentions").and_then(Value::as_array) {
                for m in mentions {
                    push_opt(&mut out, m.get("gUid").and_then(Value::as_str));
                }
            }
            push_ref(&mut out, msg);
        }
        "chat.file" | "share.file" => {
            let href = content.get("href").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(href).unwrap_or_default());
            push_opt(&mut out, content.get("params").and_then(Value::as_str));
            let title = content.get("title").and_then(Value::as_str).unwrap_or("");
            out.push(percent_decode(title));
            let thumb = content.get("thumb").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(thumb).unwrap_or_default());
            push_opt(&mut out, content.get("description").and_then(Value::as_str));
            push_opt(&mut out, content.get("type").and_then(Value::as_str));
            push_ref(&mut out, msg);
        }
        "chat.voice" | "chat.doodle" => {
            let href = content.get("href").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(href).unwrap_or_default());
            push_opt(&mut out, content.get("params").and_then(Value::as_str));
            push_ref(&mut out, msg);
        }
        "chat.video.msg" | "chat.video" => {
            let href = content.get("href").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(href).unwrap_or_default());
            push_opt(&mut out, content.get("params").and_then(Value::as_str));
            let thumb = content.get("thumb").and_then(Value::as_str).unwrap_or("");
            out.push(extract_e2esession_key(thumb).unwrap_or_default());
            if let Some(title) = content.get("title").and_then(Value::as_str) {
                if !title.is_empty() {
                    out.push(title.to_string());
                }
            }
            push_ref(&mut out, msg);
        }
        "chat.gif" => {
            for k in ["href", "params", "title", "thumb", "description", "type"] {
                out.push(percent_decode(content.get(k).and_then(Value::as_str).unwrap_or("")));
            }
            push_ref(&mut out, msg);
        }
        "chat.location" | "chat.location.new" => {
            push_opt(&mut out, content.get("description").and_then(Value::as_str));
            push_opt(&mut out, content.get("params").and_then(Value::as_str));
            push_opt(&mut out, content.get("title").and_then(Value::as_str));
            push_ref(&mut out, msg);
        }
        "chat.recommended" => {
            let action = content.get("action").and_then(Value::as_str).unwrap_or("");
            if action == "recommened.link" {
                out.push(percent_decode(content.get("href").and_then(Value::as_str).unwrap_or("")));
                out.push(percent_decode(content.get("params").and_then(Value::as_str).unwrap_or("")));
                out.push(percent_decode(content.get("title").and_then(Value::as_str).unwrap_or("")));
                let thumb = content.get("thumb").and_then(Value::as_str).unwrap_or("");
                if let Some(ek) = extract_e2esession_key(thumb) {
                    out.push(ek);
                } else {
                    out.push(percent_decode(thumb));
                }
                out.push(percent_decode(content.get("description").and_then(Value::as_str).unwrap_or("")));
                out.push(percent_decode(content.get("type").and_then(Value::as_str).unwrap_or("")));
                if let Some(mentions) = msg.get("mentions").and_then(Value::as_array) {
                    for m in mentions {
                        push_opt(&mut out, m.get("gUid").and_then(Value::as_str));
                    }
                }
                push_ref(&mut out, msg);
            } else if action == "recommened.vip" || action == "recommened.stickerset" {
                push_opt(&mut out, content.get("title").and_then(Value::as_str));
                push_opt(&mut out, content.get("thumb").and_then(Value::as_str));
                push_opt(&mut out, content.get("href").and_then(Value::as_str));
                push_opt(&mut out, content.get("description").and_then(Value::as_str));
                push_ref(&mut out, msg);
            } else {
                push_opt(&mut out, content.get("title").and_then(Value::as_str));
                push_opt(&mut out, content.get("thumb").and_then(Value::as_str));
                push_opt(&mut out, content.get("description").and_then(Value::as_str));
                push_opt(&mut out, content.get("href").and_then(Value::as_str));
                push_ref(&mut out, msg);
            }
        }
        _ => {}
    }
    out
}

/// Decrypt a Zalo E2EE wire message using a caller-supplied Signal ciphertext decrypt callback.
///
/// The callback receives each base64 ciphertext string and returns raw decrypted bytes.
/// On decryption failure returns [`mark_undecryptable_wire_message`].
pub fn decrypt_e2ee_wire_message<F>(msg: &Value, mut decrypt_one: F) -> Result<Value>
where
    F: FnMut(&str) -> Result<Vec<u8>>,
{
    let ciphers = extract_ciphers(msg);
    if ciphers.is_empty() {
        return Ok(msg.clone());
    }
    let mut plain_bytes: Vec<Vec<u8>> = Vec::with_capacity(ciphers.len());
    for cipher in &ciphers {
        if cipher.is_empty() {
            plain_bytes.push(Vec::new());
            continue;
        }
        plain_bytes.push(decrypt_one(cipher)?);
    }
    let as_utf8 = |idx: usize| -> String {
        plain_bytes
            .get(idx)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    };

    let mut out = msg.clone();
    let msg_type = msg.get("msgType").and_then(Value::as_str).unwrap_or("");
    match msg_type {
        "webchat" | "" => {
            if msg.get("content").is_some_and(Value::is_string) {
                out["content"] = json!(as_utf8(0));
            } else if msg.pointer("/content/action").and_then(Value::as_str) == Some("rtf") {
                out["content"]["title"] = json!(as_utf8(0));
                out["content"]["params"] = json!(as_utf8(1));
            }
            let mut cursor = if msg.pointer("/content/action").and_then(Value::as_str) == Some("rtf") {
                2
            } else {
                1
            };
            if let Some(q) = msg.get("quote").filter(|v| v.is_object()) {
                out["quote"]["msg"] = json!(as_utf8(cursor));
                cursor += 1;
                if q.get("fromD").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                    out["quote"]["fromD"] = json!(as_utf8(cursor));
                    cursor += 1;
                }
                if q.get("gOwnerId").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                    out["quote"]["gOwnerId"] = json!(as_utf8(cursor));
                    cursor += 1;
                }
                if q.get("attach").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                    out["quote"]["attach"] = json!(as_utf8(cursor));
                    cursor += 1;
                }
            }
            if let Some(mentions) = msg.get("mentions").and_then(Value::as_array) {
                for _ in mentions {
                    cursor += 1;
                }
            }
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(cursor));
            }
        }
        "chat.sticker" | "sticker" => {
            let sid = plain_bytes.first().and_then(|b| decode_le_u32(b)).unwrap_or(0);
            let cat_id = plain_bytes.get(1).and_then(|b| decode_le_u32(b)).unwrap_or(0);
            let stk_type = plain_bytes.get(2).and_then(|b| decode_le_u32(b)).unwrap_or(7);
            if sid == 0 {
                bail!("decrypted sticker id is 0");
            }
            out["content"]["id"] = json!(sid);
            out["content"]["catId"] = json!(cat_id);
            out["content"]["type"] = json!(stk_type);
            let mut cursor = 3;
            if let Some(ext_str) = msg.pointer("/content/extInfo").and_then(Value::as_str) {
                if let Ok(ext) = serde_json::from_str::<Value>(ext_str) {
                    if ext.get("params").is_some() {
                        out["content"]["extInfo"] = json!(json!({ "params": as_utf8(cursor) }).to_string());
                        cursor += 1;
                    }
                }
            }
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(cursor));
            }
        }
        "chat.photo" | "photo" => {
            let orig_href = msg.pointer("/content/href").and_then(Value::as_str).unwrap_or("");
            let orig_thumb = msg.pointer("/content/thumb").and_then(Value::as_str).unwrap_or("");
            let href_val = if extract_e2esession_key(orig_href).is_some() {
                update_e2esession_key(orig_href, &as_utf8(0))
            } else {
                as_utf8(0)
            };
            let thumb_raw = as_utf8(2);
            let thumb_val = if thumb_raw == "null" {
                String::new()
            } else if extract_e2esession_key(orig_thumb).is_some() {
                update_e2esession_key(orig_thumb, &thumb_raw)
            } else {
                thumb_raw
            };
            out["content"]["href"] = json!(href_val);
            out["content"]["params"] = json!(as_utf8(1));
            out["content"]["thumb"] = json!(thumb_val);
            out["content"]["title"] = json!(as_utf8(3));
            out["content"]["description"] = json!(as_utf8(4));
            let mut cursor = 5;
            if let Some(mentions) = msg.get("mentions").and_then(Value::as_array) {
                cursor += mentions.len();
            }
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(cursor));
            }
        }
        "chat.file" | "share.file" => {
            let orig_href = msg.pointer("/content/href").and_then(Value::as_str).unwrap_or("");
            let orig_thumb = msg.pointer("/content/thumb").and_then(Value::as_str).unwrap_or("");
            out["content"]["href"] = json!(update_e2esession_key(orig_href, &as_utf8(0)));
            out["content"]["params"] = json!(as_utf8(1));
            out["content"]["title"] = json!(as_utf8(2));
            out["content"]["thumb"] = json!(update_e2esession_key(orig_thumb, &as_utf8(3)));
            out["content"]["description"] = json!(as_utf8(4));
            out["content"]["type"] = json!(as_utf8(5));
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(6));
            }
        }
        "chat.voice" | "chat.doodle" => {
            let orig_href = msg.pointer("/content/href").and_then(Value::as_str).unwrap_or("");
            out["content"]["href"] = json!(update_e2esession_key(orig_href, &as_utf8(0)));
            out["content"]["params"] = json!(as_utf8(1));
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(2));
            }
        }
        "chat.video.msg" | "chat.video" => {
            let orig_href = msg.pointer("/content/href").and_then(Value::as_str).unwrap_or("");
            let orig_thumb = msg.pointer("/content/thumb").and_then(Value::as_str).unwrap_or("");
            out["content"]["href"] = json!(update_e2esession_key(orig_href, &as_utf8(0)));
            out["content"]["params"] = json!(as_utf8(1));
            out["content"]["thumb"] = json!(update_e2esession_key(orig_thumb, &as_utf8(2)));
            let mut cursor = 3;
            if msg.pointer("/content/title").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["content"]["title"] = json!(as_utf8(cursor));
                cursor += 1;
            }
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(cursor));
            }
        }
        "chat.gif" => {
            for (idx, k) in ["href", "params", "title", "thumb", "description", "type"]
                .iter()
                .enumerate()
            {
                out["content"][*k] = json!(as_utf8(idx));
            }
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(6));
            }
        }
        "chat.location" | "chat.location.new" => {
            out["content"]["description"] = json!(as_utf8(0));
            out["content"]["params"] = json!(as_utf8(1));
            out["content"]["title"] = json!(as_utf8(2));
            if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                out["reference"]["data"] = json!(as_utf8(3));
            }
        }
        "chat.recommended" => {
            let action = msg.pointer("/content/action").and_then(Value::as_str).unwrap_or("");
            if action == "recommened.link" {
                let orig_thumb = msg.pointer("/content/thumb").and_then(Value::as_str).unwrap_or("");
                out["content"]["href"] = json!(as_utf8(0));
                out["content"]["params"] = json!(as_utf8(1));
                out["content"]["title"] = json!(as_utf8(2));
                out["content"]["thumb"] = if extract_e2esession_key(orig_thumb).is_some() {
                    json!(update_e2esession_key(orig_thumb, &as_utf8(3)))
                } else {
                    json!(as_utf8(3))
                };
                out["content"]["description"] = json!(as_utf8(4));
                out["content"]["type"] = json!(as_utf8(5));
                let mut cursor = 6;
                if let Some(mentions) = msg.get("mentions").and_then(Value::as_array) {
                    cursor += mentions.len();
                }
                if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                    out["reference"]["data"] = json!(as_utf8(cursor));
                }
            } else if action == "recommened.vip" || action == "recommened.stickerset" {
                out["content"]["title"] = json!(as_utf8(0));
                out["content"]["thumb"] = json!(as_utf8(1));
                out["content"]["href"] = json!(as_utf8(2));
                out["content"]["description"] = json!(as_utf8(3));
                if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                    out["reference"]["data"] = json!(as_utf8(4));
                }
            } else {
                out["content"]["action"] = json!("recommened.user");
                out["content"]["title"] = json!(as_utf8(0));
                out["content"]["thumb"] = json!(as_utf8(1));
                out["content"]["description"] = json!(as_utf8(2));
                out["content"]["href"] = json!(as_utf8(3));
                if msg.pointer("/reference/data").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                    out["reference"]["data"] = json!(as_utf8(4));
                }
            }
        }
        _ => {}
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("e2eeStatus".into(), json!("decrypted"));
    }
    Ok(out)
}
