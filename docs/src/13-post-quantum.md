# Migrating to Post-Quantum Keys

Scenarios for migrating existing projects from legacy keys (X25519 `age1...` or SSH) to post-quantum keys (`age1pq1...`):

1.  [I want to use my existing post-quantum keypair](#i-want-to-use-my-existing-post-quantum-keypair)
2.  [I want to generate a new post-quantum keypair](#i-want-to-generate-a-new-post-quantum-keypair)

## I want to use my existing post-quantum keypair

If you already have a post-quantum keypair (`age1pq1...` public key and `AGE-SECRET-KEY-PQ-1...` private key):

1. Replace the legacy public key in `.cottage/recipients/<username>` with your post-quantum public key (`age1pq1...`). Ensure no legacy non-post-quantum keys remain in `.cottage/recipients/`, as `age` does not allow mixing post-quantum and legacy recipients.
2. Keep your post-quantum private key in `~/.config/cottage/identity/<dirname>/` (where `<dirname>` is the project root directory name), or in `~/.config/cottage/identity/` if you are using a global key across projects.
3. Make sure your legacy private key remains accessible during rotation so `ctg rotate` can decrypt the existing secrets (for example, keep it in the active identity directory or pass it with `-i` / `COTTAGE_IDENTITY`).
4. Run `ctg rotate` to re-encrypt all secrets for the post-quantum key(s) without writing plaintext to disk:

```bash
ctg rotate
```

> [!NOTE]
> Identity key lookup may fail if `~/.config/cottage/identity/<dirname>` exists and you are trying to use a global key in `~/.config/cottage/identity/`. When the project-specific directory exists, cottage only searches inside `~/.config/cottage/identity/<dirname>` and does not fall back to `~/.config/cottage/identity/`. Delete `~/.config/cottage/identity/<dirname>` (if it has no keys you need to keep) or move the global key into `~/.config/cottage/identity/<dirname>/`, then run `ctg rotate`.

## I want to generate a new post-quantum keypair

1. Generate and append a new post-quantum keypair using `ctg keygen --append` (pass `-n <name>` if your recipient file does not match `$USER`):

```bash
ctg keygen --append
```

This generates a new post-quantum keypair, appends the `age1pq1...` public key to `.cottage/recipients/<username>`, and writes the new private key to `~/.config/cottage/identity/<dirname>/<timestamp>.key` while keeping your existing private keys intact.

2. Remove the legacy key line (such as `age1...` or `ssh-...`) from `.cottage/recipients/<username>` (and ensure all team recipients in `.cottage/recipients/` are migrated to post-quantum keys).

3. Run `ctg rotate` to re-encrypt all secrets in memory:

```bash
ctg rotate
```

Once rotation succeeds and you no longer need the old private key (for example, to decrypt historical commits), you can remove the legacy private key file.

For more details on key locations and generation options, see [Setting up Keys](3-keys.md). For more details on rotation options (such as dry runs with `ctg rotate -n`), see [Rotating Recipients](12-rotate.md).
