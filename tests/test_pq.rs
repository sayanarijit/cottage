use age::secrecy::ExposeSecret;
use assert_fs::prelude::*;
use std::process::Command;

fn setup_pq_project(dir: &assert_fs::TempDir) -> (String, String) {
    let sk = age::pq::Identity::generate();
    let pk_str = sk.to_public().to_string();
    let sk_str = sk.to_string().expose_secret().to_string();

    let recipients_dir = dir.path().join(".cottage/recipients");
    std::fs::create_dir_all(&recipients_dir).unwrap();
    std::fs::write(recipients_dir.join("alice"), &pk_str).unwrap();

    let dirname = dir.path().file_name().unwrap().to_string_lossy();
    let identity_dir = dir.path().join(".config/cottage/identity").join(&*dirname);
    std::fs::create_dir_all(&identity_dir).unwrap();
    std::fs::write(identity_dir.join("pq.key"), &sk_str).unwrap();

    (pk_str, sk_str)
}

#[test]
fn test_pq_cli_encrypt_verify_cat_decrypt_run_diff() {
    let temp = assert_fs::TempDir::new().unwrap();
    let bin_path = env!("CARGO_BIN_EXE_ctg");
    let (_pk_str, _sk_str) = setup_pq_project(&temp);

    temp.child("secret.txt")
        .write_str("pq original secret\n")
        .unwrap();

    // Encrypt
    let enc_out = Command::new(bin_path)
        .arg("encrypt")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        enc_out.status.success(),
        "encrypt failed: {}",
        String::from_utf8_lossy(&enc_out.stderr)
    );
    assert!(temp.path().join("secret.txt.cott.age").is_file());
    assert!(temp.path().join("secret.txt.cott.toml").is_file());

    // Verify
    let verify_out = Command::new(bin_path)
        .arg("verify")
        .arg("secret.txt.cott.age")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        verify_out.status.success(),
        "verify failed: {}",
        String::from_utf8_lossy(&verify_out.stderr)
    );

    // Delete cleartext
    std::fs::remove_file(temp.path().join("secret.txt")).unwrap();

    // Cat
    let cat_out = Command::new(bin_path)
        .arg("cat")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        cat_out.status.success(),
        "cat failed: {}",
        String::from_utf8_lossy(&cat_out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&cat_out.stdout),
        "pq original secret\n"
    );

    // Run
    let run_out = Command::new(bin_path)
        .arg("run")
        .arg("cat")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    assert!(String::from_utf8_lossy(&run_out.stdout).contains("pq original secret"));
    assert!(!temp.path().join("secret.txt").exists());

    // Decrypt
    let dec_out = Command::new(bin_path)
        .arg("decrypt")
        .arg("secret.txt.cott.age")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        dec_out.status.success(),
        "decrypt failed: {}",
        String::from_utf8_lossy(&dec_out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(temp.path().join("secret.txt")).unwrap(),
        "pq original secret\n"
    );

    // Modify cleartext and check diff
    std::thread::sleep(std::time::Duration::from_millis(20));
    temp.child("secret.txt")
        .write_str("pq modified secret\n")
        .unwrap();

    let diff_out = Command::new(bin_path)
        .arg("diff")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        diff_out.status.success(),
        "diff failed: {}",
        String::from_utf8_lossy(&diff_out.stderr)
    );
    let diff_stdout = String::from_utf8_lossy(&diff_out.stdout);
    assert!(diff_stdout.contains("-pq original secret"));
    assert!(diff_stdout.contains("+pq modified secret"));
}

#[test]
fn test_pq_cli_identity_flag_and_env() {
    let temp = assert_fs::TempDir::new().unwrap();
    let bin_path = env!("CARGO_BIN_EXE_ctg");

    let sk = age::pq::Identity::generate();
    let pk_str = sk.to_public().to_string();
    let sk_str = sk.to_string().expose_secret().to_string();

    let recipients_dir = temp.path().join(".cottage/recipients");
    std::fs::create_dir_all(&recipients_dir).unwrap();
    std::fs::write(recipients_dir.join("alice"), &pk_str).unwrap();

    temp.child("secret.txt")
        .write_str("pq flag and env")
        .unwrap();

    let enc_out = Command::new(bin_path)
        .arg("encrypt")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        enc_out.status.success(),
        "encrypt failed: {}",
        String::from_utf8_lossy(&enc_out.stderr)
    );
    std::fs::remove_file(temp.path().join("secret.txt")).unwrap();

    // Without identity, decrypt must fail
    let dec_fail = Command::new(bin_path)
        .arg("decrypt")
        .arg("secret.txt.cott.age")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!dec_fail.status.success());

    // Decrypt with -i <AGE-SECRET-KEY-PQ-1...>
    let dec_flag = Command::new(bin_path)
        .arg("decrypt")
        .arg("secret.txt.cott.age")
        .arg("-i")
        .arg(&sk_str)
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        dec_flag.status.success(),
        "decrypt -i failed: {}",
        String::from_utf8_lossy(&dec_flag.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(temp.path().join("secret.txt")).unwrap(),
        "pq flag and env"
    );

    // Delete and decrypt with COTTAGE_IDENTITY
    std::fs::remove_file(temp.path().join("secret.txt")).unwrap();
    let dec_env = Command::new(bin_path)
        .arg("decrypt")
        .arg("secret.txt.cott.age")
        .env("HOME", temp.path())
        .env("COTTAGE_IDENTITY", &sk_str)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        dec_env.status.success(),
        "decrypt with COTTAGE_IDENTITY failed: {}",
        String::from_utf8_lossy(&dec_env.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(temp.path().join("secret.txt")).unwrap(),
        "pq flag and env"
    );
}

#[test]
fn test_pq_cli_rotate_from_x25519_to_pq() {
    let temp = assert_fs::TempDir::new().unwrap();
    let bin_path = env!("CARGO_BIN_EXE_ctg");

    // 1. Init with default X25519 key
    let init_status = Command::new(bin_path)
        .arg("init")
        .env("HOME", temp.path())
        .env("USER", "alice")
        .current_dir(temp.path())
        .status()
        .unwrap();
    assert!(init_status.success());

    temp.child("secret.txt")
        .write_str("migrated to pq")
        .unwrap();
    let enc_status = Command::new(bin_path)
        .arg("encrypt")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .status()
        .unwrap();
    assert!(enc_status.success());
    std::fs::remove_file(temp.path().join("secret.txt")).unwrap();

    // 2. Replace recipient with a PQ recipient
    let pq_sk = age::pq::Identity::generate();
    let pq_pk_str = pq_sk.to_public().to_string();
    let pq_sk_str = pq_sk.to_string().expose_secret().to_string();
    std::fs::write(temp.path().join(".cottage/recipients/alice"), &pq_pk_str).unwrap();

    // 3. Rotate using existing X25519 identity to re-encrypt for the PQ recipient
    let rotate_out = Command::new(bin_path)
        .arg("rotate")
        .arg("secret.txt.cott.age")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        rotate_out.status.success(),
        "rotate failed: {}",
        String::from_utf8_lossy(&rotate_out.stderr)
    );
    assert!(!temp.path().join("secret.txt").exists());

    // 4. Old X25519 identity can no longer decrypt
    let old_dec = Command::new(bin_path)
        .arg("decrypt")
        .arg("secret.txt.cott.age")
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!old_dec.status.success());

    // 5. New PQ identity decrypts
    let new_dec = Command::new(bin_path)
        .arg("decrypt")
        .arg("secret.txt.cott.age")
        .arg("-i")
        .arg(&pq_sk_str)
        .env("HOME", temp.path())
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        new_dec.status.success(),
        "decrypt with PQ key failed: {}",
        String::from_utf8_lossy(&new_dec.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(temp.path().join("secret.txt")).unwrap(),
        "migrated to pq"
    );
}

#[test]
#[allow(deprecated)]
fn test_non_pq_warning_and_migration_flow() {
    let temp = assert_fs::TempDir::new().unwrap();
    let bin_path = env!("CARGO_BIN_EXE_ctg");

    // Set up a legacy X25519 project
    let old_sk = age::x25519::Identity::generate();
    let old_pk_str = old_sk.to_public().to_string();
    let old_sk_str = old_sk.to_string().expose_secret().to_string();

    let recipients_dir = temp.path().join(".cottage/recipients");
    std::fs::create_dir_all(&recipients_dir).unwrap();
    let alice_recipient_path = recipients_dir.join("alice");
    std::fs::write(&alice_recipient_path, &old_pk_str).unwrap();

    let dirname = temp.path().file_name().unwrap().to_string_lossy();
    let identity_dir = temp.path().join(".config/cottage/identity").join(&*dirname);
    std::fs::create_dir_all(&identity_dir).unwrap();
    std::fs::write(identity_dir.join("old.key"), &old_sk_str).unwrap();

    temp.child("secret.txt").write_str("legacy secret").unwrap();

    // Encrypting with non-PQ key warns and instructs migration steps
    let enc_out = Command::new(bin_path)
        .arg("encrypt")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .env("USER", "alice")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        enc_out.status.success(),
        "encrypt failed: {}",
        String::from_utf8_lossy(&enc_out.stderr)
    );
    let enc_stderr = String::from_utf8_lossy(&enc_out.stderr);
    assert!(enc_stderr.contains("ctg keygen --append"));
    assert!(enc_stderr.contains("remove the old key"));
    assert!(enc_stderr.contains("ctg rotate"));
    assert_eq!(enc_stderr.matches("ctg keygen --append").count(), 1);

    std::fs::remove_file(temp.path().join("secret.txt")).unwrap();

    // Step 1: ctg keygen --append
    let keygen_out = Command::new(bin_path)
        .arg("keygen")
        .arg("--append")
        .env("HOME", temp.path())
        .env("USER", "alice")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        keygen_out.status.success(),
        "keygen --append failed: {}",
        String::from_utf8_lossy(&keygen_out.stderr)
    );

    // Step 2: remove the old key from the recipient file, keeping only the new PQ key
    let recipient_lines: Vec<String> = std::fs::read_to_string(&alice_recipient_path)
        .unwrap()
        .lines()
        .map(|l| l.to_string())
        .collect();
    assert_eq!(recipient_lines.len(), 2);
    assert!(recipient_lines[1].starts_with("age1pq1"));
    std::fs::write(&alice_recipient_path, format!("{}\n", recipient_lines[1])).unwrap();

    // Step 3: ctg rotate
    let rotate_out = Command::new(bin_path)
        .arg("rotate")
        .env("HOME", temp.path())
        .env("USER", "alice")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        rotate_out.status.success(),
        "rotate failed: {}",
        String::from_utf8_lossy(&rotate_out.stderr)
    );
    assert!(!String::from_utf8_lossy(&rotate_out.stderr).contains("ctg keygen --append"));

    // Subsequent verify and cat have no non-PQ warning
    let verify_out = Command::new(bin_path)
        .arg("verify")
        .env("HOME", temp.path())
        .env("USER", "alice")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(verify_out.status.success());
    assert!(!String::from_utf8_lossy(&verify_out.stderr).contains("ctg keygen --append"));

    let cat_out = Command::new(bin_path)
        .arg("cat")
        .arg("secret.txt")
        .env("HOME", temp.path())
        .env("USER", "alice")
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(cat_out.status.success());
    assert_eq!(String::from_utf8_lossy(&cat_out.stdout), "legacy secret");
    assert!(!String::from_utf8_lossy(&cat_out.stderr).contains("ctg keygen --append"));
}
