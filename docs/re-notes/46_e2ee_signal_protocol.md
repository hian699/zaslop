# Zalo E2EE Signal v3 Protocol (REA-Verified Reference)

## Goal

Document the reverse-engineered end-to-end encryption (E2EE) Signal v3 protocol verified against official Zalo PC 26.12.10 so `zaslop` can register keys, exchange Signal sessions, decrypt incoming/offline E2EE messages and media, and persist live WebSocket messages without drifting from upstream wire contracts.

No real account IDs, cookies (`zpw_sek`), encryption keys (`zpw_enk`), IMEIs, or message payloads are included in this note.

## Sources & Verification

All protocol details were extracted from `Zalo-26.12.10/resources/app.asar` (2026-12-22):

- `pc-dist/libs/libsignal-protocol.static.js` (SHA-256 `85f96ace88fcd21a06a63a041370293577e4ca3a09905acca8b99d9e0708f8a0`)
- `pc-dist/lazy/default-login-main-startup-shared-worker.6568f23985d04a224087.js` (SHA-256 `6bd63fdb69624e4e28656acadf1d91cccb301453979d4bd986bd0944f6b9031d`)

## Device IDs

| Name | Value | Notes |
| :--- | ---: | :--- |
| `MOBILE` | `0` | Primary phone device |
| `WEB` | `1` | Used by `zpw_type = 30` web sessions (including `zaslop`) |
| `PC` | `2` | Official Zalo PC desktop client |
| `SYSTEM` | `3` | System-generated messages |
| `UNKNOWN` | `6` | Unknown/fallback platform |

Using `WEB = 1` keeps `zaslop` isolated from an active official Zalo PC (`PC = 2`) installation.

## WebSocket Commands

### Live & Offline E2EE Message Commands

| Cmd | Name | Role |
| ---: | :--- | :--- |
| `513` | `MSG_11_PC` | Offline 1:1 E2EE message queue (PC) |
| `713` | `MSG_11_PC_SF_ID` | Offline 1:1 E2EE message queue (PC safe ID) |
| `515` | `MSG_11_WEB` | Offline 1:1 E2EE message queue (Web) |
| `715` | `MSG_11_WEB_SF_ID` | Offline 1:1 E2EE message queue (Web safe ID) |
| `514` | `MSG_GROUP` | Offline group E2EE message queue |
| `535` | `PUSH_MISS` | Live missed E2EE message push |
| `551` | `RECEIVE_ONEONE` | Live 1:1 E2EE message push |
| `552` | `RECEIVE_GROUP` | Live group E2EE message push |

### Offline Session & ACK Queues (Must NOT be parsed as chat messages)

| Cmd | Name | Role |
| ---: | :--- | :--- |
| `516` | `SESSION_PC` | Offline E2EE session/key events (PC) |
| `517` | `SESSION_WEB` | Offline E2EE session/key events (Web) |
| `518` | `OFFLINE_ACK_ONE_ONE` | Offline 1:1 delivery/decrypt ACKs |
| `519` | `OFFLINE_ACK_GROUP` | Offline group delivery/decrypt ACKs |

### Queue Pull Priority Order

Plain queues first (`510`, `511`, `603`, `604`, ...), followed by:
1. E2EE 1:1 messages (`515`, `715`, `513`, `713`) — priority `0`
2. E2EE session events (`517`, `516`) — priority `1`
3. E2EE group messages (`514`) — priority `2`
4. E2EE offline ACKs (`518`, `519`) — priority `3`

### Signal RPC & Control Commands

| Cmd | Name | Notes |
| ---: | :--- | :--- |
| `540` | `SUBMIT_BUNDLE` | `{ delSS: 0\|1, key: { deviceId, preKey: { iKey: { id, key }, signature, spKey: { id, key } }, opKeys: [{ id, key }] } }` |
| `541` | `GET_BUNDLE` | `{ uids: [{ uid, deviceId }], isReInit: 0\|1, msgInfoNoti: 0\|1, isAutoUpgrade: 0\|1 }` |
| `542` | `SUBMIT_PREKEYS` | `{ deviceId, id, opKeys: [{ id, key }] }` |
| `543` | `INIT_SESSION` | `{ type: 0\|1, uidTo, data: [{ deviceId, data }] }` |
| `544` | `ACK_INIT_SESSION` | `{ type: 1 (SUCCESS) \| 2 (FAILED), uidTo, data: [{ deviceId, ts, data\|iid }] }` |
| `545` | `DONE_PROCESS_SESSION` / `INIT_SESSION_MOBILE` | ACK processed session events: `{ queueName: "", info: [{ gid, cmd, subCmd: 0, sid, deviceId }] }` |
| `547` | `DELETE_KEY` | Notify peers of regenerated identity/bundle key |
| `548` | `NOTIFY_DELETE_KEY` | Peer regenerated key; mark pairwise session stale |
| `549` | `REQUEST_PREKEYS` | Server requests more one-time prekeys (`OP_KEYS`) or bundle (`BUNDLE_KEY`) |
| `553` | `DELIVER_SEEN_ONEONE` | 1:1 delivery/seen E2EE ACK |
| `554` | `DELIVER_SEEN_GROUP` | Group delivery/seen E2EE ACK |
| `557` | `DELETE_QUEUE_ACK_ONEONE` | Delete processed `518` offline queue entries in chunks of 50 |
| `558` | `DELETE_QUEUE_ACK_GROUP` | Delete processed `519` offline queue entries in chunks of 50 |
| `563` | `GET_LIST_USER_E2EE` | Paginated (`first`, `lastId`) list of E2EE `uids`, `waitUids`, `threads`, `pendingUids` |
| `564` | `GET_KEY_ID` | `{ platformType }` -> `{ keyId, submitTs }` (or `err: -1` if none registered) |
| `580` | `DISABLE_E2EE` | Peer/self disabled E2EE |
| `581` | `ENABLE_E2EE` | Peer/self enabled E2EE |

All RPC requests send `{ data: <payload>, reqId }` and correlate replies by `reqId`.

## HTTP Endpoints (`chat_e2e` / `group_e2e` domains)

- 1:1 (`chat_e2e`): `/api/e2ee/pc/message/sms` (`16000`), `/api/e2ee/pc/message/sticker` (`16001`), `/api/e2ee/pc/message/link` (`16002`), `/api/e2ee/pc/message/quote` (`16003`), `/api/e2ee/pc/message/photo` (`16004`), `/api/e2ee/pc/message/file` (`16005`), `/api/e2ee/pc/message/contact` (`16006`), `/api/e2ee/pc/message/undo` (`16007`), `/api/e2ee/pc/message/multi_undo` (`16008`), `/api/e2ee/pc/message/delete` (`16009`), `/api/e2ee/pc/message/deleteconver` (`16010`), `/api/e2ee/pc/message/gif` (`16011`), `/api/e2ee/pc/message/forward` (`16012`), `/api/e2ee/pc/t/message/delivered` (`16200`), `/api/e2ee/pc/t/message/seen` (`16201`).
- Group (`group_e2e`): `/api/e2ee/pc/group/sms` (`16100`), `/api/e2ee/pc/group/sticker` (`16101`), etc.

## Zalo Signal v3 Cryptography

Verified directly from `pc-dist/libs/libsignal-protocol.static.js`:

- **Identity Key**: `seed = SHA-256("<userId>:<deviceId>")`, clamped X25519 private key (`k[0] &= 248; k[31] &= 127; k[31] |= 64`). Public keys serialized with leading `0x05` byte (33 bytes total).
- **Registration ID**: random non-zero 14-bit value (`1..=16383`).
- **Signed PreKey**: `keyId = registrationId + 1`, signed with Curve25519 XEdDSA over the 33-byte `0x05`-prefixed public key.
- **One-Time PreKeys**: batch of 20 keys starting at `registrationId + 2 + 1` (incrementing `current_op_id`).
- **Wire Envelope**: `base64([type_byte] || payload)` where `type_byte = 3` (`PreKeyWhisperMessage`) or `type_byte = 2` (`WhisperMessage`).
- **Version Byte**: `0x33` (major 3, minor 3).
- **Protobuf Schemas (`WhisperTextProtocol.proto`)**:
  - `WhisperMessage`: `1: ephemeralKey (bytes)`, `2: counter (uint32)`, `3: previousCounter (uint32)`, `4: ciphertext (bytes)`. Framed as `[0x33][proto][mac8]` where `mac8 = HMAC-SHA256(macKey, sender_ik_33 || receiver_ik_33 || 0x33 || proto)[0..8]`.
  - `PreKeyWhisperMessage`: `1: preKeyId (uint32)`, `2: baseKey (bytes)`, `3: identityKey (bytes)`, `4: message (bytes)`, `5: registrationId (uint32)`, `6: signedPreKeyId (uint32)`. Framed as `[0x33][proto]`.
- **Zalo-Specific HKDF-SHA256 Info Strings** (differs from upstream Signal `"Whisper*"`):
  - X3DH (`0xFF * 32 || DH1 || DH2 || DH3 [|| DH4]`, salt `0x00 * 32`): `b"ZaloText"` -> `(rootKey[32], chainKey[32])`.
    - Initiator (Alice): `DH1 = ECDH(IK_A, SPK_B)`, `DH2 = ECDH(EK_A, IK_B)`, `DH3 = ECDH(EK_A, SPK_B)`, `DH4 = ECDH(EK_A, OPK_B)`.
    - Responder (Bob): `DH1 = ECDH(SPK_B, IK_A)`, `DH2 = ECDH(IK_B, EK_A)`, `DH3 = ECDH(SPK_B, EK_A)`, `DH4 = ECDH(OPK_B, EK_A)`.
  - DH ratchet step (`ECDH(ephemeral)`, salt `rootKey`): `b"ZaloRatchet"` -> `(newRootKey[32], chainKey[32])`.
  - Chain step: `messageKey = HMAC-SHA256(chainKey, [0x01])`, `nextChainKey = HMAC-SHA256(chainKey, [0x02])`.
  - Message keys (salt `0x00 * 32`): `b"ZaloMessageKeys"` -> `(cipherKey[32], macKey[32], iv32[32])`, AES-256-CBC + PKCS#7 using `iv = iv32[0..16]`.
- **Session Address & Self-Echo**:
  - Peer UID is `self_uin` when `uidFrom == "0"`, otherwise `uidFrom`. Device ID is `paramsExt.platformType` (`u8`).
  - Self-echoes where `uidFrom == "0" && platformType == WEB (1) && msgType != "chat.undo"` are skipped as duplicates; self-echoes from `MOBILE (0)` or `PC (2)` are decrypted via `(self_uin, platformType)`.

## Per-Type Field Extraction

- `webchat`: text content (or `title` + `params` for RTF), `quote.{msg, fromD, gOwnerId, attach}`, `mentions[].gUid`, `reference.data`.
- `chat.sticker`: `id`, `catId`, `type` decoded as 4-byte little-endian unsigned integer (`bufferToNumber`), optional `extInfo.params`, `reference.data`.
- `chat.photo`: `href` & `thumb` (replace `?e2esession=` key if E2EE upload URL, else replace field), `params`, `title`, `description`, `mentions[].gUid`, `reference.data`.
- `chat.file` / `share.file`: `href` & `thumb` (`updateBase64Key`), `params`, `title`, `description`, `type`, `reference.data`.
- `chat.video.msg` / `chat.video`: `href` & `thumb` (`updateBase64Key`), `params`, optional `title`, `reference.data`.
- `chat.voice`: `href` (`updateBase64Key`), `params`, `reference.data`.
- `chat.gif`: `href`, `params`, `title`, `thumb`, `description`, `type`, `reference.data`.
- `chat.location`: `description`, `params`, `title`, `reference.data`.
- `chat.doodle`: `href` (`updateBase64Key`), `params`, `reference.data`.
- `chat.recommended`:
  - `recommened.link`: `href`, `params`, `title`, `thumb` (or `updateBase64Key`), `description`, `type`, `mentions`, `reference.data`.
  - `recommened.vip` / `recommened.stickerset`: `title`, `thumb`, `href`, `description`, `reference.data`.
  - `recommened.user`: `title`, `thumb`, `description`, `href`, `reference.data`.

## E2EE Media Decryption

Media URLs carry `?e2esession=<base64>` and optional `&version=2`. Strip `e2esession` and `version=2` before sending the CDN HTTP GET.

- **Default (`LINEAR`)**: `raw = base64_decode(e2esession)`, `key = raw[0..32]`, `iv = raw[32..44]`, `tag = raw[44..60]`. Decrypt entire CDN body with AES-256-GCM (12-byte nonce, empty AAD, 16-byte detached tag).
- **`version=2` (`BLOCK_BY_BLOCK`)**: `raw = base64_decode(e2esession)`, `key = raw[0..32]`, `iv = raw[32..48]`, `blockSize = 4096`. For each complete 4096-byte block `0..floor(len/4096)`, decrypt with AES-256-CTR resetting the counter to `iv` at the start of every block; trailing bytes `< 4096` remain untouched.
