use crate::Project;
use crate::recipients::{
    Recipient, RecipientData, filter_recipients_by_metadata, load_recipients,
    make_recipients_checksum_data, parse_recipient, parse_recipients_file,
};
use assert_fs::prelude::*;
use globset::Glob;

#[test]
fn test_parse_recipient_pq() {
    let sk = age::pq::Identity::generate();
    let pk_str = sk.to_public().to_string();
    assert!(pk_str.starts_with("age1pq1"));

    let parsed = parse_recipient(&pk_str).unwrap();
    assert!(matches!(parsed, Recipient::PQ(_)));
}

#[test]
fn test_parse_recipient_invalid_pq() {
    assert!(parse_recipient("age1pq1invalid").is_err());
}

#[test]
fn test_parse_recipients_file_pq_and_mixed() {
    let temp = assert_fs::TempDir::new().unwrap();
    let pq_sk = age::pq::Identity::generate();
    let x_sk = age::x25519::Identity::generate();
    let pq_pk = pq_sk.to_public().to_string();
    let x_pk = x_sk.to_public().to_string();

    let file = temp.child("recipients");
    file.write_str(&format!(
        "# Post-quantum recipient\n  {pq_pk}  \n\n# Classic recipient\n{x_pk}\n"
    ))
    .unwrap();

    let recipients: Vec<RecipientData> =
        parse_recipients_file(file.path().to_path_buf(), temp.path())
            .unwrap()
            .collect();
    assert_eq!(recipients.len(), 2);
    assert!(matches!(recipients[0].recipient, Recipient::PQ(_)));
    assert_eq!(recipients[0].raw, pq_pk.as_bytes());
    assert!(matches!(recipients[1].recipient, Recipient::X25519(_)));
    assert_eq!(recipients[1].raw, x_pk.as_bytes());
}

#[test]
fn test_load_and_filter_pq_recipients() {
    let temp = assert_fs::TempDir::new().unwrap();
    let proj = Project::generate_test_project(temp.path());

    let pq_alice = age::pq::Identity::generate().to_public().to_string();
    let pq_bob = age::pq::Identity::generate().to_public().to_string();

    std::fs::create_dir_all(proj.recipients_path()).unwrap();
    std::fs::write(proj.recipients_path().join("alice"), &pq_alice).unwrap();
    std::fs::write(proj.recipients_path().join("bob"), &pq_bob).unwrap();

    let loaded: Vec<RecipientData> = load_recipients(&proj, vec![], None).collect();
    assert_eq!(loaded.len(), 2);
    assert!(
        loaded
            .iter()
            .all(|r| matches!(r.recipient, Recipient::PQ(_)))
    );

    let allow = [Glob::new("alice").unwrap()];
    let allowed: Vec<RecipientData> = filter_recipients_by_metadata(&loaded, Some(&allow), None)
        .unwrap()
        .collect();
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].raw, pq_alice.as_bytes());

    let deny = [Glob::new("alice").unwrap()];
    let remaining: Vec<RecipientData> = filter_recipients_by_metadata(&loaded, None, Some(&deny))
        .unwrap()
        .collect();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].raw, pq_bob.as_bytes());

    let checksum_data = make_recipients_checksum_data(&loaded);
    assert_eq!(
        checksum_data,
        format!("{pq_alice}\n{pq_bob}\n").into_bytes()
    );
}
