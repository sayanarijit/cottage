use crate::Project;
use crate::identity::{
    Identity, load_identities, parse_identities_dir, parse_identities_path, parse_identity_file,
    parse_identity_str,
};
use age::secrecy::ExposeSecret;
use assert_fs::prelude::*;

const TEST_SSH_KEY: &str = "\
-----BEGIN OPENSSH PRIVATE KEY-----
b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW
QyNTUxOQAAACDH4c8b/sHwtUshZ21j3Zg3F4U6pG6VlM3gN4m4u0b7tQAAAIj22S969tkv
egAAAAtzc2gtZWQyNTUxOQAAACDH4c8b/sHwtUshZ21j3Zg3F4U6pG6VlM3gN4m4u0b7tQ
AAAED30fN0Ff15k49cuhL6+6dO4U6pG6VlM3gN4m4u0b7tQcfhzxv+wfC1SyFnbWPdmDcX
hTqkbpcUzeA3ibi7Rvu1AAAAEHRlc3RAZXhhbXBsZS5jb20BAgME
-----END OPENSSH PRIVATE KEY-----";

#[test]
fn test_parse_identity_file_single_age() {
    let temp = assert_fs::TempDir::new().unwrap();
    let file = temp.child("identity");
    let sk = age::x25519::Identity::generate();
    file.write_str(sk.to_string().expose_secret()).unwrap();

    let mut identities = parse_identity_file(file.path()).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::X25519(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_file_multiple_age() {
    let temp = assert_fs::TempDir::new().unwrap();
    let file = temp.child("identity");
    let sk1 = age::x25519::Identity::generate();
    let sk2 = age::x25519::Identity::generate();
    let content = format!(
        "{}\n{}",
        sk1.to_string().expose_secret(),
        sk2.to_string().expose_secret()
    );
    file.write_str(&content).unwrap();

    let mut identities = parse_identity_file(file.path()).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::X25519(_)));
    let second = identities.next().unwrap();
    assert!(matches!(second, Identity::X25519(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_file_age_with_comments_and_whitespace() {
    let temp = assert_fs::TempDir::new().unwrap();
    let file = temp.child("identity");
    let sk1 = age::x25519::Identity::generate();
    let sk2 = age::x25519::Identity::generate();
    let content = format!(
        "\n  \n# Comment 1\n   {}   \n\n# Comment 2\n{}",
        sk1.to_string().expose_secret(),
        sk2.to_string().expose_secret()
    );
    file.write_str(&content).unwrap();

    let mut identities = parse_identity_file(file.path()).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::X25519(_)));
    let second = identities.next().unwrap();
    assert!(matches!(second, Identity::X25519(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_file_ssh() {
    let temp = assert_fs::TempDir::new().unwrap();
    let file = temp.child("identity");
    file.write_str(TEST_SSH_KEY).unwrap();

    let mut identities = parse_identity_file(file.path()).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::Ssh(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_str_single_age() {
    let sk = age::x25519::Identity::generate();
    let key_str = sk.to_string().expose_secret().to_string();

    let mut identities = parse_identity_str(&key_str).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::X25519(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_str_multiple_age() {
    let sk1 = age::x25519::Identity::generate();
    let sk2 = age::x25519::Identity::generate();
    let content = format!(
        "# First key\n{}\n\n# Second key\n  {}  \n",
        sk1.to_string().expose_secret(),
        sk2.to_string().expose_secret()
    );

    let mut identities = parse_identity_str(&content).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::X25519(_)));
    let second = identities.next().unwrap();
    assert!(matches!(second, Identity::X25519(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_str_ssh() {
    let mut identities = parse_identity_str(TEST_SSH_KEY).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::Ssh(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identities_dir() {
    let temp = assert_fs::TempDir::new().unwrap();
    let sk1 = age::x25519::Identity::generate();
    let sk2 = age::x25519::Identity::generate();
    let sk3 = age::x25519::Identity::generate();

    // File 1: one age key
    temp.child("key1")
        .write_str(sk1.to_string().expose_secret())
        .unwrap();

    // File 2: two age keys
    let content_2 = format!(
        "{}\n{}",
        sk2.to_string().expose_secret(),
        sk3.to_string().expose_secret()
    );
    temp.child("key2").write_str(&content_2).unwrap();

    // File 3: pub file (should be ignored)
    temp.child("key1.pub")
        .write_str("ssh-ed25519 AAAAC3Nza...")
        .unwrap();

    // Nested directory with a key
    let sub = temp.child("subdir");
    std::fs::create_dir_all(sub.path()).unwrap();
    let sk4 = age::x25519::Identity::generate();
    sub.child("key3")
        .write_str(sk4.to_string().expose_secret())
        .unwrap();

    let identities: Vec<Identity> = parse_identities_dir(temp.path()).collect();
    assert_eq!(identities.len(), 4);
    for id in identities {
        assert!(matches!(id, Identity::X25519(_)));
    }
}

#[test]
fn test_parse_identities_path() {
    let temp = assert_fs::TempDir::new().unwrap();
    let sk = age::x25519::Identity::generate();
    let file = temp.child("key");
    file.write_str(sk.to_string().expose_secret()).unwrap();

    // Test with existing file path
    let mut identities_file = parse_identities_path(file.path()).unwrap();
    assert!(matches!(
        identities_file.next().unwrap(),
        Identity::X25519(_)
    ));
    assert!(identities_file.next().is_none());

    // Test with existing directory path
    let mut identities_dir = parse_identities_path(temp.path()).unwrap();
    assert!(matches!(
        identities_dir.next().unwrap(),
        Identity::X25519(_)
    ));
    assert!(identities_dir.next().is_none());

    // Test with non-existent path
    let identities_none = parse_identities_path(&temp.path().join("non-existent"));
    assert!(identities_none.is_none());
}

#[test]
fn test_load_identities_explicit() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let sk1 = age::x25519::Identity::generate();
    let sk2 = age::x25519::Identity::generate();
    let file1 = temp.child("key1");
    let file2 = temp.child("key2");
    file1.write_str(sk1.to_string().expose_secret()).unwrap();
    file2.write_str(sk2.to_string().expose_secret()).unwrap();

    let paths = vec![
        file1.path().to_str().unwrap().to_string(),
        file2.path().to_str().unwrap().to_string(),
    ];
    let identities: Vec<Identity> = load_identities(&proj, paths).collect();
    assert_eq!(identities.len(), 2);
}

#[test]
fn test_load_identities_string_age() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let sk = age::x25519::Identity::generate();
    let key_str = sk.to_string().expose_secret().to_string();

    let identities: Vec<Identity> = load_identities(&proj, vec![key_str]).collect();
    assert_eq!(identities.len(), 1);
    assert!(matches!(identities[0], Identity::X25519(_)));
}

#[test]
fn test_load_identities_string_ssh() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let identities: Vec<Identity> =
        load_identities(&proj, vec![TEST_SSH_KEY.to_string()]).collect();
    assert_eq!(identities.len(), 1);
    assert!(matches!(identities[0], Identity::Ssh(_)));
}

#[test]
fn test_load_identities_mixed() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let sk1 = age::x25519::Identity::generate();
    let file1 = temp.child("key1");
    file1.write_str(sk1.to_string().expose_secret()).unwrap();

    let sk2 = age::x25519::Identity::generate();
    let key_str2 = sk2.to_string().expose_secret().to_string();

    let items = vec![
        file1.path().to_str().unwrap().to_string(),
        key_str2,
        TEST_SSH_KEY.to_string(),
    ];

    let identities: Vec<Identity> = load_identities(&proj, items).collect();
    assert_eq!(identities.len(), 3);
}

#[test]
fn test_load_identities_invalid_string() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let items = vec!["invalid-key-or-path".to_string()];
    let identities: Vec<Identity> = load_identities(&proj, items).collect();
    assert_eq!(identities.len(), 0);
}

#[test]
fn test_load_identities_default_project_dir() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    // Write identity file in project_identity_dir
    let proj_id_dir = proj.project_identity_dir();
    std::fs::create_dir_all(proj_id_dir).unwrap();
    let sk = age::x25519::Identity::generate();
    std::fs::write(
        proj_id_dir.join("1234567890.key"),
        sk.to_string().expose_secret(),
    )
    .unwrap();

    let identities: Vec<Identity> = load_identities(&proj, vec![]).collect();
    assert_eq!(identities.len(), 1);
    assert!(matches!(identities[0], Identity::X25519(_)));
}

#[test]
fn test_load_identities_fallback_parent_dir() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    // project_identity_dir is NOT created.
    // Instead, create parent dir (global_identity_path) with a key and a key in another subdir
    let global_id_dir = proj.global_identity_path();
    let other_dir = global_id_dir.join("other_project");
    std::fs::create_dir_all(&other_dir).unwrap();

    let sk1 = age::x25519::Identity::generate();
    let sk2 = age::x25519::Identity::generate();
    std::fs::write(
        global_id_dir.join("root.key"),
        sk1.to_string().expose_secret(),
    )
    .unwrap();
    std::fs::write(other_dir.join("other.key"), sk2.to_string().expose_secret()).unwrap();

    let identities: Vec<Identity> = load_identities(&proj, vec![]).collect();
    assert_eq!(identities.len(), 2);
    for id in identities {
        assert!(matches!(id, Identity::X25519(_)));
    }
}

#[test]
fn test_load_identities_fallback_ssh_dir() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    // Neither project_identity_dir nor global_identity_path is created.
    // Create ssh_dir with a key
    let ssh_dir = proj.ssh_dir();
    std::fs::create_dir_all(ssh_dir).unwrap();
    std::fs::write(ssh_dir.join("id_ed25519"), TEST_SSH_KEY).unwrap();

    let identities: Vec<Identity> = load_identities(&proj, vec![]).collect();
    assert_eq!(identities.len(), 1);
    assert!(matches!(identities[0], Identity::Ssh(_)));
}

#[test]
fn test_load_identities_none() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let identities: Vec<Identity> = load_identities(&proj, vec![]).collect();
    assert_eq!(identities.len(), 0);
}

#[test]
fn test_parse_identity_file_single_pq() {
    let temp = assert_fs::TempDir::new().unwrap();
    let file = temp.child("pq_identity");
    let sk = age::pq::Identity::generate();
    file.write_str(sk.to_string().expose_secret()).unwrap();

    let mut identities = parse_identity_file(file.path()).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::PQ(_)));
    assert_eq!(format!("{first:?}"), "PQ(*****)");
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_file_multiple_pq_with_comments_and_whitespace() {
    let temp = assert_fs::TempDir::new().unwrap();
    let file = temp.child("pq_identities");
    let sk1 = age::pq::Identity::generate();
    let sk2 = age::pq::Identity::generate();
    let content = format!(
        "\n  \n# PQ Comment 1\n   {}   \n\n# PQ Comment 2\n{}",
        sk1.to_string().expose_secret(),
        sk2.to_string().expose_secret()
    );
    file.write_str(&content).unwrap();

    let mut identities = parse_identity_file(file.path()).unwrap();
    let first = identities.next().unwrap();
    assert!(matches!(first, Identity::PQ(_)));
    let second = identities.next().unwrap();
    assert!(matches!(second, Identity::PQ(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_str_single_and_multiple_pq() {
    let sk1 = age::pq::Identity::generate();
    let key_str = sk1.to_string().expose_secret().to_string();

    let mut identities = parse_identity_str(&key_str).unwrap();
    assert!(matches!(identities.next().unwrap(), Identity::PQ(_)));
    assert!(identities.next().is_none());

    let sk2 = age::pq::Identity::generate();
    let multi = format!(
        "# First PQ key\n{}\n\n# Second PQ key\n  {}  \n",
        sk1.to_string().expose_secret(),
        sk2.to_string().expose_secret()
    );
    let mut identities = parse_identity_str(&multi).unwrap();
    assert!(matches!(identities.next().unwrap(), Identity::PQ(_)));
    assert!(matches!(identities.next().unwrap(), Identity::PQ(_)));
    assert!(identities.next().is_none());
}

#[test]
fn test_parse_identity_str_invalid_pq() {
    let res = parse_identity_str("AGE-SECRET-KEY-PQ-1INVALIDKEY");
    assert!(res.is_err());
}

#[test]
fn test_parse_identities_dir_pq_and_mixed() {
    let temp = assert_fs::TempDir::new().unwrap();
    let pq1 = age::pq::Identity::generate();
    let pq2 = age::pq::Identity::generate();
    let x1 = age::x25519::Identity::generate();

    temp.child("pq1.key")
        .write_str(pq1.to_string().expose_secret())
        .unwrap();
    temp.child("x1.key")
        .write_str(x1.to_string().expose_secret())
        .unwrap();

    let sub = temp.child("subdir");
    std::fs::create_dir_all(sub.path()).unwrap();
    sub.child("pq2.key")
        .write_str(pq2.to_string().expose_secret())
        .unwrap();

    let identities: Vec<Identity> = parse_identities_dir(temp.path()).collect();
    assert_eq!(identities.len(), 3);
    assert_eq!(
        identities
            .iter()
            .filter(|id| matches!(id, Identity::PQ(_)))
            .count(),
        2
    );
    assert_eq!(
        identities
            .iter()
            .filter(|id| matches!(id, Identity::X25519(_)))
            .count(),
        1
    );
}

#[test]
fn test_load_identities_pq_string_file_and_default_dir() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let pq_str_sk = age::pq::Identity::generate();
    let pq_str = pq_str_sk.to_string().expose_secret().to_string();

    let pq_file_sk = age::pq::Identity::generate();
    let pq_file = temp.child("pq_file.key");
    pq_file
        .write_str(pq_file_sk.to_string().expose_secret())
        .unwrap();

    let x_sk = age::x25519::Identity::generate();
    let x_str = x_sk.to_string().expose_secret().to_string();

    let identities: Vec<Identity> = load_identities(
        &proj,
        vec![
            pq_file.path().to_str().unwrap().to_string(),
            pq_str,
            x_str,
            TEST_SSH_KEY.to_string(),
        ],
    )
    .collect();
    assert_eq!(identities.len(), 4);
    assert_eq!(
        identities
            .iter()
            .filter(|id| matches!(id, Identity::PQ(_)))
            .count(),
        2
    );

    // Default project identity directory with PQ key
    let proj_id_dir = proj.project_identity_dir();
    std::fs::create_dir_all(proj_id_dir).unwrap();
    let default_pq = age::pq::Identity::generate();
    std::fs::write(
        proj_id_dir.join("pq.key"),
        default_pq.to_string().expose_secret(),
    )
    .unwrap();

    let default_ids: Vec<Identity> = load_identities(&proj, vec![]).collect();
    assert_eq!(default_ids.len(), 1);
    assert!(matches!(default_ids[0], Identity::PQ(_)));
}
