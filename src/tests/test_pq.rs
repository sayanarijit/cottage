use crate::recipients::Recipient;
use crate::rotate::{rotate, rotate_path};
use crate::{
    CatOptions, DecryptOptions, EncryptOptions, Identity, Project, RecipientData, VerifyOptions,
    cat, decrypt_file, decrypt_into_memory, encrypt_file, tee, verify_file,
};
use age::secrecy::{ExposeSecret, SecretSlice};
use std::fs::{self, File};

fn pq_pair() -> (Identity, RecipientData) {
    let sk = age::pq::Identity::generate();
    let pk = sk.to_public();
    let identity = Identity::PQ(sk);
    let recipient = RecipientData {
        recipient: Recipient::PQ(pk.clone()),
        raw: pk.to_string().into_bytes(),
        path: None,
    };
    (identity, recipient)
}

fn x25519_pair() -> (Identity, RecipientData) {
    let sk = age::x25519::Identity::generate();
    let pk = sk.to_public();
    let identity = Identity::X25519(sk);
    let recipient = RecipientData {
        recipient: Recipient::X25519(pk.clone()),
        raw: pk.to_string().into_bytes(),
        path: None,
    };
    (identity, recipient)
}

fn enc_opts(
    proj: &Project,
    recipients: Vec<RecipientData>,
    identities: Vec<Identity>,
    armor: bool,
) -> EncryptOptions {
    EncryptOptions {
        recipients,
        identities,
        identity_path: proj.identity_path().to_path_buf(),
        armor,
        skip_gitignore: true,
        skip_timestamps: true,
        skip_preview: true,
        force: false,
        dry_run: false,
    }
}

fn dec_opts(recipients: Vec<RecipientData>, identities: Vec<Identity>) -> DecryptOptions {
    DecryptOptions {
        identities,
        recipients,
        dry_run: false,
        skip_gitignore: true,
        skip_timestamps: true,
        skip_verify_encrypted: false,
        skip_verify_recipients: false,
    }
}

#[test]
fn test_pq_encrypt_and_decrypt_armored_and_binary() {
    for armor in [true, false] {
        let temp = assert_fs::TempDir::new().unwrap();
        let proj = Project::generate_test_project(temp.path());
        let (id, rcpt) = pq_pair();

        let secret_path = temp.path().join("secret.txt");
        let encrypted_path = proj.prefix().to_encrypted_path(&secret_path);
        fs::write(&secret_path, b"post-quantum secret\n").unwrap();

        let e_opts = enc_opts(&proj, vec![rcpt.clone()], vec![id.clone()], armor);
        let res = encrypt_file(proj.prefix(), &secret_path, &e_opts, None)
            .unwrap()
            .unwrap();
        assert_eq!(res.output.as_ref(), Some(&encrypted_path));
        assert!(encrypted_path.is_file());

        let encrypted_bytes = fs::read(&encrypted_path).unwrap();
        let encrypted_text = String::from_utf8_lossy(&encrypted_bytes);
        if armor {
            assert!(encrypted_text.starts_with("-----BEGIN AGE ENCRYPTED FILE-----"));
        } else {
            assert!(encrypted_text.starts_with("age-encryption.org/v1"));
        }

        // Verify with PQ recipient
        let verified = verify_file(
            proj.prefix(),
            &encrypted_path,
            &VerifyOptions {
                recipients: vec![rcpt.clone()],
                skip_verify_encrypted: false,
                skip_verify_recipients: false,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(verified.content, encrypted_bytes);

        // Remove cleartext and decrypt back to disk
        fs::remove_file(&secret_path).unwrap();
        let d_opts = dec_opts(vec![rcpt.clone()], vec![id.clone()]);
        decrypt_file(proj.prefix(), &encrypted_path, &d_opts)
            .unwrap()
            .unwrap();
        assert_eq!(fs::read(&secret_path).unwrap(), b"post-quantum secret\n");

        // Also decrypt into memory
        let mem = decrypt_into_memory(File::open(&encrypted_path).unwrap(), &d_opts).unwrap();
        assert_eq!(mem.expose_secret(), b"post-quantum secret\n");
    }
}

#[test]
fn test_pq_multiple_recipients() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let (pq_id1, pq_rcpt1) = pq_pair();
    let (pq_id2, pq_rcpt2) = pq_pair();
    let (other_pq_id, _) = pq_pair();

    let secret_path = temp.path().join("shared.env");
    let encrypted_path = proj.prefix().to_encrypted_path(&secret_path);
    fs::write(&secret_path, b"API_KEY=multi_pq\n").unwrap();

    let recipients = vec![pq_rcpt1, pq_rcpt2];
    let e_opts = enc_opts(&proj, recipients.clone(), vec![pq_id1.clone()], true);
    encrypt_file(proj.prefix(), &secret_path, &e_opts, None).unwrap();

    // First PQ identity can decrypt
    let mem1 = decrypt_into_memory(
        File::open(&encrypted_path).unwrap(),
        &dec_opts(recipients.clone(), vec![pq_id1]),
    )
    .unwrap();
    assert_eq!(mem1.expose_secret(), b"API_KEY=multi_pq\n");

    // Second PQ identity can decrypt
    let mem2 = decrypt_into_memory(
        File::open(&encrypted_path).unwrap(),
        &dec_opts(recipients.clone(), vec![pq_id2]),
    )
    .unwrap();
    assert_eq!(mem2.expose_secret(), b"API_KEY=multi_pq\n");

    // Unrelated PQ identity cannot decrypt
    let wrong_res = decrypt_into_memory(
        File::open(&encrypted_path).unwrap(),
        &dec_opts(recipients, vec![other_pq_id]),
    );
    assert!(wrong_res.is_err());
}

#[test]
fn test_pq_and_x25519_mixed_recipients_rejected() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let (pq_id, pq_rcpt) = pq_pair();
    let (_x_id, x_rcpt) = x25519_pair();

    let secret_path = temp.path().join("mixed.env");
    fs::write(&secret_path, b"API_KEY=mixed\n").unwrap();

    // age refuses to mix postquantum-labeled recipients with unlabeled X25519 recipients
    let e_opts = enc_opts(&proj, vec![pq_rcpt, x_rcpt], vec![pq_id], true);
    let err = encrypt_file(proj.prefix(), &secret_path, &e_opts, None).unwrap_err();
    assert!(err.to_string().contains("postquantum"));
}

#[test]
fn test_pq_tee_and_cat() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());
    let (id, rcpt) = pq_pair();

    let secret_path = temp.path().join("secret.txt");
    let e_opts = enc_opts(&proj, vec![rcpt], vec![id], true);

    tee(
        proj.prefix(),
        &secret_path,
        Some(SecretSlice::from(b"pq-stream-secret".to_vec())),
        &e_opts,
    )
    .unwrap();

    let c_opts = CatOptions {
        encrypt_options: e_opts,
        skip_verify_encrypted: false,
        skip_verify_recipients: false,
    };

    let mut out = vec![];
    cat(proj.prefix(), &secret_path, &c_opts, &mut out).unwrap();
    assert_eq!(out, b"pq-stream-secret");
}

#[test]
fn test_pq_rotate_from_x25519_and_between_pq_keys() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let (x_id, x_rcpt) = x25519_pair();
    let (pq_id1, pq_rcpt1) = pq_pair();
    let (pq_id2, pq_rcpt2) = pq_pair();

    let secret_path = temp.path().join("rotate.txt");
    let encrypted_path = proj.prefix().to_encrypted_path(&secret_path);
    fs::write(&secret_path, b"rotate-to-pq").unwrap();

    // 1. Encrypt with classic X25519
    encrypt_file(
        proj.prefix(),
        &secret_path,
        &enc_opts(&proj, vec![x_rcpt.clone()], vec![x_id.clone()], true),
        None,
    )
    .unwrap();
    fs::remove_file(&secret_path).unwrap();

    // 2. Rotate from X25519 to PQ recipient 1
    let r_opts = enc_opts(&proj, vec![pq_rcpt1.clone()], vec![x_id.clone()], true);
    rotate(proj.prefix(), &encrypted_path, &r_opts)
        .unwrap()
        .unwrap();

    // Old X25519 identity can no longer decrypt
    assert!(
        decrypt_into_memory(
            File::open(&encrypted_path).unwrap(),
            &dec_opts(vec![pq_rcpt1.clone()], vec![x_id]),
        )
        .is_err()
    );

    // New PQ identity 1 decrypts and verifies
    verify_file(
        proj.prefix(),
        &encrypted_path,
        &VerifyOptions {
            recipients: vec![pq_rcpt1.clone()],
            skip_verify_encrypted: false,
            skip_verify_recipients: false,
        },
    )
    .unwrap()
    .unwrap();
    let dec1 = decrypt_into_memory(
        File::open(&encrypted_path).unwrap(),
        &dec_opts(vec![pq_rcpt1], vec![pq_id1.clone()]),
    )
    .unwrap();
    assert_eq!(dec1.expose_secret(), b"rotate-to-pq");

    // 3. Rotate from PQ recipient 1 to PQ recipient 2 via rotate_path on directory
    let r_opts2 = enc_opts(&proj, vec![pq_rcpt2.clone()], vec![pq_id1.clone()], true);
    let results: Vec<_> = rotate_path(proj.prefix(), temp.path(), &r_opts2)
        .collect::<anyhow::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(results.len(), 1);

    // PQ identity 1 can no longer decrypt
    assert!(
        decrypt_into_memory(
            File::open(&encrypted_path).unwrap(),
            &dec_opts(vec![pq_rcpt2.clone()], vec![pq_id1]),
        )
        .is_err()
    );

    // PQ identity 2 decrypts
    let dec2 = decrypt_into_memory(
        File::open(&encrypted_path).unwrap(),
        &dec_opts(vec![pq_rcpt2], vec![pq_id2]),
    )
    .unwrap();
    assert_eq!(dec2.expose_secret(), b"rotate-to-pq");
}

#[test]
fn test_pq_verify_fails_on_recipient_mismatch() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let (pq_id1, pq_rcpt1) = pq_pair();
    let (_, pq_rcpt2) = pq_pair();

    let secret_path = temp.path().join("verify.txt");
    let encrypted_path = proj.prefix().to_encrypted_path(&secret_path);
    fs::write(&secret_path, b"verified-pq-data").unwrap();

    encrypt_file(
        proj.prefix(),
        &secret_path,
        &enc_opts(&proj, vec![pq_rcpt1], vec![pq_id1], true),
        None,
    )
    .unwrap();

    let err = verify_file(
        proj.prefix(),
        &encrypted_path,
        &VerifyOptions {
            recipients: vec![pq_rcpt2],
            skip_verify_encrypted: false,
            skip_verify_recipients: false,
        },
    )
    .err()
    .unwrap();
    assert!(err.to_string().contains("recipients mismatch"));
}
