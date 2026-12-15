// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "test-keys")]

use aethermail_security::{DatabaseKey, STORAGE_KEY_ID_FILE_NAME, StorageKeyId};

const FIXED_KEY_TEXT: &str = "v1:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const FIXED_KEY_ID_TEXT: &str = "v1:000102030405060708090a0b0c0d0e0f";

#[test]
fn public_key_contract_works_with_test_keys_feature() {
    let bytes: [u8; 32] = std::array::from_fn(|index| index as u8);
    let key = DatabaseKey::from_fixed_bytes_for_tests(bytes);
    let encoded = key.encode();

    assert_eq!(encoded.expose(), FIXED_KEY_TEXT);

    let decoded = DatabaseKey::decode(&encoded).expect("decode fixed key");
    assert_eq!(decoded.expose_for_storage(), &bytes);

    let key_id = StorageKeyId::decode(FIXED_KEY_ID_TEXT).expect("decode fixed key id");
    assert_eq!(
        key_id.secret_id().as_str(),
        "storage.sqlite.000102030405060708090a0b0c0d0e0f.key"
    );
    assert_eq!(STORAGE_KEY_ID_FILE_NAME, "storage.key-id");
}
