#!/usr/bin/env bash
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "$(uname -s)" == Linux ]]
[[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" && -d "${RUNNER_TEMP:?}" ]]

vault_directory="$(mktemp -d "${RUNNER_TEMP}/yasomi-vault-XXXXXXXX")"
export XDG_DATA_HOME="$vault_directory/data"
export XDG_RUNTIME_DIR="$vault_directory/runtime"
mkdir -m 700 "$XDG_DATA_HOME" "$XDG_RUNTIME_DIR"
daemon_pid=""
cleanup() {
  if [[ -n "$daemon_pid" ]]; then
    kill "$daemon_pid" 2>/dev/null || true
    wait "$daemon_pid" 2>/dev/null || true
  fi
  case "$vault_directory" in
    "$RUNNER_TEMP"/yasomi-vault-*) rm -rf -- "$vault_directory" ;;
  esac
}
trap cleanup EXIT

keyring_password="$(head -c 32 /dev/urandom | base64 -w 0)"
printf '%s' "$keyring_password" | gnome-keyring-daemon --foreground --unlock --components=secrets > "$vault_directory/daemon.log" 2>&1 &
daemon_pid=$!
unset keyring_password
gdbus wait --session --timeout 15 org.freedesktop.secrets

cargo test --lib --all-features --locked auth::tests::credential_refresh_cannot_restore_removed_or_replace_newer_session -- --exact --ignored 2>&1 | tee linux-vault-check.log
grep -Fq 'test result: ok. 1 passed;' linux-vault-check.log
