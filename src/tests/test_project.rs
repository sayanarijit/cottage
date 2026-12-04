use crate::*;
use std::path::PathBuf;

#[test]
fn test_get_root() {
    let root = assert_fs::TempDir::new().unwrap();
    let subdir = root.path().join("subdir");

    std::fs::create_dir_all(subdir.join(".cottage")).unwrap();

    assert_eq!(
        get_root(&subdir.join("foo/bar"), ".cottage/"),
        Some(subdir.clone())
    );
    assert_eq!(get_root(&subdir.join("foo/bar"), ".git/"), None);
}

#[test]
fn test_to_encrypted_path() {
    let path = PathBuf::from("secret.txt");
    let encrypted_path = PathPrefix::default().to_encrypted_path(&path);
    assert_eq!(encrypted_path, PathBuf::from("secret.txt.cott.age"));

    let dotenvpath = PathBuf::from(".env");
    let encrypted_dotenv_path = PathPrefix::default().to_encrypted_path(&dotenvpath);
    assert_eq!(encrypted_dotenv_path, PathBuf::from(".env.cott.age"));
}

#[test]
fn test_is_encrypted_path() {
    assert!(is_encrypted_path(&PathBuf::from("secret.txt.cott.age")));
    assert!(!is_encrypted_path(&PathBuf::from("secret.txt")));
}

#[test]
fn test_to_decrypted_path() {
    let encrypted_path = PathBuf::from("secret.txt.cott.age");
    let decrypted_path = PathPrefix::default().to_decrypted_path(&encrypted_path);
    assert_eq!(decrypted_path, Some(PathBuf::from("secret.txt")));

    let non_encrypted_path = PathBuf::from("secret.txt");
    assert_eq!(
        PathPrefix::default().to_decrypted_path(&non_encrypted_path),
        None
    );

    let dotenv_encrypted_path = PathBuf::from(".env.cott.age");
    let decrypted_dotenv_path = PathPrefix::default().to_decrypted_path(&dotenv_encrypted_path);
    assert_eq!(decrypted_dotenv_path, Some(PathBuf::from(".env")));

    let double_extension_path = PathBuf::from("archive.tar.gz.cott.age");
    let decrypted_double_extension_path =
        PathPrefix::default().to_decrypted_path(&double_extension_path);
    assert_eq!(
        decrypted_double_extension_path,
        Some(PathBuf::from("archive.tar.gz"))
    );

    let double_encrypted_path = PathBuf::from("secret.txt.cott.age.cott.age");
    let decrypted_double_encrypted_path =
        PathPrefix::default().to_decrypted_path(&double_encrypted_path);
    assert_eq!(
        decrypted_double_encrypted_path,
        Some(PathBuf::from("secret.txt.cott.age"))
    );
}

#[test]
fn test_add_to_gitignore() {
    let parent_dir = assert_fs::TempDir::new().unwrap();
    let git_dir = parent_dir.path().join(".git");
    std::fs::create_dir_all(&git_dir).unwrap();

    let subdir = parent_dir.path().join("subdir");
    std::fs::create_dir_all(&subdir).unwrap();

    let parent_gitignore = parent_dir.path().join(".gitignore");
    let subdir_gitignore = subdir.join(".gitignore");

    assert!(!parent_gitignore.exists());
    assert!(!subdir_gitignore.exists());

    let parent_secret = parent_dir.path().join("secret.txt");
    std::fs::write(&parent_secret, "secret").unwrap();

    let subdir_secret = subdir.join("subsecret.txt");
    std::fs::write(&subdir_secret, "subsecret").unwrap();

    // Test adding to parent .gitignore
    let added_path = append_to_gitignore_if_absent(&PathPrefix::default(), &parent_secret, false)
        .unwrap()
        .unwrap();
    assert_eq!(added_path, parent_gitignore);

    let parent_content = std::fs::read_to_string(&parent_gitignore).unwrap();
    assert!(parent_content.contains("/secret.txt"));

    // Test adding to parent .gitignore when subdir .gitignore doesn't exist
    let added_subpath =
        append_to_gitignore_if_absent(&PathPrefix::default(), &subdir_secret, false)
            .unwrap()
            .unwrap();
    assert_eq!(added_subpath, parent_gitignore);

    let parent_content = std::fs::read_to_string(&parent_gitignore).unwrap();
    assert!(parent_content.contains("/subdir/subsecret.txt"));

    // Test adding to subdir .gitignore
    std::fs::write(&subdir_gitignore, "").unwrap();
    let added_subpath_to_subdir =
        append_to_gitignore_if_absent(&PathPrefix::default(), &subdir_secret, false).unwrap();

    assert_eq!(added_subpath_to_subdir, Some(subdir_gitignore.clone()));

    let subdir_content = std::fs::read_to_string(&subdir_gitignore).unwrap();
    assert!(subdir_content.contains("/subsecret.txt"));

    // Check duplicates are not added
    let duplicate_parent_add =
        append_to_gitignore_if_absent(&PathPrefix::default(), &parent_secret, false).unwrap();
    let duplicate_subdir_add =
        append_to_gitignore_if_absent(&PathPrefix::default(), &subdir_secret, false).unwrap();
    let updated_parent_content = std::fs::read_to_string(&parent_gitignore).unwrap();
    let updated_subdir_content = std::fs::read_to_string(&subdir_gitignore).unwrap();

    assert_eq!(duplicate_parent_add, None);
    assert_eq!(duplicate_subdir_add, None);

    assert_eq!(parent_content, updated_parent_content);
    assert_eq!(subdir_content, updated_subdir_content);
}

#[test]
fn test_add_line_if_absent() {
    let temp_file = assert_fs::NamedTempFile::new("test.txt").unwrap();
    let path = temp_file.path();

    // Test adding a line to an empty file
    append_line_if_absent(path, "line1", false).unwrap();
    let content = std::fs::read_to_string(path).unwrap();
    assert_eq!(content, "line1\n");

    // Test adding the same line again (should not be added)
    append_line_if_absent(path, "line1", false).unwrap();
    let content = std::fs::read_to_string(path).unwrap();
    assert_eq!(content, "line1\n");

    // Test adding a different line
    append_line_if_absent(path, "line2", false).unwrap();
    let content = std::fs::read_to_string(path).unwrap();
    assert_eq!(content, "line1\nline2\n");

    // Test newline is added if file doesn't end with newline
    std::fs::write(path, "line1").unwrap();
    append_line_if_absent(path, "line2", false).unwrap();
    let content = std::fs::read_to_string(path).unwrap();
    assert_eq!(content, "line1\nline2\n");
}

#[test]
fn test_project_clean() -> anyhow::Result<()> {
    let root = assert_fs::TempDir::new()?;
    std::env::set_current_dir(root.path())?;

    let cottage_dir = root.path().join(".cottage");
    std::fs::create_dir_all(&cottage_dir)?;
    std::fs::create_dir_all(root.path().join(".git"))?;

    let proj = Project::load()?;
    assert!(cottage_dir.exists());

    // Dry run
    proj.clean(true)?;
    assert!(cottage_dir.exists());

    // Actual clean
    proj.clean(false)?;
    assert!(!cottage_dir.exists());

    Ok(())
}

#[test]
fn test_upstream_config_resolved_direct() {
    use crate::project::{PullPushConfig, UpstreamConfig};
    use indexmap::{IndexMap, IndexSet};
    use std::path::PathBuf;

    let mut vars = IndexMap::new();
    vars.insert("k1".to_string(), "v1_top".to_string());
    vars.insert("k2".to_string(), "v2_top".to_string());

    let mut requires = IndexSet::new();
    requires.insert(PathBuf::from("req_top"));

    let config = UpstreamConfig {
        cwd: Some(true),
        envfile: Some(PathBuf::from("top.env")),
        vars: Some(vars),
        requires: Some(requires),
        shell: Some("top_shell".to_string()),
        plugin: Some("top_plugin".to_string()),
        pull: Some(PullPushConfig {
            cwd: None,
            envfile: None,
            vars: Some({
                let mut map = IndexMap::new();
                map.insert("k2".to_string(), "v2_pull".to_string());
                map
            }),
            requires: Some({
                let mut set = IndexSet::new();
                set.insert(PathBuf::from("req_pull"));
                set
            }),
            shell: None,
            script: Some("pull_script".to_string()),
            plugin: None,
        }),
        push: None,
    };

    let resolved = config.resolved();

    // Verify pull
    let pull = resolved.pull.as_ref().unwrap();
    assert_eq!(pull.cwd, Some(true)); // Inherited from top-level
    assert_eq!(pull.envfile, Some(PathBuf::from("top.env"))); // Inherited from top-level
    assert_eq!(pull.shell, Some("top_shell".to_string())); // Inherited from top-level
    assert_eq!(pull.plugin, Some("top_plugin".to_string())); // Inherited from top-level
    assert_eq!(pull.script, Some("pull_script".to_string())); // Specific pull value

    let pull_vars = pull.vars.as_ref().unwrap();
    assert_eq!(pull_vars.get("k1").unwrap(), "v1_top"); // Inherited
    assert_eq!(pull_vars.get("k2").unwrap(), "v2_pull"); // Kept override

    let pull_requires = pull.requires.as_ref().unwrap();
    assert!(pull_requires.contains(&PathBuf::from("req_top"))); // Merged
    assert!(pull_requires.contains(&PathBuf::from("req_pull"))); // Merged

    // Verify push
    let push = resolved.push.as_ref().unwrap();
    assert_eq!(push.cwd, Some(true));
    assert_eq!(push.envfile, Some(PathBuf::from("top.env")));
    assert_eq!(push.shell, Some("top_shell".to_string()));
    assert_eq!(push.plugin, Some("top_plugin".to_string()));
    assert!(push.script.is_none());
}

#[test]
fn test_resolve_upstream_with_metadata_flags() -> anyhow::Result<()> {
    let temp_dir = assert_fs::TempDir::new()?;

    let cottage_toml_content = r#"
[upstream.origin]
cwd = true
envfile = "origin.env"

[upstream.origin.pull]
script = "pull.sh"

[upstream.origin.push]
script = "push.sh"
"#;

    let proj =
        Project::generate_test_project(temp_dir.path()).with_toml_config(cottage_toml_content)?;

    // Case 1: pull = true, push = true
    let meta_both = UpstreamMetadata {
        vars: None,
        pull: Some(true),
        push: Some(true),
    };
    let resolved = proj.resolve_upstream("origin", &meta_both).unwrap();
    assert!(resolved.pull.is_some());
    assert!(resolved.push.is_some());

    // Case 2: pull = true, push = false
    let meta_pull_only = UpstreamMetadata {
        vars: None,
        pull: Some(true),
        push: Some(false),
    };
    let resolved = proj.resolve_upstream("origin", &meta_pull_only).unwrap();
    assert!(resolved.pull.is_some());
    assert!(resolved.push.is_none());

    // Case 3: pull = false, push = true
    let meta_push_only = UpstreamMetadata {
        vars: None,
        pull: Some(false),
        push: Some(true),
    };
    let resolved = proj.resolve_upstream("origin", &meta_push_only).unwrap();
    assert!(resolved.pull.is_none());
    assert!(resolved.push.is_some());

    // Case 4: pull = false, push = false (or None)
    let meta_none = UpstreamMetadata {
        vars: None,
        pull: None,
        push: None,
    };
    let resolved = proj.resolve_upstream("origin", &meta_none).unwrap();
    assert!(resolved.pull.is_none());
    assert!(resolved.push.is_none());

    Ok(())
}

#[test]
fn test_resolve_upstream_comprehensive() -> anyhow::Result<()> {
    use indexmap::IndexMap;

    let temp_dir = assert_fs::TempDir::new()?;

    let cottage_toml_content = r#"
[upstream.defaults]
cwd = true
envfile = "default.env"
shell = "/bin/sh"
plugin = "default-plugin"

[upstream.defaults.vars]
a = "defaults_top"
b = "defaults_top"
c = "defaults_top"
d = "defaults_top"
e = "defaults_top"

[upstream.defaults.pull]
cwd = false
envfile = "default_pull.env"
shell = "/bin/bash"
plugin = "default-pull-plugin"
script = "default_pull_script.sh"
requires = ["req1.txt", "req2.txt"]

[upstream.defaults.pull.vars]
b = "defaults_pull"
c = "defaults_pull"
d = "defaults_pull"
e = "defaults_pull"

[upstream.defaults.push]
cwd = true
envfile = "default_push.env"
shell = "/bin/zsh"
plugin = "default-push-plugin"
script = "default_push_script.sh"

[upstream.origin]
cwd = true
envfile = "origin.env"
shell = "/usr/bin/fish"
plugin = "origin-plugin"

[upstream.origin.vars]
c = "upstream_top"
d = "upstream_top"
e = "upstream_top"

[upstream.origin.pull]
cwd = true
envfile = "origin_pull.env"
shell = "/bin/dash"
plugin = "origin-pull-plugin"
script = "origin_pull_script.sh"
requires = ["req3.txt", "req4.txt"]

[upstream.origin.pull.vars]
d = "upstream_pull"
e = "upstream_pull"
"#;

    let proj =
        Project::generate_test_project(temp_dir.path()).with_toml_config(cottage_toml_content)?;

    // Verify resolving nonexistent or reserved
    assert!(
        proj.resolve_upstream("nonexistent", &UpstreamMetadata::default())
            .is_none()
    );
    assert!(
        proj.resolve_upstream("defaults", &UpstreamMetadata::default())
            .is_none()
    );

    // Setup metadata vars (layer 1)
    let meta = UpstreamMetadata {
        vars: Some({
            let mut map = IndexMap::new();
            map.insert("e".to_string(), "meta".to_string());
            map
        }),
        pull: Some(true),
        push: Some(true),
    };

    let resolved = proj.resolve_upstream("origin", &meta).unwrap();
    let pull = resolved.pull.as_ref().unwrap();

    // Verify 5-layer variables priority:
    let pull_vars = pull.vars.as_ref().expect("vars should exist");
    assert_eq!(pull_vars.get("a").map(|v| v.as_str()), Some("defaults_top"));
    assert_eq!(
        pull_vars.get("b").map(|v| v.as_str()),
        Some("defaults_pull")
    );
    assert_eq!(pull_vars.get("c").map(|v| v.as_str()), Some("upstream_top"));
    assert_eq!(
        pull_vars.get("d").map(|v| v.as_str()),
        Some("upstream_pull")
    );
    assert_eq!(pull_vars.get("e").map(|v| v.as_str()), Some("meta"));

    // Verify pull properties
    assert_eq!(pull.cwd, Some(true));
    assert_eq!(pull.envfile, Some(PathBuf::from("origin_pull.env")));
    assert_eq!(pull.shell, Some("/bin/dash".to_string()));
    assert_eq!(pull.plugin, Some("origin-pull-plugin".to_string()));
    assert_eq!(pull.script, Some("origin_pull_script.sh".to_string()));

    // Verify requires accumulation/merging
    let pull_requires = pull.requires.as_ref().expect("requires should exist");
    assert!(pull_requires.contains(&PathBuf::from("req1.txt")));
    assert!(pull_requires.contains(&PathBuf::from("req2.txt")));
    assert!(pull_requires.contains(&PathBuf::from("req3.txt")));
    assert!(pull_requires.contains(&PathBuf::from("req4.txt")));
    assert_eq!(pull_requires.len(), 4);

    // Verify push (inherits origin top-level first, then defaults if absent)
    let push = resolved.push.as_ref().unwrap();
    assert_eq!(push.cwd, Some(true)); // from defaults.push (since origin has cwd=true as well)
    assert_eq!(push.envfile, Some(PathBuf::from("origin.env"))); // from origin top-level
    assert_eq!(push.shell, Some("/usr/bin/fish".to_string())); // from origin top-level
    assert_eq!(push.plugin, Some("origin-plugin".to_string())); // from origin top-level
    assert_eq!(push.script, Some("default_push_script.sh".to_string())); // from defaults.push

    Ok(())
}

#[test]
fn test_iter_encrypted_respects_gitignore() {
    let temp = assert_fs::TempDir::new().unwrap();
    let root = temp.path();

    // Create a .git dir to mark it as a git project
    std::fs::create_dir_all(root.join(".git")).unwrap();

    // Create .gitignore
    std::fs::write(
        root.join(".gitignore"),
        "ignored/\nignored_secret.txt.cott.age\n",
    )
    .unwrap();

    // Create regular encrypted file
    std::fs::write(root.join("secret.txt.cott.age"), "enc").unwrap();

    // Create hidden encrypted file (e.g. .env.cott.age)
    std::fs::write(root.join(".env.cott.age"), "enc").unwrap();

    // Create ignored encrypted file
    std::fs::write(root.join("ignored_secret.txt.cott.age"), "enc").unwrap();

    // Create ignored folder with encrypted file
    std::fs::create_dir_all(root.join("ignored")).unwrap();
    std::fs::write(root.join("ignored/nested.txt.cott.age"), "enc").unwrap();

    // Create non-ignored subfolder with encrypted file
    std::fs::create_dir_all(root.join("subfolder")).unwrap();
    std::fs::write(root.join("subfolder/nested.txt.cott.age"), "enc").unwrap();

    let entries: Vec<PathBuf> = PathPrefix::default()
        .iter_encrypted(root)
        .map(|e| e.into_path())
        .collect();

    assert!(entries.contains(&root.join("secret.txt.cott.age")));
    assert!(entries.contains(&root.join(".env.cott.age")));
    assert!(entries.contains(&root.join("subfolder/nested.txt.cott.age")));
    assert!(!entries.contains(&root.join("ignored_secret.txt.cott.age")));
    assert!(!entries.contains(&root.join("ignored/nested.txt.cott.age")));
    assert_eq!(entries.len(), 3);
}

#[test]
fn test_project_keygen_append_existing_and_new_dirs() -> anyhow::Result<()> {
    use age::secrecy::ExposeSecret;

    let temp = assert_fs::TempDir::new()?;
    let proj = Project::generate_test_project(temp.path());

    // Ensure recipients and identity directories do not exist yet
    assert!(!proj.recipients_path().exists());
    assert!(!proj.project_identity_dir().exists());

    // Initial keygen with nested name creates required directories
    proj.keygen(Some("team/alice".to_string()), false, false)?;
    let recipient_path = proj.recipients_path().join("team/alice");
    assert!(recipient_path.is_file());
    assert!(proj.project_identity_dir().is_dir());

    let first_recipient_content = std::fs::read_to_string(&recipient_path)?;
    assert!(!first_recipient_content.ends_with('\n'));

    // Keygen without --force or --append fails when recipient already exists
    let err = proj
        .keygen(Some("team/alice".to_string()), false, false)
        .unwrap_err();
    assert!(err.to_string().contains("recipient already exists"));

    // Passing both force and append fails
    let err = proj
        .keygen(Some("team/alice".to_string()), true, true)
        .unwrap_err();
    assert!(err.to_string().contains("cannot use --force and --append"));

    // Append a second key to the existing recipient (within the same second)
    proj.keygen(Some("team/alice".to_string()), false, true)?;

    let recipients: Vec<crate::RecipientData> = proj.load_test_recipients().collect();
    assert_eq!(recipients.len(), 2);

    let identities: Vec<crate::Identity> = proj.load_test_identities().collect();
    assert_eq!(identities.len(), 2);

    let identity_files: Vec<_> = std::fs::read_dir(proj.project_identity_dir())?
        .filter_map(Result::ok)
        .collect();
    assert_eq!(identity_files.len(), 2);

    // Verify appending when neither recipient file nor its parent directory exist yet
    proj.keygen(Some("nested/bob".to_string()), false, true)?;
    let bob_path = proj.recipients_path().join("nested/bob");
    assert!(bob_path.is_file());
    assert_eq!(proj.load_test_recipients().count(), 3);
    assert_eq!(proj.load_test_identities().count(), 3);

    // Verify a secret encrypted for both alice keys can be decrypted by each identity individually
    let secret_path = temp.path().join("secret.txt");
    std::fs::write(&secret_path, b"appended-key-secret")?;
    let alice_recipients: Vec<_> =
        crate::recipients::parse_recipients_file(recipient_path, proj.recipients_path())?.collect();
    assert_eq!(alice_recipients.len(), 2);

    let enc_opts = EncryptOptions {
        recipients: alice_recipients.clone(),
        identities: identities.clone(),
        identity_path: proj.identity_path().to_path_buf(),
        armor: false,
        skip_gitignore: true,
        skip_timestamps: true,
        skip_preview: true,
        force: false,
        dry_run: false,
    };
    encrypt_file(proj.prefix(), &secret_path, &enc_opts, None)?.unwrap();
    let encrypted_path = proj.prefix().to_encrypted_path(&secret_path);

    for id in identities {
        let dec_opts = DecryptOptions {
            identities: vec![id],
            recipients: alice_recipients.clone(),
            dry_run: true,
            skip_gitignore: true,
            skip_timestamps: true,
            skip_verify_encrypted: false,
            skip_verify_recipients: false,
        };
        let dec = decrypt_into_memory(std::fs::File::open(&encrypted_path)?, &dec_opts)?;
        assert_eq!(dec.expose_secret(), b"appended-key-secret");
    }

    Ok(())
}
