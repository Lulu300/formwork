# Update signing key

The updater installs only files signed with Formwork's update key (a minisign key pair made with `tauri signer generate`, protected by a password). The public key is `plugins.updater.pubkey` in `app/src-tauri/tauri.conf.json`. The private key and its password live in two places only, never in the repository:

- the Forgejo Actions secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the repository, which the `package` jobs pass to the package scripts (Forgejo masks them in the logs);
- the coordinator Mac's login keychain, as a backup: the generic passwords `formwork-updater-key` and `formwork-updater-key-password`.

## Lost, leaked, restored

- **Lost.** Losing the private key or its password means the installed apps accept no update any more: a new key pair needs a new public key in the app, which users then have to install by hand from the releases page once.
- **Leaked.** Should the key leak, anyone could sign an update the apps would install, if they could also serve it from the releases of `Lulu300/formwork`: make a new pair, release with the new public key, and ask users to install that release by hand.
- **Restore.** To restore the secrets from the backup, read each keychain item with `security find-generic-password -s <name> -w` and send it through the Forgejo API (`PUT /api/v1/repos/Lulu300/formwork/actions/secrets/<NAME>`) from standard input, without printing it.
